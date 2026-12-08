//! Befehle als Werkzeug der KI (Z1, docs/ki-agenten-konzept.md 9.5): `run_command` ruft dieselben Befehle des Registers auf
//! wie Menüband, Befehlszeile und Strg+K (Entscheid E5), aber nur die aus [`ALLOWED`]. Wenige Aufrufe statt hunderte, und
//! das Ergebnis ist das der geprüften Befehle, nicht von Hand gezeichnet.
//!
//! Regeln:
//! - Der Befehl läuft im Vorschlag des Auftrags (gibt es keinen, wird er angelegt). Seine Rückgängig-Schritte gehen darin
//!   auf: Übernehmen ist weiter ein Schritt, Verwerfen nimmt alles zurück.
//! - Ändert ein Befehl Projektdaten neben dem Schema (Sperren, Blattarten, Anlagen …), deckt das der Vorschlag nicht ab:
//!   dann wird er sofort zurückgenommen und die KI bekommt einen Fehler (`Workspace::fold_steps_since`).
//! - Er läuft auf dem Blatt des Auftrags, mit der Auswahl, die die KI angibt (`handles`), und mit `AiOrigin` (Pfadschutz).
//! - Datei-, Export-, Lösch- und Einstellungsbefehle stehen nicht in der Liste.

use crate::workspace::Workspace;
use msproject::agent_tools::ToolCtx;
use serde_json::{json, Value};

/// Befehle, die die KI aufrufen darf: Id, Bedeutung und Argument (für die Werkzeugbeschreibung).
pub const ALLOWED: &[(&str, &str)] = &[
    ("proj.number", "Alle Schaltgeräte je Kennbuchstabe neu nummerieren (-K1, -K2 …), Reihenfolge Blatt, Strompfad, oben nach unten. Kein Argument. Nur auf ausdrücklichen Wunsch: bestehende Nummern ändern sich."),
    ("term.number", "Klemmen einer Leiste durchnummerieren. Argument: 'leiste=-X1;start=1;nur=ja' (leiste ist Pflicht; nur=ja lässt N, PE stehen). Alle Leisten des Projekts nur mit 'alle=ja' und nur, wenn der Auftrag das verlangt."),
    ("cable.number", "Adern eines Kabels durchnummerieren. Argument: 'kabel=-W1;start=1' (kabel ist Pflicht). Alle Kabel des Projekts nur mit 'alle=ja'."),
    ("cable.wirenums", "Leiternummern als Texte neben die Leitungen schreiben (oder 'entfernen'). Argument: 'setzen;vorsatz=W;start=1;namen=ja'."),
    ("term.breaks", "Verweise der Abbruchstellen (Gegenstücke gleichen Potentials) neu zuweisen. Kein Argument."),
    ("sheet.refresh", "Felder, Querverweise, Kontaktspiegel, Unterbrechungsstellen-Nummern und Listenblätter neu berechnen. Kein Argument."),
    ("insert.net", "Netzschienen ins Blatt setzen. Argument: Nummer oder Name des Schienensatzes (leer = erster) oder 'own:<Name>' für ein Firmennetz."),
    ("insert.kit", "Paket unter die Schienen setzen. Argument: 'Name@x', z. B. 'Motorabgang 3~@400' (Pakete: Abgang 1~, Abgang 3~, Motorabgang 3~, Heizung 3~)."),
    ("arr.connect", "Gewählte Geräte untereinander verbinden (freie Anschlüsse in Flucht). Braucht handles."),
    ("arr.wires", "Leitungen der Auswahl ordnen (rechtwinklig, Abstände). Braucht handles."),
    ("arr.devices", "Gewählte Geräte ordnen und verbinden. Braucht handles."),
    ("align.left", "Auswahl an der linken Kante ausrichten. Braucht handles."),
    ("align.right", "Auswahl an der rechten Kante ausrichten. Braucht handles."),
    ("align.top", "Auswahl an der oberen Kante ausrichten. Braucht handles."),
    ("align.bottom", "Auswahl an der unteren Kante ausrichten. Braucht handles."),
    ("align.hcenter", "Auswahl waagrecht mittig ausrichten. Braucht handles."),
    ("align.vcenter", "Auswahl senkrecht mittig ausrichten. Braucht handles."),
    ("align.hdist", "Auswahl waagrecht gleichmässig verteilen. Braucht handles."),
    ("align.vdist", "Auswahl senkrecht gleichmässig verteilen. Braucht handles."),
];

