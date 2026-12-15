//! Commands as an AI tool: `run_command` calls the same commands of the register
//! as the ribbon, command line and Ctrl+K, but only those released for the AI in the register
//! (`crate::commands::COMMANDS`, `AiUse`). A few calls instead of hundreds, and the result is that of the checked commands,
//! not drawn by hand.
//!
//! Rules:
//! - The arguments are typed (`RunCommand`): target, start number, position … instead of `leiste=-X1;start=1`. An
//!   argument the command does not know is an error that says what it takes.
//! - The command runs in the task's proposal (created if there is none). Its undo steps merge into it:
//!   accepting is still one step, discarding takes everything back.
//! - If a command changes project data beside the schematic (sheet kinds, plants …), the proposal does not cover it:
//!   it is taken back at once and the AI gets an error (`Workspace::fold_steps_since`).
//! - It runs on the task's sheet, with the selection the AI gives (`handles`), and with `AiOrigin` (path protection).

use super::toolmark::ToolMark;
use crate::commands::{CommandSpec, COMMANDS};
use crate::workspace::Workspace;
use kxsdk::tools::ToolCtx;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Input of `run_command`.
#[derive(Deserialize, JsonSchema, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct RunCommand {
    /// Befehl (Liste in der Beschreibung)
    pub id: String,
    /// Auswahl vor dem Befehl (Handles aus get_page)
    #[serde(default)]
    pub handles: Vec<u64>,
    /// Ziel: Leiste (term.number, z. B. '-X1'), Kabel (cable.number, '-W1'), Schienensatz (insert.net), Paket (insert.kit)
    #[serde(default)]
    pub target: Option<String>,
    /// alle Leisten bzw. Kabel des Projekts statt 'target' (term.number, cable.number); nur, wenn der Auftrag das verlangt
    #[serde(default)]
    pub all: bool,
    /// erste Nummer (term.number, cable.number, cable.wirenums)
    #[serde(default)]
    pub start: Option<i64>,
    /// nur Klemmen und Adern mit Nummer; N, PE und andere Namen bleiben (term.number, cable.number; ohne Angabe ja)
    #[serde(default)]
    pub only_numbers: Option<bool>,
    /// Stelle im Blatt (insert.kit)
    #[serde(default)]
    pub x: Option<f64>,
    /// 'target' ist ein Firmennetz (insert.net)
    #[serde(default)]
    pub own: bool,
    /// Vorsatz der Leiternummern, z. B. 'W' (cable.wirenums)
    #[serde(default)]
    pub prefix: Option<String>,
    /// benannte Leitungen behalten ihren Namen (cable.wirenums)
    #[serde(default)]
    pub names: Option<bool>,
    /// Leiternummern entfernen statt setzen (cable.wirenums)
    #[serde(default)]
    pub remove: bool,
}

impl RunCommand {
    /// The arguments set (except command and selection).
    fn given(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        let mut put = |on: bool, name| {
            if on {
                v.push(name)
            }
        };
        put(self.target.is_some(), "target");
        put(self.all, "all");
        put(self.start.is_some(), "start");
        put(self.only_numbers.is_some(), "only_numbers");
        put(self.x.is_some(), "x");
        put(self.own, "own");
        put(self.prefix.is_some(), "prefix");
        put(self.names.is_some(), "names");
        put(self.remove, "remove");
        v
    }

