//! Subtasks and write right.
//!
//! - **`run_agents`**: an agent with the right "Unteraufträge vergeben" (the lead) starts 1–4 other agents as
//!   subtasks. It stops (card "wartet auf Unteraufträge") until all are done, and then gets their reports and
//!   the new findings of the check gate as the result. Subtasks are ordinary tasks with `parent`; they stand
//!   indented in the list, their history can be opened.
//! - **One proposal**: subtasks write into the proposal of their task (`owner_of`). If several draw at the same time,
//!   each gets its own area and may only add to it (`check_area_call`).
//! - **Write right**: if a task wants to draw while the proposal of another is open, it waits (card "wartet
//!   auf Schreibrecht") instead of getting an error; after accepting or discarding its calls go on.

use super::register;
use crate::workspace::Workspace;
use kxagents::agents::{ChatSession, Status, Who};
use kxagents::flow::{Card, Mode};
use kxai::{Message, Part};
use serde_json::{json, Value};

/// At most this many subtasks in one call.
pub(crate) const MAX_CHILDREN: usize = 4;
/// Space of a field feeder around its terminal line: left, below, right, above.
const FEEDER_SPACE: [f64; 4] = [40.0, 150.0, 170.0, 30.0];

/// A subtask from `run_agents`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sub {
    pub agent: u64,
    pub task: String,
    pub area: Option<[f64; 4]>,
    pub page: Option<i64>,
}

/// Tools that do not change the schematic and do not stop the flow.
pub(crate) fn writes(name: &str) -> bool {
    !register::reads(name) && name != "run_agents" && !super::dispatch::is_tool(name)
}

/// A call of a subtask with an area: only read and add (`Team::Add` in the register; `connect` gives
/// no coordinates, its route stays near the two connections and avoids what already stands), only in the area.
pub(crate) fn check_area_call(area: [f64; 4], name: &str, input: &Value) -> Result<(), String> {
    if !register::in_area(name) {
        return Err("Mit eigenem Bereich darfst du nur lesen und hinzufügen. Löschen, Verschieben, Befehle und neue Blätter macht der Auftraggeber; schreib es in deinen Bericht.".into());
    }
    // a path alone cannot be checked against the area here
    if input.get("path").is_some_and(|p| !p.is_null()) && input.get("x").is_none_or(|x| x.is_null()) {
        return Err("Mit eigenem Bereich nenne x (in deinem Bereich) statt 'path'.".into());
    }
    let inside = |x: f64, y: f64| x >= area[0] - 0.5 && x <= area[2] + 0.5 && y >= area[1] - 0.5 && y <= area[3] + 0.5;
    let outside = |x: f64, y: f64| {
        format!("({x}, {y}) liegt ausserhalb deines Bereichs x {}…{}, y {}…{}. Dort arbeiten andere; schreib Verbindungen über die Grenze in deinen Bericht.", area[0], area[2], area[1], area[3])
    };
    if let (Some(x), Some(y)) = (input.get("x").and_then(|v| v.as_f64()), input.get("y").and_then(|v| v.as_f64())) {
        if !inside(x, y) {
            return Err(outside(x, y));
        }
        if name == "place_field_feeder" {
            let [l, d, r, u] = FEEDER_SPACE;
            if !inside(x - l, y - d) || !inside(x + r, y + u) {
                return Err(format!(
                    "Der Abgang braucht etwa {:.0} pt Breite und {:.0} pt Höhe um ({x}, {y}) und passt nicht in deinen Bereich x {}…{}, y {}…{}. Weiter innen setzen oder im Bericht melden.",
                    l + r,
                    d + u,
                    area[0],
                    area[2],
                    area[1],
                    area[3]
                ));
            }
        }
    }
    if let Some(pts) = input.get("points").and_then(|p| p.as_array()) {
        for p in pts {
            if let (Some(x), Some(y)) = (p.get(0).and_then(|v| v.as_f64()), p.get(1).and_then(|v| v.as_f64())) {
                if !inside(x, y) {
                    return Err(outside(x, y));
                }
            }
        }
    }
    Ok(())
}

impl Workspace {
    /// Whose proposal this task writes into: the client of a subtask, else its own.
    pub(crate) fn owner_of(&self, i: usize) -> u64 {
        let s = &self.ai.sessions[i];
        s.parent.unwrap_or(s.id)
    }

