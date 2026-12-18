//! Company scripts are data. Only a local binding made in the editor activates a trigger.
//! The binding remembers the approved code. External edits run as proposals until approved again.

use crate::Workspace;
use kxagents::agents::{Agent, ChatSession, Scope};
use kxagents::flow::Mode;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct Studio {
    pub(super) draft: Option<(u64, String, String, String)>,
    recording: Option<String>,
    pub last: String,
    wire_starts: Vec<usize>,
    pending: Option<(u64, String, i64)>,
    resume: Option<(String, i64, u64)>,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Binding {
    pub agent: u64,
    pub name: String,
    pub trigger: String,
    pub proposal: bool,
    pub code: String,
}

fn folder() -> PathBuf {
    crate::base::settings::company_dir().join("Automationen")
}

fn file(dir: &Path, name: &str, ext: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.len() > 100 || name.trim() != name || !name.chars().all(|c| c.is_alphanumeric() || " -_".contains(c)) {
        return Err("Name aus Buchstaben, Zahlen, Leerzeichen, - und _ angeben.".into());
    }
    let path = dir.join(format!("{name}.{ext}"));
    if path.is_symlink() {
        return Err("Keine Verknüpfungen im Firmenordner verwenden.".into());
    }
    Ok(path)
}

fn read(path: &Path) -> Result<String, String> {
    let meta = path.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() || meta.len() > 512 * 1024 {
        return Err("Datei fehlt oder ist grösser als 512 KiB.".into());
    }
    std::fs::read_to_string(path).map_err(|e| e.to_string())
}

fn names(dir: &Path, ext: &str) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let p = e.path();
            if p.extension()?.to_str()? != ext {
                return None;
            }
            let name = p.file_stem()?.to_str()?;
            file(dir, name, ext).ok().map(|_| name.to_string())
        })
        .collect();
    names.sort();
    names
}

impl Workspace {
    fn bindings_path(&self) -> Result<PathBuf, String> {
        self.ai.store_path.as_ref().map(|p| p.with_file_name("automations.json")).ok_or_else(|| "Kein lokaler Agentenordner.".into())
    }