    /// The argument of the command (as command line and ribbon pass it) from the typed arguments.
    fn arg(&self) -> Result<Option<String>, String> {
        let id = self.id.trim();
        let takes: &[&str] = match id {
            "term.number" | "cable.number" => &["target", "all", "start", "only_numbers"],
            "cable.wirenums" => &["prefix", "start", "names", "remove"],
            "insert.net" => &["target", "own"],
            "insert.kit" => &["target", "x"],
            _ => &[],
        };
        let wrong: Vec<&str> = self.given().into_iter().filter(|g| !takes.contains(g)).collect();
        if !wrong.is_empty() {
            let can = if takes.is_empty() { "nur 'handles'".to_string() } else { takes.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(", ") };
            return Err(format!("„{id}“ nimmt {can}, nicht {}.", wrong.iter().map(|t| format!("'{t}'")).collect::<Vec<_>>().join(", ")));
        }
        let target = self.target.as_deref().map(str::trim).filter(|t| !t.is_empty());
        let yes = |b: bool| if b { "ja" } else { "nein" };
        Ok(match id {
            "term.number" | "cable.number" => {
                let key = if id == "term.number" { "leiste" } else { "kabel" };
                let mut parts = Vec::new();
                match (target, self.all) {
                    (Some(_), true) => return Err("Entweder 'target' oder 'all', nicht beides.".into()),
                    (Some(t), false) => parts.push(format!("{key}={t}")),
                    (None, true) => {}
                    // numbering without a target hits all strips or cables of the project: the AI must say so explicitly
                    (None, false) => {
                        return Err(format!(
                            "„{id}“ ohne Ziel nummeriert das ganze Projekt neu. Nenne das Ziel in 'target' (Kennzeichen aus get_page) oder setze 'all', wenn der Auftrag wirklich alle verlangt."
                        ))
                    }
                }
                if let Some(n) = self.start {
                    parts.push(format!("start={n}"));
                }
                if let Some(o) = self.only_numbers {
                    parts.push(format!("nur={}", yes(o)));
                }
                Some(parts.join(";")).filter(|p| !p.is_empty())
            }
            "cable.wirenums" if self.remove => Some("entfernen".into()),
            "cable.wirenums" => {
                let mut parts = vec!["setzen".to_string()];
                if let Some(p) = &self.prefix {
                    parts.push(format!("vorsatz={}", p.trim()));
                }
                if let Some(n) = self.start {
                    parts.push(format!("start={n}"));
                }
                if let Some(n) = self.names {
                    parts.push(format!("namen={}", yes(n)));
                }
                Some(parts.join(";"))
            }
            "insert.net" => match (target, self.own) {
                (Some(t), true) => Some(format!("own:{t}")),
                (None, true) => return Err("Mit 'own' den Namen des Firmennetzes in 'target' nennen.".into()),
                (t, false) => t.map(str::to_string),
            },
            "insert.kit" => {
                let t = target.ok_or("Paket in 'target' nennen, z. B. 'Motorabgang 3~'.")?;
                Some(match self.x {
                    Some(x) => format!("{t}@{x}"),
                    None => t.to_string(),
                })
            }
            _ => None,
        })
    }
}

/// The AI's commands in the register.
fn ai_commands() -> impl Iterator<Item = &'static CommandSpec> {
    COMMANDS.iter().filter(|c| c.ai.is_some())
}

/// Commands an agent with these rights may call: id and meaning.
pub fn allowed_for(draw: bool) -> Vec<(&'static str, &'static str)> {
    ai_commands().filter_map(|c| c.ai.filter(|a| draw || a.numbering).map(|a| (c.id, a.doc))).collect()
}

/// Name of a command in the AI's history (as in the ribbon).
pub fn command_word(id: &str) -> &str {
    crate::commands::spec(id).and_then(|c| c.ai).map(|a| a.word).unwrap_or(id)
}

/// Description for the tool list.
pub fn tool_description(draw: bool) -> String {
    let list: Vec<String> = allowed_for(draw).iter().map(|(id, d)| format!("{id}: {d}")).collect();
    format!(
        "Führt einen Befehl des Programms aus, so wie ihn der Nutzer im Menü aufruft, als Teil deines Vorschlags. Bevorzuge Befehle gegenüber vielen Einzelwerkzeugen (z. B. eine Leiste mit term.number statt Klemme für Klemme). Er wirkt auf dem Blatt des Auftrags; handles setzt vorher die Auswahl (Handles aus get_page). Erlaubt:\n{}",
        list.join("\n")
    )
}