/// Name eines Befehls im Verlauf der KI (wie im Menüband).
pub fn command_word(id: &str) -> &str {
    match id {
        "proj.number" => "Geräte nummeriert",
        "term.number" => "Klemmen nummeriert",
        "cable.number" => "Adern nummeriert",
        "cable.wirenums" => "Leiternummern",
        "term.breaks" => "Unterbrechungsstellen",
        "sheet.refresh" => "Blatt aktualisiert",
        "insert.net" => "Netzschienen gesetzt",
        "insert.kit" => "Paket gesetzt",
        "arr.connect" => "Verbunden",
        "arr.wires" => "Leitungen geordnet",
        "arr.devices" => "Geräte geordnet",
        a if a.starts_with("align.") => "Ausgerichtet",
        _ => id,
    }
}

/// Befehle, die nur Nummern und Verweise ändern: auch für Agenten, die Kennzeichen ändern, aber nicht zeichnen dürfen.
pub const NUMBERING: [&str; 6] = ["proj.number", "term.number", "cable.number", "cable.wirenums", "term.breaks", "sheet.refresh"];

/// Befehle, die ein Agent mit diesen Rechten aufrufen darf.
pub fn allowed_for(draw: bool) -> Vec<(&'static str, &'static str)> {
    ALLOWED.iter().copied().filter(|(k, _)| draw || NUMBERING.contains(k)).collect()
}

/// Beschreibung für die Werkzeugliste.
pub fn tool_description(draw: bool) -> String {
    let list: Vec<String> = allowed_for(draw).iter().map(|(id, d)| format!("{id}: {d}")).collect();
    format!(
        "Führt einen Befehl des Programms aus, so wie ihn der Nutzer im Menü aufruft, als Teil deines Vorschlags. Bevorzuge Befehle gegenüber vielen Einzelwerkzeugen (z. B. eine Leiste mit term.number statt Klemme für Klemme). Er wirkt auf dem Blatt des Auftrags; handles setzt vorher die Auswahl (Handles aus get_page). Erlaubt:\n{}",
        list.join("\n")
    )
}