    fn bindings(&self) -> Result<Vec<Binding>, String> {
        let Ok(path) = self.bindings_path() else { return Ok(vec![]) };
        if !path.try_exists().map_err(|e| e.to_string())? {
            return Ok(vec![]);
        }
        let (dir, list): (PathBuf, Vec<Binding>) = serde_json::from_slice(&std::fs::read(path).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        Ok(if dir == folder() { list } else { vec![] })
    }

    /// A company definition enters the normal editor as an unsaved draft.
    pub fn company_agent(&self, name: &str) -> Result<Agent, String> {
        let dir = crate::base::settings::company_dir().join("Agenten");
        let mut a: Agent = serde_json::from_str(&read(&file(&dir, name, "json")?)?).map_err(|e| e.to_string())?;
        a.builtin = None;
        a.perms.dispatch = false;
        a.id = 0;
        Ok(a)
    }

    pub fn studio_info(&self, agent: u64) -> Result<Value, String> {
        let dir = folder();
        let agents = names(&crate::base::settings::company_dir().join("Agenten"), "json");
        let allowed = self.ai.agents.get(agent).and_then(|a| a.tools.as_ref());
        let draft = self.automations.draft.as_ref().filter(|d| d.0 == agent);
        let active: Vec<_> = self.bindings()?.into_iter().map(|b| (b.name, b.trigger)).collect();
        Ok(json!({"active":active, "agents":agents, "files":names(&dir,"ts"), "folder":dir, "draft":draft, "last":self.automations.last,
          "recording":self.automations.recording.is_some(), "types":super::script::script_types(),
          "tools":super::register::infos().iter().filter(|i| super::script::in_scripts(i.name) && allowed.is_none_or(|list| list.iter().any(|n| n==i.name))).map(|i| i.name).collect::<Vec<_>>() }))
    }

    pub fn studio_load(&self, name: String, agent: u64) -> Result<Binding, String> {
        let code = read(&file(&folder(), &name, "ts")?)?;
        let mut b = self.bindings()?.into_iter().find(|b| b.name == name).unwrap_or_else(|| Binding { agent, name, code: String::new(), trigger: String::new(), proposal: true });
        b.proposal |= b.code != code;
        b.code = code;
        Ok(b)
    }

    /// A missing or broken script must never trap the user in a failing save trigger.
    pub fn studio_disable(&self, name: &str) -> Result<(), String> {
        let mut list = self.bindings()?;
        list.retain(|b| b.name != name);
        let bytes = serde_json::to_vec_pretty(&(folder(), list)).map_err(|e| e.to_string())?;
        kxmodel::files::write_atomic(&self.bindings_path()?, &bytes).map_err(|e| e.to_string())
    }

    pub fn studio_save(&self, b: Binding, previous: Option<String>) -> Result<(), String> {
        let dir = folder();
        let path = file(&dir, &b.name, "ts")?;
        if b.code.len() > 512 * 1024 || b.code.trim().is_empty() {
            return Err("Skript mit höchstens 512 KiB angeben.".into());
        }
        if !matches!(b.trigger.as_str(), "" | "save" | "sheet" | "export") && b.trigger.strip_prefix("command:").is_none_or(|id| crate::commands::spec(id).is_none()) {
            return Err("Unbekannter Auslöser.".into());
        }
        if !b.trigger.is_empty() && self.ai.agents.get(b.agent).is_none() {
            return Err("Agent fehlt.".into());
        }
        let mut list = self.bindings()?;
        let config = self.bindings_path()?;
        if !b.trigger.is_empty() && list.iter().any(|old| old.trigger == b.trigger && !old.name.eq_ignore_ascii_case(&b.name)) {
            return Err("Dieser Auslöser ist schon belegt. Zuerst das andere Skript auf manuell stellen.".into());
        }
        if path.try_exists().map_err(|e| e.to_string())?.then(|| read(&path)).transpose()? != previous {
            return Err("Datei wurde geändert oder existiert bereits. Zuerst neu laden.".into());
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let write = |p: &Path, data: &[u8]| kxmodel::files::write_atomic(p, data).map_err(|e| e.to_string());
        write(&dir.join("kloxy.d.ts"), super::script::script_types().as_bytes())?;
        write(&path, b.code.as_bytes())?;
        list.retain(|old| !old.name.eq_ignore_ascii_case(&b.name));
        if !b.trigger.is_empty() {
            list.push(b);
        }
        write(&config, &serde_json::to_vec_pretty(&(dir, list)).map_err(|e| e.to_string())?)
    }

    fn studio_task(&mut self, agent: u64, page: i64) -> Result<u64, String> {
        if !self.doc.is_open() {
            return Err("Zuerst ein Schema öffnen.".into());
        }
        self.doc.proposal.guard()?;
        if self.ai.task_active() {
            return Err("Zuerst den laufenden Auftrag abschliessen.".into());
        }
        let a = self.ai.agents.get(agent).ok_or("Agent fehlt.")?.clone();
        if a.builtin.is_some() || a.perms.dispatch || matches!(&a.scope,Scope::Project(key) if self.doc.project_path().map(|p| p.to_string_lossy()).as_deref()!=Some(key.as_str())) {
            return Err("Agent in diesem Projekt nicht verfügbar.".into());
        }
        let id = self.new_task_id_pub();
        let page = self.valid_page(page);
        let mut task = ChatSession::new(id, &a, self.doc.task_key(), self.doc.open_title(), super::agents::task_defaults());
        task.ctx_page = page;
        task.mode = Mode::Approve;
        self.ai.sessions.push(task);
        if let Err(e) = self.may_call(self.ai.sessions.len() - 1, "run_script", &json!({})) {
            self.ai.sessions.pop();
            return Err(e);
        }
        Ok(id)
    }

    /// Keep the design conversation visible in the normal task list.
    pub fn studio_request(&mut self, agent: u64, request: &str) -> Result<u64, String> {
        if request.trim().is_empty() {
            return Err("Auftrag fehlt.".into());
        }
        let page = self.valid_page(self.view.page());
        let id = self.studio_task(agent, page)?;
        self.automations.draft = None;
        let instructions = "Entwirf eine Automation. Verwende run_script mit dem Feld automation (kurzer Dateiname ohne Endung) und code für genau einen Probelauf als Vorschlag. Verwende ausschliesslich die erlaubten kx-Funktionen. Speichere nichts selbst.";
        self.ai_send(id, &format!("{instructions} Auftrag: {request}"), page)?;
        Ok(id)
    }

    /// A trial never borrows another task's proposal, history or mode.
    pub fn studio_run(&mut self, agent: u64, code: &str, page: i64, proposal: bool) -> Result<Value, String> {
        let id = self.studio_task(agent, page)?;
        let result = self.ai_tool(id, "run_script", &json!({"code":code}));
        let review = self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id == id && (!p.settings.is_empty() || !p.point_edits.is_empty()));
        if review {
            // The proposal card belongs to its chat. Keep the temporary task reachable until review.
            if let Some(i) = self.session_index(id) {
                self.ai.sessions[i].title = "Projektänderungen aus Automation".into();
                self.finish_task(i);
                self.ai.bump();
            }
        } else {
            self.ai.sessions.retain(|s| s.id != id);
        }
        let (v, _) = result?;
        // A trigger must see the pending proposal so it can resume once the planner accepts it.
        if !proposal && self.doc.proposal.current.as_ref().is_some_and(|p| p.settings.is_empty()) {
            self.accept_checked(false, false)?;
        }
        Ok(v)
    }

    pub fn studio_trigger(&mut self, event: &str, page: i64) -> Result<(), String> {
        if matches!(event, "save" | "export") && self.automations.resume.take().is_some_and(|(which, sheet, gen)| which == event && sheet == page && gen == self.doc.gen) {
            return Ok(());
        }
        for b in self.bindings()?.into_iter().filter(|b| b.trigger == event) {
            let code = read(&file(&folder(), &b.name, "ts")?).map_err(|e| format!("{}: {e}", b.name))?;
            let v = self.studio_run(b.agent, &code, page, b.proposal || code != b.code).map_err(|e| format!("{}: {e}", b.name))?;
            self.automations.last = format!("{}: {v}", b.name);
            if let Some(p) = &self.doc.proposal.current {
                self.automations.pending = Some((p.session_id, event.to_string(), page));
                return Err(format!("{} als Vorschlag prüfen.", b.name));
            }
        }
        Ok(())
    }
}

impl Studio {
    pub(super) fn accepted(&mut self, id: u64, gen: u64) {
        self.resume = self.pending.take().filter(|(task, _, _)| *task == id).map(|(_, event, page)| (event, page, gen));
    }