    /// A writing call would have to wait: the open proposal belongs to another task.
    pub(crate) fn write_blocked(&self, i: usize) -> Option<String> {
        let p = self.doc.proposal.current.as_ref()?;
        (p.session_id != self.owner_of(i)).then(|| p.agent.clone())
    }

    /// Costs of a task with its subtasks.
    pub(crate) fn tree_cost(&self, i: usize) -> f64 {
        let id = self.ai.sessions[i].id;
        self.ai.sessions[i].cost + self.ai.sessions.iter().filter(|s| s.parent == Some(id)).map(|s| s.cost).sum::<f64>()
    }

    /// Text for the system prompt of the client: the agents it can use, with "Wann einsetzen".
    pub(crate) fn team_text(&self, lead_agent: u64) -> String {
        let key = self.doc.project_path().map(|p| p.to_string_lossy().to_string());
        self.ai
            .agents
            .visible(key.as_deref())
            .into_iter()
            .filter(|a| a.id != lead_agent && !a.perms.dispatch)
            .map(|a| {
                let can = if a.builtin.is_some() {
                    "ohne KI, nur prüfen"
                } else if a.perms.draw {
                    "zeichnet"
                } else if a.perms.tag {
                    "ändert Kennzeichen"
                } else {
                    "liest nur"
                };
                format!("- {} ({can}): {}", a.name, if a.when.trim().is_empty() { a.desc.as_str() } else { a.when.as_str() })
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Reads `run_agents {tasks: [{agent, task, area?, page?}]}`: 1–4, agents by name, writing ones with their own area,
    /// if several draw at the same time; areas do not overlap and lie within the drawing frame.
    pub(crate) fn parse_subs(&mut self, lead_i: usize, input: &Value) -> Result<Vec<Sub>, String> {
        let arr = input.get("tasks").and_then(|t| t.as_array()).ok_or("Parameter 'tasks' fehlt (Liste von Unteraufträgen)")?;
        if arr.is_empty() || arr.len() > MAX_CHILDREN {
            return Err(format!("1 bis {MAX_CHILDREN} Unteraufträge angeben (es waren {}).", arr.len()));
        }
        let lead = &self.ai.sessions[lead_i];
        let (lead_agent, lead_page) = (lead.agent, lead.ctx_page);
        let key = self.doc.project_path().map(|p| p.to_string_lossy().to_string());
        let mut subs: Vec<Sub> = Vec::new();
        for (n, t) in arr.iter().enumerate() {
            let name = t.get("agent").and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
            let agent = self
                .ai
                .agents
                .visible(key.as_deref())
                .into_iter()
                .find(|a| !a.perms.dispatch && a.name.eq_ignore_ascii_case(name))
                .cloned()
                .ok_or_else(|| format!("Unterauftrag {}: Agent „{name}“ gibt es nicht. Wähle einen aus der Liste im Systemprompt.", n + 1))?;
            if agent.id == lead_agent {
                return Err(format!("Unterauftrag {}: du kannst dich nicht selbst beauftragen; zeichne das selbst.", n + 1));
            }
            if self.ai_access(&agent).is_err() && agent.builtin.is_none() {
                return Err(format!("Unterauftrag {}: „{}“ ist nicht bereit (kein KI-Zugang).", n + 1, agent.name));
            }
            let task = t.get("task").and_then(|v| v.as_str()).map(str::trim).filter(|s| !s.is_empty()).ok_or_else(|| format!("Unterauftrag {} ({}): 'task' fehlt", n + 1, agent.name))?.to_string();
            let page = t.get("page").and_then(|v| v.as_i64());
            // paths [from, to] = area over the full height of the drawing frame (this is how a circuit sheet is divided)
            let lane = match t.get("paths").and_then(|v| v.as_array()) {
                None => None,
                Some(p) => {
                    let p: Vec<i64> = p.iter().filter_map(|x| x.as_i64()).collect();
                    if p.len() != 2 {
                        return Err(format!("{}: 'paths' braucht [von, bis]", agent.name));
                    }
                    let (a, b) = (p[0].min(p[1]), p[0].max(p[1]));
                    let pg = page.unwrap_or(lead_page);
                    let h = self.doc.have_page(pg).then(|| self.doc.header(pg)).flatten().ok_or_else(|| format!("{}: Blatt {pg} gibt es nicht", agent.name))?;
                    let (pw, first, f) = (h.path_width(), h.first_path(), h.frame);
                    let last = first + (((f[0] + f[2] - h.zero[0]) / pw).floor() as i64 - 1).max(0);
                    if a < first || b > last {
                        return Err(format!("{}: Blatt {pg} hat die Pfade {first} bis {last}", agent.name));
                    }
                    let x0 = (h.zero[0] + pw * (a - first) as f64).max(f[0]);
                    let x1 = (h.zero[0] + pw * (b - first + 1) as f64).min(f[0] + f[2]);
                    Some([x0, f[1], x1, f[1] + f[3]])
                }
            };
            let area = match t.get("area").and_then(|v| v.as_array()) {
                None => lane,
                Some(a) => {
                    let a: Vec<f64> = a.iter().filter_map(|x| x.as_f64()).collect();
                    if a.len() != 4 {
                        return Err(format!("{}: 'area' braucht [x0, y0, x1, y1]", agent.name));
                    }
                    let area = [a[0].min(a[2]), a[1].min(a[3]), a[0].max(a[2]), a[1].max(a[3])];
                    if area[2] - area[0] < 40.0 || area[3] - area[1] < 40.0 {
                        return Err(format!("{}: Bereich zu klein (mindestens 40 × 40)", agent.name));
                    }
                    let pg = page.unwrap_or(lead_page);
                    if let Some(f) = self.doc.have_page(pg).then(|| self.doc.header(pg)).flatten().map(|h| h.frame) {
                        if area[0] < f[0] - 0.5 || area[1] < f[1] - 0.5 || area[2] > f[0] + f[2] + 0.5 || area[3] > f[1] + f[3] + 0.5 {
                            return Err(format!("{}: Bereich liegt ausserhalb des Zeichenrahmens {f:?}", agent.name));
                        }
                    }
                    Some(area)
                }
            };
            let overlap =
                area.and_then(|a| subs.iter().find(|o| o.area.is_some_and(|b| o.page.unwrap_or(lead_page) == page.unwrap_or(lead_page) && a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3])));
            if let Some(o) = overlap {
                let other = self.ai.agents.get(o.agent).map(|x| x.name.clone()).unwrap_or_default();
                return Err(format!("Die Pfade von {other} und {} überschneiden sich. Jeder zeichnende Unterauftrag braucht eigene Pfade.", agent.name));
            }
            subs.push(Sub { agent: agent.id, task, area, page });
        }
        // only whoever draws on the same sheet as another needs own paths; on different sheets nobody disturbs
        let writers: Vec<&Sub> = subs.iter().filter(|s| self.ai.agents.get(s.agent).is_some_and(|a| a.perms.draw || a.perms.tag)).collect();
        for w in &writers {
            let pg = w.page.unwrap_or(lead_page);
            let shared = writers.iter().filter(|o| o.page.unwrap_or(lead_page) == pg).count() > 1;
            if shared && w.area.is_none() {
                return Err(format!(
                    "Mehrere Unteraufträge zeichnen zugleich auf Blatt {pg}: gib jedem eigene Pfade ('paths': [von, bis]), verteile sie auf verschiedene Blätter oder vergib sie nacheinander."
                ));
            }
        }
        Ok(subs)
    }

    /// Only for tests: reads and checks `run_agents`; returns the number of subtasks.
    #[doc(hidden)]
    pub fn ai_parse_subs_for_test(&mut self, lead_i: usize, input: &Value) -> Result<usize, String> {
        self.parse_subs(lead_i, input).map(|v| v.len())
    }

    /// Starts the subtasks of the task at index `lead_i`; returns their ids. Each gets its task as the first
    /// message, with the frame (who commissions, area, do not ask back, report at the end).
    pub(crate) fn start_children(&mut self, lead_i: usize, subs: Vec<Sub>) -> Vec<u64> {
        let lead = &self.ai.sessions[lead_i];
        let (lead_id, lead_page, project, project_title, lead_mode) = (lead.id, lead.ctx_page, lead.project.clone(), lead.project_title.clone(), self.mode_of(lead_i));
        let lead_name = self.ai.agents.get(lead.agent).map(|a| a.name.clone()).unwrap_or_else(|| "Auftraggeber".into());
        let mut ids = Vec::new();
        for sub in subs {
            let Some(agent) = self.ai.agents.get(sub.agent).cloned() else { continue };
            let id = self.new_task_id_pub();
            let page = sub.page.unwrap_or(lead_page);
            let mut s = ChatSession::new(id, &agent, project.clone(), project_title.clone(), super::agents::task_defaults());
            s.parent = Some(lead_id);
            s.area = sub.area;
            s.limit = 0.0;
            // a subtask proposes and never takes over by itself, and does no more than its lead's mode allows
            s.mode = if agent.perms.draw || agent.perms.tag { Mode::Approve.min(lead_mode) } else { Mode::Ask };
            s.title = format!("{}: {}", agent.name, kxagents::tasks::title_from(&sub.task));
            self.ai.sessions.push(s);
            ids.push(id);
            let area = sub.area.map(|a| format!(" Dein Bereich: x {}…{}, y {}…{} auf Blatt {page}; zeichne nur darin und füge nur hinzu.", a[0], a[2], a[1], a[3])).unwrap_or_default();
            let text = format!("[Unterauftrag von {lead_name}]{area} Du kannst nicht nachfragen: entscheide selbst im Rahmen des Auftrags. Schliesse mit einem kurzen Bericht: was erledigt ist (mit Kennzeichen), was offen bleibt.\n\n{}", sub.task);
            if let Err(e) = self.ai_send(id, &text, page) {
                if let Some(c) = self.ai.sessions.iter_mut().find(|c| c.id == id) {
                    c.push(Who::System, format!("Nicht gestartet: {e}"), vec![]);
                    c.status = Status::Done;
                }
            }
        }
        self.ai.bump();
        ids
    }

    /// If all subtasks of a waiting task are done, it gets their reports and goes on.
    pub(crate) fn check_children(&mut self) {
        loop {
            let ready = self.ai.sessions.iter().position(|s| match &s.card {
                Some(Card::Children { children, .. }) => {
                    children.iter().all(|c| self.ai.sessions.iter().find(|x| x.id == *c).is_none_or(|x| x.pending.is_none() && x.status != Status::Running && x.card.is_none()))
                }
                _ => false,
            });
            let Some(i) = ready else { return };
            let Some(Card::Children { id, children }) = self.ai.sessions[i].card.clone() else { return };
            let reports: Vec<Value> = children
                .iter()
                .filter_map(|c| self.ai.sessions.iter().find(|x| x.id == *c))
                .map(|c| {
                    let agent = self.ai.agents.get(c.agent).map(|a| a.name.clone()).unwrap_or_default();
                    let report: String = c.msgs.iter().rev().find(|m| matches!(m.who, Who::Agent) && !m.text.trim().is_empty()).map(|m| m.text.chars().take(1500).collect()).unwrap_or_default();
                    let problems: Vec<String> = c
                        .msgs
                        .iter()
                        .filter(|m| m.who == Who::System)
                        .map(|m| m.text.clone())
                        .chain(c.msgs.iter().flat_map(|m| m.items.iter().filter(|it| it.warn).map(|it| it.text.clone())))
                        .take(6)
                        .collect();
                    json!({ "agent": agent, "title": c.title, "status": c.status.label_key(), "report": report, "problems": problems, "area": c.area })
                })
                .collect();
            let gate = match self.doc.proposal.current.as_ref().map(|p| p.session_id) {
                Some(owner) if owner == self.ai.sessions[i].id => self.gate_state().err().map(|v| v.into_iter().take(12).collect::<Vec<_>>()).unwrap_or_default(),
                _ => Vec::new(),
            };
            let n = reports.len();
            self.ai.sessions[i].push(Who::System, format!("{n} Unteraufträge fertig."), vec![]);
            self.resume_with(i, &id, json!({ "done": true, "reports": reports, "gate_findings": gate, "next": "Prüfe die Berichte, zeichne Verbindungen über Bereichsgrenzen selbst, behebe die Befunde des Prüf-Tors und schliesse mit deinem Bericht." }));
        }
    }

    /// A proposal is accepted or discarded: waiting tasks go on (one after the other; whoever meets
    /// a foreign proposal again waits on).
    pub(crate) fn release_write_waiters(&mut self) {
        let waiting: Vec<u64> = self.ai.sessions.iter().filter(|s| matches!(s.card, Some(Card::Lock { .. }))).map(|s| s.id).collect();
        for id in waiting {
            let Some(i) = self.session_index(id) else { continue };
            if self.write_blocked(i).is_some() {
                continue;
            }
            let Some(Card::Lock { calls, .. }) = self.ai.sessions[i].card.take() else { continue };
            self.ai.sessions[i].status = Status::Running;
            self.ai.sessions[i].push(Who::System, "Schreibrecht frei: weiter.", vec![]);
            self.run_calls(i, calls, Vec::new());
        }
    }

    /// Runs the tool calls of an answer (after waiting for write right) and sends the results on.
    fn run_calls(&mut self, i: usize, calls: Vec<(String, String, Value)>, mut items: Vec<kxagents::agents::Item>) {
        let mut results = std::mem::take(&mut self.ai.sessions[i].held);
        for (k, (id, name, input)) in calls.iter().enumerate() {
            if writes(name) {
                if let Some(owner) = self.write_blocked(i) {
                    let s = &mut self.ai.sessions[i];
                    s.held = results;
                    s.card = Some(Card::Lock { calls: calls[k..].to_vec(), owner });
                    s.status = Status::Waiting;
                    self.ai.bump();
                    return;
                }
            }
            self.tool_step(i, id.clone(), name, input, &mut results, &mut items);
        }
        let s = &mut self.ai.sessions[i];
        if !items.is_empty() {
            s.push(Who::Agent, String::new(), items);
        }
        s.conversation.push(Message::tool_results(results));
        self.ai.bump();
        self.send_round(i);
    }

    /// On loading: a card that waited for something running (subtasks, write right) does not exist any more after the
    /// restart. Its calls get a result (the conversation stays valid), the task is interrupted.
    pub(crate) fn settle_after_restart(s: &mut ChatSession) -> bool {
        let ids: Vec<String> = match &s.card {
            Some(Card::Children { id, .. }) => vec![id.clone()],
            Some(Card::Lock { calls, .. }) => calls.iter().map(|c| c.0.clone()).collect(),
            _ => return false,
        };
        let mut held = std::mem::take(&mut s.held);
        for id in ids {
            held.push(Part::ToolResult { id, content: "kloxy.ai wurde neu gestartet; dieser Schritt lief nicht zu Ende. Lies das Blatt neu.".into(), is_error: true });
        }
        s.conversation.push(Message::tool_results(held));
        s.card = None;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_helper_with_an_area_only_adds_inside() {
        let area = [100.0, 100.0, 400.0, 600.0];
        assert!(check_area_call(area, "place_symbol", &json!({"x": 200, "y": 300})).is_ok());
        assert!(check_area_call(area, "place_symbol", &json!({"x": 500, "y": 300})).unwrap_err().contains("ausserhalb"));
        assert!(check_area_call(area, "draw_wire", &json!({"points": [[200, 300], [200, 700]]})).is_err());
        // a path alone cannot be checked against the area; with x it can
        assert!(check_area_call(area, "place_symbol", &json!({"symbol_id": "X", "path": 3})).unwrap_err().contains("statt 'path'"));
        assert!(check_area_call(area, "connect", &json!({"links": [{"from": "-K1:13", "to": "-X1:5"}]})).is_ok());
        assert!(check_area_call(area, "place_field_feeder", &json!({"x": 120, "y": 300})).unwrap_err().contains("Abgang"));
        for t in ["delete_objects", "move_objects", "run_command", "add_page", "fix_standard"] {
            assert!(check_area_call(area, t, &json!({})).unwrap_err().contains("nur lesen und hinzufügen"), "{t}");
        }
        assert!(check_area_call(area, "get_page", &json!({})).is_ok());
        assert!(writes("place_symbol") && !writes("get_page") && !writes("run_agents") && !writes("ask_user"));
    }
}