impl Workspace {
    /// `run_command {id, arg?, handles?}` für die Sitzung an Stelle `si`.
    pub(crate) fn ai_run_command(&mut self, si: usize, input: &Value) -> Result<(Value, String), String> {
        let id = input.get("id").and_then(|v| v.as_str()).map(str::trim).ok_or("Parameter 'id' fehlt (z. B. 'term.number')")?;
        if !ALLOWED.iter().any(|(k, _)| *k == id) {
            let ids: Vec<&str> = ALLOWED.iter().map(|(k, _)| *k).collect();
            return Err(format!("Befehl „{id}“ ist für die KI nicht freigegeben. Erlaubt: {}", ids.join(", ")));
        }
        let draw = self.ai.agents.get(self.ai.sessions[si].agent).is_some_and(|a| a.perms.draw);
        if !draw && !NUMBERING.contains(&id) {
            return Err(format!("Dieser Agent darf nur Nummern ändern: {}.", NUMBERING.join(", ")));
        }
        let arg = input.get("arg").and_then(|v| v.as_str()).map(str::trim).filter(|a| !a.is_empty()).map(String::from);
        let handles: Vec<u64> = input.get("handles").and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|h| h.as_u64()).collect()).unwrap_or_default();
        let page = self.ai.sessions[si].ctx_page;
        let Some(s) = self.session.as_mut() else { return Err("Kein Schema geöffnet.".into()) };
        // Handles sind feste Kennungen (get_page), wie die Auswahl
        let handles: Vec<kxmodel::ElementId> = if handles.is_empty() {
            Vec::new()
        } else {
            s.ensure_loaded(page).map_err(|e| e.to_string())?;
            let m = s.model(page).ok_or("Blatt nicht gefunden")?;
            handles.iter().map(|h| msformat::model::from_handle(*h).filter(|id| m.has(*id)).ok_or_else(|| format!("Handle {h} gibt es auf Blatt {page} nicht"))).collect::<Result<_, _>>()?
        };
        self.ai_foreign_proposal(si)?;
        // Nummerieren ohne Ziel trifft alle Leisten oder Kabel des Projekts: die KI muss das ausdrücklich sagen
        let (id_all, target) = match id {
            "term.number" => (true, "leiste="),
            "cable.number" => (true, "kabel="),
            _ => (false, ""),
        };
        let mut arg = arg;
        if id_all {
            let parts: Vec<String> = arg.as_deref().unwrap_or("").split(';').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect();
            let all = parts.iter().any(|p| p.eq_ignore_ascii_case("alle=ja"));
            if !all && !parts.iter().any(|p| p.to_lowercase().starts_with(target)) {
                return Err(format!(
                    "„{id}“ ohne Ziel nummeriert das ganze Projekt neu. Nenne das Ziel ('{target}…', Kennzeichen aus get_page) oder schreib 'alle=ja', wenn der Auftrag wirklich alle verlangt."
                ));
            }
            let rest: Vec<String> = parts.into_iter().filter(|p| !p.eq_ignore_ascii_case("alle=ja")).collect();
            arg = if rest.is_empty() { None } else { Some(rest.join(";")) };
        }
        let out = self.ai_in_proposal(si, id, |w| {
            // Blatt und Auswahl des Auftrags; die Ansicht des Nutzers kommt danach zurück
            let view = w.view_page;
            w.select_ids(page, handles);
            w.view_page = page;
            let out = crate::commands::exec_arg(w, id, arg.as_deref());
            w.view_page = view;
            w.selection.clear();
            if out.ok {
                Ok(out)
            } else {
                Err(if out.message.is_empty() { format!("„{id}“ ging nicht.") } else { out.message })
            }
        })?;
        let label = command_word(id);
        // die Meldung des Befehls sagt selbst, was geschah (erster Satz; Bedienhinweise wie „Weiter klicken …“ fallen weg)
        let first = out.message.trim().split(". ").next().unwrap_or("").trim().trim_end_matches('.').to_string();
        let line = if first.is_empty() { label.to_string() } else { first };
        Ok((json!({ "ok": true, "command": id, "message": out.message, "next": "Lies das Blatt bei Bedarf neu (neue oder ersetzte Objekte haben neue Handles, die übrigen bleiben gültig)." }), line))
    }

    /// Fehler, wenn der Vorschlag eines anderen Auftrags offen ist (der Nutzer muss ihn erst übernehmen oder verwerfen).
    fn ai_foreign_proposal(&self, si: usize) -> Result<(), String> {
        match &self.ai.proposal {
            Some(p) if p.session_id != self.owner_of(si) => Err(format!("Ein anderer Vorschlag ({}) ist offen. Der Nutzer muss ihn zuerst übernehmen oder verwerfen.", p.agent)),
            _ => Ok(()),
        }
    }

    /// Eine Änderung der KI im Vorschlag ihres Auftrags (anlegen, falls es keinen gibt): die Schritte, die `f` anlegt,
    /// gehen im Vorschlag auf (der Nutzer übernimmt oder verwirft ihn als Ganzes), `ai_command` lässt die Sperren für
    /// offene Vorschläge durch. Ändert `f` Projektdaten neben dem Schema, wird alles zurückgenommen; schlägt `f` fehl
    /// und war der Vorschlag eben erst angelegt, geht er still auf den Ausgangsstand zurück, damit er den Nutzer nicht
    /// sperrt. `what` nennt den Schritt in der Meldung. Alle Blätter gelten danach als geändert.
    pub(crate) fn ai_in_proposal<T>(&mut self, si: usize, what: &str, f: impl FnOnce(&mut Workspace) -> Result<T, String>) -> Result<T, String> {
        let (session_id, page) = (self.owner_of(si), self.ai.sessions[si].ctx_page);
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        self.ai_foreign_proposal(si)?;
        let fresh = match &self.ai.proposal {
            Some(_) => false,
            None => {
                let agent = self.ai.agents.get(self.ai.sessions[si].agent).map(|a| a.name.clone()).unwrap_or_default();
                let standard = self.std_load();
                let mut ctx = ToolCtx {
                    session: &mut self.session,
                    libs: &self.book.libs,
                    symbols: &mut self.book.cache,
                    index: &mut self.book.index,
                    proposal: &mut self.ai.proposal,
                    session_id,
                    agent,
                    page,
                    grid: 10.0,
                    changed: false,
                    clear_selection: false,
                    switched_page: None,
                    standard,
                    layout: None,
                };
                ctx.ensure_proposal()?;
                true
            }
        };
        let mark = self.step_mark();
        self.ai_command = true;
        let r = {
            let _ki = crate::docs::projdata::AiOrigin::enter();
            f(self)
        };
        self.ai_command = false;
        let folded = self.fold_steps_since(mark);
        // alle Blätter neu holen: Nummerieren, Aktualisieren und Listen wirken projektweit
        let pages: Vec<i64> = self.session.as_ref().map(|s| s.pages.keys().copied().collect()).unwrap_or_default();
        self.ai.changed_pages.extend(pages);
        if !folded {
            return Err(format!("„{what}“ ändert Projektdaten neben dem Schema und wurde deshalb zurückgenommen. Bitte den Nutzer, ihn selbst aufzurufen."));
        }
        if r.is_err() && fresh {
            // ein eben für diesen Schritt angelegter Vorschlag enthält nur ihn: still auf den Ausgangsstand zurück, damit
            // er den Nutzer nicht sperrt (ohne Meldung ins Gespräch, die Runde läuft noch)
            if let Some(p) = self.ai.proposal.take() {
                if let Some(s) = self.session.as_mut() {
                    p.rollback_fresh(s);
                }
                self.touch_all();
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

    /// Ein Schritt, der Projektdaten neben dem Schema ändert, geht nicht im Vorschlag auf: alles seit der Marke zurück.
    #[test]
    fn steps_that_change_project_data_are_rolled_back() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        let dst = std::env::temp_dir().join(format!("mscore-fold-{}", std::process::id())).join("Schema_A3.ewf");
        let _ = std::fs::remove_dir_all(dst.parent().unwrap());
        copy_dir(&src, &dst);
        let mut w = Workspace::open(&dst);
        // ohne Sidecar neben der Kopie: leere Projektdaten
        if w.kp.is_none() {
            w.kp = Some(Default::default());
        }
        let kinds = w.kp.as_ref().unwrap().sheet_kinds.clone();
        let mark = w.step_mark();
        // nur das Schema: geht auf, kein Rückgängig-Schritt bleibt
        w.checkpoint();
        assert!(w.fold_steps_since(mark));
        assert_eq!(w.step_mark(), mark);
        // mit Projektdaten (Blattart): zurückgenommen
        w.checkpoint();
        w.mark_side();
        w.kp.as_mut().unwrap().sheet_kinds.insert(12, msproject::sheetkind::SheetKind::Principle);
        assert!(!w.fold_steps_since(mark));
        assert_eq!(w.kp.as_ref().unwrap().sheet_kinds, kinds);
        assert_eq!(w.step_mark(), mark);
    }
}