impl Workspace {
    /// `run_command` for the session at index `si`.
    pub(crate) fn ai_run_command(&mut self, si: usize, a: RunCommand) -> Result<(Value, String), String> {
        let id = a.id.trim();
        let Some(ai) = crate::commands::spec(id).and_then(|c| c.ai) else {
            let ids: Vec<&str> = ai_commands().map(|c| c.id).collect();
            return Err(format!("Befehl „{id}“ ist für die KI nicht freigegeben. Erlaubt: {}", ids.join(", ")));
        };
        let draw = self.ai.agents.get(self.ai.sessions[si].agent).is_some_and(|a| a.perms.draw);
        if !draw && !ai.numbering {
            let ids: Vec<&str> = allowed_for(false).iter().map(|(k, _)| *k).collect();
            return Err(format!("Dieser Agent darf nur Nummern ändern: {}.", ids.join(", ")));
        }
        let page = self.ai.sessions[si].ctx_page;
        if !self.doc.is_open() {
            return Err("Kein Schema geöffnet.".into());
        }
        // handles are fixed ids (get_page), like the selection
        let handles: Vec<kxmodel::ElementId> = if a.handles.is_empty() {
            Vec::new()
        } else {
            if let Some(s) = self.doc.session.as_mut() {
                s.ensure_loaded(page).map_err(|e| e.to_string())?;
            }
            let m = self.doc.model(page).ok_or("Blatt nicht gefunden")?;
            a.handles.iter().map(|h| kxewf::model::from_handle(*h).filter(|id| m.has(*id)).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht"))).collect::<Result<_, _>>()?
        };

        self.ai_foreign_proposal(si)?;
        let arg = a.arg()?;
        let out = self.ai_in_proposal(si, id, |w| {
            // sheet and selection of the task; the user's view comes back afterwards
            let view = w.view.page();
            w.select_ids(page, handles);
            w.view.set_page(page);
            let out = crate::commands::exec_arg(w, id, arg.as_deref());
            w.view.set_page(view);
            w.view.clear_selection();
            if out.ok {
                Ok(out)
            } else {
                Err(if out.message.is_empty() { format!("„{id}“ ging nicht.") } else { out.message })
            }
        })?;
        // the command's message says by itself what happened (first sentence; operating hints like "Weiter klicken …" are dropped)
        let first = out.message.trim().split(". ").next().unwrap_or("").trim().trim_end_matches('.').to_string();
        let line = if first.is_empty() { ai.word.to_string() } else { first };
        Ok((json!({ "ok": true, "command": id, "message": out.message, "next": "Lies das Blatt bei Bedarf neu (neue oder ersetzte Objekte haben neue Handles, die übrigen bleiben gültig)." }), line))
    }

    /// Error if the proposal of another task is open (the user must accept or discard it first).
    fn ai_foreign_proposal(&self, si: usize) -> Result<(), String> {
        match &self.doc.proposal.current {
            Some(p) if p.session_id != self.owner_of(si) => Err(format!("Ein anderer Vorschlag ({}) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.", p.agent)),
            _ => Ok(()),
        }
    }

    /// A change of the AI inside the proposal of its task (created if there is none): the steps `f` creates go into
    /// the proposal (the user accepts or discards it as a whole), `ai_command` lets them past the guards for open
    /// proposals. If `f` changes project data beside the schematic, everything is taken back; if `f` fails and the
    /// proposal was only just created, it quietly goes back to where it started so it does not hold up the user.
    /// `what` names the step in the message. Afterwards all sheets count as changed.
    pub(crate) fn ai_in_proposal<T>(&mut self, si: usize, what: &str, f: impl FnOnce(&mut Workspace) -> Result<T, String>) -> Result<T, String> {
        let (session_id, page) = (self.owner_of(si), self.ai.sessions[si].ctx_page);
        if self.doc.session.is_none() && self.doc.kloxy.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.ai_foreign_proposal(si)?;
        let fresh = match &self.doc.proposal.current {
            Some(_) => false,
            None => {
                let agent = self.ai.agents.get(self.ai.sessions[si].agent).map(|a| a.name.clone()).unwrap_or_default();
                let standard = self.doc.std_load();
                let unsaved = self.doc.is_dirty();
                let gate = self.doc.session.is_none().then(|| self.doc.gate(standard.as_ref()));
                let rails = crate::base::settings::ELECTRICAL_RAIL_SETS.value_in(&self.doc);
                let sheet_forms = self.doc.assigned_forms();
                let mut ctx = ToolCtx {
                    session: &mut self.doc.session,
                    kloxy: &mut self.doc.kloxy,
                    gate,
                    checked: None,
                    libs: &self.doc.book.libs,
                    symbols: &mut self.doc.book.cache,
                    index: &mut self.doc.book.index,
                    proposal: &mut self.doc.proposal.current,
                    session_id,
                    agent,
                    page,
                    grid: 10.0,
                    rails,
                    changed: false,
                    clear_selection: false,
                    switched_page: None,
                    hand_tags: Vec::new(),
                    standard,
                    layout: None,
                    sheet_forms,
                };
                ctx.ensure_proposal()?;
                self.doc.proposal.started_unsaved = unsaved;
                self.doc.proposal.started_at = self.doc.kloxy_mark();
                true
            }
        };
        let mark = self.doc.step_mark();
        let from = self.doc.tool_mark();
        self.doc.proposal.ai_command = true;
        let r = {
            let _ki = crate::docs::projdata::AiOrigin::enter();
            f(self)
        };
        self.doc.proposal.ai_command = false;
        let folded = match from {
            Some(ToolMark::Kloxy(from)) => self.fold_kloxy_steps_since(mark, &from),
            _ => self.fold_steps_since(mark),
        };
        // fetch all sheets again: numbering, updating and lists act on the whole project
        let pages: Vec<i64> = self.doc.loaded_pages();
        self.ai.changed_pages.extend(pages);
        if !folded {
            return Err(format!("„{what}“ ändert Projektdaten neben dem Schema und wurde deshalb zurückgenommen. Bitte den Nutzer, ihn selbst aufzurufen."));
        }
        if r.is_err() && fresh {
            // a proposal created just for this step holds only it: quietly back to where it started so it does not
            // hold up the user (no message in the conversation, the round goes on)
            if let Some(p) = self.doc.proposal.current.take() {
                self.doc.proposal_rollback(p);
            }
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use crate::workspace::Workspace;
    use std::path::Path;

    fn copy_dir(src: &Path, dst: &Path) {
        std::fs::create_dir_all(dst).unwrap();
        for e in std::fs::read_dir(src).unwrap() {
            let e = e.unwrap();
            let to = dst.join(e.file_name());
            if e.file_type().unwrap().is_dir() {
                copy_dir(&e.path(), &to);
            } else {
                std::fs::copy(e.path(), to).unwrap();
            }
        }
    }

    /// A step that changes project data beside the schematic does not merge into the proposal: everything since the mark is taken back.
    #[test]
    fn steps_that_change_project_data_are_rolled_back() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        let dst = std::env::temp_dir().join(format!("kxcore-fold-{}", std::process::id())).join("Schema_A3.ewf");
        let _ = std::fs::remove_dir_all(dst.parent().unwrap());
        copy_dir(&src, &dst);
        let mut w = Workspace::open_ewf(&dst); // needs the project file of an EWF project (`kp`)
                                               // without a sidecar next to the copy: empty project data
        if w.doc.kp.is_none() {
            w.doc.kp = Some(Default::default());
        }
        let kinds = w.doc.kp.as_ref().unwrap().sheet_kinds.clone();
        let mark = w.doc.step_mark();
        // only the schematic: merges, no undo step remains
        w.doc.checkpoint();
        assert!(w.fold_steps_since(mark));
        assert_eq!(w.doc.step_mark(), mark);
        // with project data (sheet kind): taken back
        w.doc.checkpoint();
        w.doc.mark_side();
        w.doc.kp.as_mut().unwrap().sheet_kinds.insert(12, kxsdk::project::sheetkind::SheetKind::Principle);
        assert!(!w.fold_steps_since(mark));
        assert_eq!(w.doc.kp.as_ref().unwrap().sheet_kinds, kinds);
        assert_eq!(w.doc.step_mark(), mark);
    }
}
