//! Unteraufträge und Schreibrecht (K3, docs/ki-agenten-konzept.md 5).
//!
//! - **`run_agents`**: Ein Agent mit dem Recht „Unteraufträge vergeben“ (der Leiter) startet 1–4 andere Agenten als
//!   Unteraufträge. Er hält an (Karte „wartet auf Unteraufträge“), bis alle fertig sind, und bekommt dann ihre Berichte und
//!   die neuen Befunde des Prüf-Tors als Ergebnis. Unteraufträge sind gewöhnliche Aufträge mit `parent`; sie stehen
//!   eingerückt in der Liste, man kann ihren Verlauf öffnen.
//! - **Ein Vorschlag**: Unteraufträge schreiben in den Vorschlag ihres Auftrags (`owner_of`). Zeichnen mehrere gleichzeitig,
//!   bekommt jeder einen eigenen Bereich und darf darin nur hinzufügen (`check_area_call`, wie die Helfer der egui-App).
//! - **Schreibrecht**: Will ein Auftrag zeichnen, während der Vorschlag eines anderen offen ist, wartet er (Karte „wartet
//!   auf Schreibrecht“) statt einen Fehler zu bekommen; nach Übernehmen oder Verwerfen laufen seine Aufrufe weiter.

use super::agents::{ChatSession, Status, Who};
use super::flow::{Card, Mode, READ_TOOLS};
use crate::workspace::Workspace;
use msai::{Message, Part};
use serde_json::{json, Value};

/// Höchstens so viele Unteraufträge in einem Aufruf.
pub(crate) const MAX_CHILDREN: usize = 4;
/// Was ein Unterauftrag mit Bereich ausser Lesen tun darf: nur hinzufügen.
/// `connect` nennt keine Koordinaten: sein Weg bleibt nahe an den beiden Anschlüssen und meidet, was schon steht.
pub(crate) const ADD_TOOLS: [&str; 8] = ["place_symbol", "draw_wire", "connect", "add_junction", "add_text", "add_link", "set_device_tag", "place_field_feeder"];
/// Platz eines Feldabgangs um seine Klemmenlinie: links, unten, rechts, oben (aus der egui-App).
const FEEDER_SPACE: [f64; 4] = [40.0, 150.0, 170.0, 30.0];

/// Ein Unterauftrag aus `run_agents`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Sub {
    pub agent: u64,
    pub task: String,
    pub area: Option<[f64; 4]>,
    pub page: Option<i64>,
}

/// Werkzeuge, die das Schema nicht ändern und den Ablauf nicht anhalten.
pub(crate) fn writes(name: &str) -> bool {
    !READ_TOOLS.contains(&name) && !matches!(name, "run_agents" | "ask_user") && !super::dispatch::DISPATCH_TOOLS.contains(&name)
}