    pub fn toggle_recording(&mut self) -> Option<String> {
        self.wire_starts.clear();
        if self.recording.is_some() {
            return self.recording.take();
        }
        self.recording = Some(String::new());
        None
    }

    /// Record committed geometry after snapping and routing, never raw pointer events.
    pub(crate) fn drawn(&mut self, page: i64, name: &str, args: impl FnOnce() -> Value) {
        if let Some(code) = &mut self.recording {
            if name == "draw_wire" {
                self.wire_starts.push(code.len());
            } else {
                self.wire_starts.clear();
            }
            code.push_str(&format!("// Freihand, Blattkoordinaten\nkx.open_page({{page:{page}}});\nkx.{name}({});\n", args()));
        }
    }

    pub(crate) fn line_back(&mut self) {
        if let (Some(code), Some(start)) = (&mut self.recording, self.wire_starts.pop()) {
            code.truncate(start);
        }
    }

    fn command(&mut self, id: &str, arg: Option<&str>, handles: Vec<u64>, page: i64) {
        let Some(script) = &mut self.recording else { return };
        self.wire_starts.clear();
        if matches!(id, "tool.line" | "tool.point" | "tool.place" | "tool.text" | "tool.text.commit") {
            return;
        }
        if !super::commands::allowed_for(true).iter().any(|(cmd, _)| *cmd == id) {
            script.push_str(&format!("// Kein Skriptwerkzeug für {}\n", json!(id)));
            return;
        }
        let mut call = json!({"id":id,"handles":handles});
        if let Some(arg) = arg.filter(|s| !s.is_empty()) {
            match id {
                "insert.net" => {
                    call["own"] = json!(arg.starts_with("own:"));
                    call["target"] = json!(arg.strip_prefix("own:").unwrap_or(arg));
                }
                "insert.kit" => {
                    if let Some((name, x)) = arg.rsplit_once('@').and_then(|(n, x)| Some((n, x.parse::<f64>().ok()?))) {
                        call["x"] = json!(x);
                        call["target"] = json!(name);
                    } else {
                        call["target"] = json!(arg);
                    }
                }
                "arr.scale" => call["percent"] = json!(arg.parse::<u32>().ok()),
                "term.number" | "cable.number" | "cable.wirenums" => {
                    if arg == "entfernen" {
                        call["remove"] = json!(true);
                    }
                    for pair in arg.split(';') {
                        let Some((key, v)) = pair.split_once('=') else { continue };
                        match key {
                            "leiste" | "kabel" => call["target"] = json!(v),
                            "start" => call["start"] = json!(v.parse::<i64>().ok()),
                            "vorsatz" => call["prefix"] = json!(v),
                            "nur" => call["only_numbers"] = json!(v == "ja"),
                            "namen" => call["names"] = json!(v == "ja"),
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
        if matches!(id, "term.number" | "cable.number") && call.get("target").is_none() {
            call["all"] = json!(true);
        }
        script.push_str(&format!("kx.open_page({{page:{page}}});\nkx.run_command({call});\n"));
    }
}

impl Workspace {
    /// Only UI events trigger automations. Commands issued by scripts cannot re-enter them.
    pub fn studio_command(&mut self, id: &str, arg: Option<&str>) -> crate::CommandOut {
        let page = self.view.page();
        if matches!(id, "file.save" | "file.saveas") {
            if let Err(e) = self.studio_trigger("save", page) {
                return crate::out::no(self, e);
            }
        }
        let handles = if self.automations.recording.is_some() { self.view.selection().iter().copied().map(kxmodel::handle).collect() } else { vec![] };
        let mut out = crate::exec_arg(self, id, arg);
        if out.ok {
            self.automations.command(id, arg, handles, page);
            if let Err(e) = self.studio_trigger(&format!("command:{id}"), page) {
                out.message = format!("{} {e}", out.message)
            }
            if out.gen != self.doc.gen {
                out.gen = self.doc.gen;
                out.flags = Some(self.flags());
                out.changed = self.doc.book_pages().iter().map(|p| p.0).collect();
            }
        }
        out
    }

    pub fn studio_sheet(&mut self, num: i64, mut out: crate::pages::PageOut) -> crate::pages::PageOut {
        if let Err(e) = self.studio_trigger("sheet", num) {
            out.message = format!("{} {e}", out.message)
        }
        out.info = self.info();
        out
    }
}
