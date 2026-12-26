//! Extracted readings are evidence only. Review remains a planner action.
use super::engineering::answered;
use crate::docs::readings::{self, Reading};
use crate::workspace::Workspace;
use kxagents::answer::Answer;
use kxproject::planning::{Authority, Request};
use kxsdk::api::tools::registry::ToolResult;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanningInput {
    /// Schreibgeschützter Vergleich als JSON-Text mit kind (rooms, pump_candidates, selection, capacity, context, advice) und data. Für advice: {revision,request:{targets,key?,required?,delegated?,pump?,deferred?,incomplete?,design?}}. Für context: {revision,query} mit op intake, overview, search, resolve, trace, explain, evidence oder readiness.
    #[serde(default)]
    study: Option<String>,
    /// Projektstand aus der letzten Abfrage. Leer nur zum Lesen.
    #[serde(default)]
    revision: String,
    /// brief, principle, hardware, electrical oder workshop.
    #[serde(default)]
    target: Option<String>,
    /// Kennung der Anlage oder des Raumtyps für eine gezielte Abfrage.
    #[serde(default)]
    scope: Option<String>,
    #[serde(default)]
    offset: usize,
    /// Ohne Zeilen nur lesen. Höchstens 100 Belege.
    #[serde(default)]
    rows: Vec<Reading>,
    /// Nur nach Prüfung mit dem Token der identischen Vorschau in den Vorschlag aufnehmen.
    #[serde(default)]
    token: Option<String>,
}
impl Workspace {
    pub(crate) fn ai_planning(&mut self, si: usize, input: PlanningInput) -> ToolResult {
        let actions = readings::actions(input.rows)?;
        let target = serde_json::from_value(json!(input.target.as_deref().unwrap_or("brief"))).map_err(|e| e.to_string())?;
        if let Some(study) = input.study {
            if !actions.is_empty() || input.token.is_some() {
                return Err("Vergleich einzeln abrufen".into());
            }
            let task = self.ai.sessions[si].id;
            let input: Value = serde_json::from_str(&study).map_err(|e| e.to_string())?;
            let advice = input["kind"] == "advice";
            if advice {
                self.ai.sessions[si].drawing_preview = None;
                if let Some(guard) = self.drawing_guards.get_mut(&task) {
                    guard.last = None;
                }
            }
            let result = self.study(input, Some(task))?;
            if advice && self.owner_of(si) == task {
                let mut card = json!({"state":result["state"],"next":result["next"],"available":result["available"],
                    "revision":result["revision"],"screening":result["screening"]});
                if card.to_string().len() > 16384 {
                    card = json!({"state":"oversize"});
                }
                let revision = self.doc.project_revision();
                if let Some(guard) = self.drawing_guards.get_mut(&task) {
                    guard.last = Some((self.doc.gen, revision, card));
                }
            }
            return Ok((result, "Abfrage abgeschlossen. Keine Freigabe.".into()));
        }
        let request = Request { actions, revision: input.revision, target };
        let mut view = self.planning_preview(&request, Authority::Proposal)?;
        let message = if let Some(token) = input.token {
            if request.actions.is_empty() {
                return Err("Belege fehlen.".into());
            }
            self.ai_in_proposal(si, "Anlagenplanung", |w| w.planning_commit(&request, Authority::Proposal, &token))?
        } else {
            "Anlagenplanung · Vorschau".into()
        };
        let changed: std::collections::BTreeSet<_> = view["impact"]["affected"].as_array().into_iter().flatten().filter_map(Value::as_str).map(String::from).collect();
        let snapshot = &view["snapshot"];
        let mut answer: Answer<Value> = Answer::new(self.doc.revision_of(&[]));
        let items = snapshot["items"].as_object().ok_or("Planung fehlt.")?;
        let mut total = 0;
        let mut blockers = 0;

        let mut by_id = std::collections::BTreeMap::<&str, Vec<&Value>>::new();
        for question in snapshot["readiness"]["questions"].as_array().into_iter().flatten() {
            if let Some(id) = question["id"].as_str() {
                by_id.entry(id).or_default().push(question);
            }
        }
        for (id, item) in items {
            if input.scope.as_ref().is_some_and(|key| key != id && item["parent"] != *key) {
                continue;
            }
            if !request.actions.is_empty() && !changed.contains(id) {
                continue;
            }
            let questions = by_id.remove(id.as_str()).unwrap_or_default();
            blockers += questions.iter().filter(|q| q["blocker"] == true).count();
            if total >= input.offset && answer.items.len() < 25 {
                answer.items.push(json!({"id":id,"item":item,"count":snapshot["counts"][id],"questions":questions}));
            }
            total += 1;
        }
        let (mut value, line) = answered(&answer, message)?;
        value["planning_revision"] = snapshot["revision"].clone();
        value["total"] = json!(total);
        value["blockers"] = json!(blockers);
        for key in ["sheets", "io", "traces", "lists", "functions"] {
            value[key] = view[key].take();
        }
        value["checks"] = view["impact"]["checks"].take();
        value["base"] = json!(request.revision);
        value["token"] = view["token"].take();
        Ok((value, line))
    }
}