/// Ein Aufruf eines Unterauftrags mit Bereich: nur lesen und hinzufügen, nur im Bereich.
pub(crate) fn check_area_call(area: [f64; 4], name: &str, input: &Value) -> Result<(), String> {
    if !READ_TOOLS.contains(&name) && !ADD_TOOLS.contains(&name) {
        return Err("Mit eigenem Bereich darfst du nur lesen und hinzufügen. Löschen, Verschieben, Befehle und neue Blätter macht der Auftraggeber; schreib es in deinen Bericht.".into());
    }
    // ein Pfad allein lässt sich hier nicht gegen den Bereich prüfen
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
    /// Wem der Vorschlag gehört, in den dieser Auftrag schreibt: dem Auftraggeber eines Unterauftrags, sonst ihm selbst.
    pub(crate) fn owner_of(&self, i: usize) -> u64 {
        let s = &self.ai.sessions[i];
        s.parent.unwrap_or(s.id)
    }

    /// Ein schreibender Aufruf müsste warten: der offene Vorschlag gehört einem anderen Auftrag.
    pub(crate) fn write_blocked(&self, i: usize) -> Option<String> {
        let p = self.ai.proposal.as_ref()?;
        (p.session_id != self.owner_of(i)).then(|| p.agent.clone())
    }

    /// Kosten eines Auftrags samt seinen Unteraufträgen.
    pub(crate) fn tree_cost(&self, i: usize) -> f64 {
        let id = self.ai.sessions[i].id;
        self.ai.sessions[i].cost + self.ai.sessions.iter().filter(|s| s.parent == Some(id)).map(|s| s.cost).sum::<f64>()
    }

    /// Text für den Systemprompt des Auftraggebers: die Agenten, die er einsetzen kann, mit „Wann einsetzen“.
    pub(crate) fn team_text(&self, lead_agent: u64) -> String {
        let key = self.path.as_ref().map(|p| p.to_string_lossy().to_string());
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

    /// Liest `run_agents {tasks: [{agent, task, area?, page?}]}`: 1–4, Agenten nach Namen, schreibende mit eigenem Bereich,
    /// wenn mehrere zugleich zeichnen; Bereiche überschneiden sich nicht und liegen im Zeichenrahmen.
    pub(crate) fn parse_subs(&mut self, lead_i: usize, input: &Value) -> Result<Vec<Sub>, String> {
        let arr = input.get("tasks").and_then(|t| t.as_array()).ok_or("Parameter 'tasks' fehlt (Liste von Unteraufträgen)")?;
        if arr.is_empty() || arr.len() > MAX_CHILDREN {
            return Err(format!("1 bis {MAX_CHILDREN} Unteraufträge angeben (es waren {}).", arr.len()));
        }
        let lead = &self.ai.sessions[lead_i];
        let (lead_agent, lead_page) = (lead.agent, lead.ctx_page);
        let key = self.path.as_ref().map(|p| p.to_string_lossy().to_string());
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
            // Pfade [von, bis] = Bereich über die ganze Höhe des Zeichenrahmens (so teilt man ein Stromlaufblatt)
            let lane = match t.get("paths").and_then(|v| v.as_array()) {
                None => None,
                Some(p) => {
                    let p: Vec<i64> = p.iter().filter_map(|x| x.as_i64()).collect();
                    if p.len() != 2 {
                        return Err(format!("{}: 'paths' braucht [von, bis]", agent.name));
                    }
                    let (a, b) = (p[0].min(p[1]), p[0].max(p[1]));
                    let pg = page.unwrap_or(lead_page);
                    let h = self.session.as_mut().and_then(|s| s.ensure_loaded(pg).ok().and(s.doc(pg))).map(|d| d.header()).ok_or_else(|| format!("{}: Blatt {pg} gibt es nicht", agent.name))?;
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
                    if let Some(f) = self.session.as_mut().and_then(|s| s.ensure_loaded(pg).ok().and(s.doc(pg))).map(|d| d.header().frame) {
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
        // nur wer mit einem anderen auf demselben Blatt zeichnet, braucht eigene Pfade; auf verschiedenen Blättern stört keiner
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

    /// Nur für Tests: `run_agents` lesen und prüfen; liefert die Zahl der Unteraufträge.
    #[doc(hidden)]
    pub fn ai_parse_subs_for_test(&mut self, lead_i: usize, input: &Value) -> Result<usize, String> {
        self.parse_subs(lead_i, input).map(|v| v.len())
    }

    /// Startet die Unteraufträge des Auftrags an Stelle `lead_i`; liefert ihre ids. Jeder bekommt seinen Auftrag als erste
    /// Nachricht, mit dem Rahmen (wer beauftragt, Bereich, nicht nachfragen, Bericht am Schluss).
    pub(crate) fn start_children(&mut self, lead_i: usize, subs: Vec<Sub>) -> Vec<u64> {
        let lead = &self.ai.sessions[lead_i];
        let (lead_id, lead_page, project, project_title) = (lead.id, lead.ctx_page, lead.project.clone(), lead.project_title.clone());
        let lead_name = self.ai.agents.get(lead.agent).map(|a| a.name.clone()).unwrap_or_else(|| "Auftraggeber".into());
        let mut ids = Vec::new();
        for sub in subs {
            let Some(agent) = self.ai.agents.get(sub.agent).cloned() else { continue };
            let id = self.new_task_id_pub();
            let page = sub.page.unwrap_or(lead_page);
            let mut s = ChatSession::new(id, &agent, project.clone(), project_title.clone());
            s.parent = Some(lead_id);
            s.area = sub.area;
            s.limit = 0.0;
            s.mode = if agent.perms.draw || agent.perms.tag { Mode::Approve } else { Mode::Ask };
            s.title = format!("{}: {}", agent.name, super::tasks::title_from(&sub.task));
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

    /// Sind alle Unteraufträge eines wartenden Auftrags fertig, bekommt er ihre Berichte und läuft weiter.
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
            let gate = match self.ai.proposal.as_ref().map(|p| p.session_id) {
                Some(owner) if owner == self.ai.sessions[i].id => self.gate_state().err().map(|v| v.into_iter().take(12).collect::<Vec<_>>()).unwrap_or_default(),
                _ => Vec::new(),
            };
            let n = reports.len();
            self.ai.sessions[i].push(Who::System, format!("{n} Unteraufträge fertig."), vec![]);
            self.resume_with(i, &id, json!({ "done": true, "reports": reports, "gate_findings": gate, "next": "Prüfe die Berichte, zeichne Verbindungen über Bereichsgrenzen selbst, behebe die Befunde des Prüf-Tors und schliesse mit deinem Bericht." }));
        }
    }

    /// Ein Vorschlag ist übernommen oder verworfen: wartende Aufträge laufen weiter (einer nach dem anderen; wer danach
    /// wieder auf einen fremden Vorschlag trifft, wartet weiter).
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

    /// Führt Werkzeugaufrufe einer Antwort aus (nach dem Warten auf Schreibrecht) und schickt die Ergebnisse weiter.
    fn run_calls(&mut self, i: usize, calls: Vec<(String, String, Value)>, mut items: Vec<super::agents::Item>) {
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

    /// Beim Laden: eine Karte, die auf Laufendes wartete (Unteraufträge, Schreibrecht), gibt es nach dem Neustart nicht
    /// mehr. Ihre Aufrufe bekommen ein Ergebnis (das Gespräch bleibt gültig), der Auftrag ist unterbrochen.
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
        // ein Pfad allein lässt sich nicht gegen den Bereich prüfen; mit x schon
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
