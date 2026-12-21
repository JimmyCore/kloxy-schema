//! Extracted readings are evidence only. Review remains a planner action.
use super::engineering::answered;
use crate::workspace::Workspace;
use kxagents::answer::Answer;
use kxproject::planning::{Action, Authority, Evidence, Request, Source, Status};
use kxsdk::api::tools::registry::ToolResult;
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanningInput {
    /// Schreibgeschützter Vergleich als JSON-Text mit kind (rooms, selection, capacity) und data.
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
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
enum InputKind {
    Brief,
    PlantList,
    RoomSchedule,
    Principle,
    DataSheet,
}
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Reading {
    id: String,
    /// Nur für neue Einträge. plant, pump, valve, fan, damper, sensor, room_device, room_type oder room.
    kind: Option<String>,
    name: Option<String>,
    parent: Option<String>,
    quantity: Option<u32>,
    /// communication, power, actuation, medium, heating, cooling, ventilation, shading, sensor oder actuator.
    key: Option<String>,
    /// Belegter Text, Wahrheitswert oder Zahl in W oder kW. Alternative Lesarten einzeln liefern.
    value: Option<Value>,
    unit: Option<String>,
    input: InputKind,
    document: String,
    version: String,
    location: String,
    author: String,
}
impl Reading {
    fn actions(self, actions: &mut Vec<Action>) -> Result<(), String> {
        let label = match self.input {
            InputKind::Brief => "Gespräch",
            InputKind::RoomSchedule => "Raumliste",
            InputKind::PlantList => "Anlagenliste",
            InputKind::Principle => "Prinzip",
            InputKind::DataSheet => "Datenblatt",
        };
        if self.document.trim().is_empty() {
            return Err("Quelle fehlt.".into());
        }
        let source = Source { document: format!("{label} · {}", self.document), version: self.version, location: self.location, author: self.author };
        if let Some(kind) = self.kind {
            actions.push(Action::Add {
                id: self.id.clone(),
                kind: serde_json::from_value(json!(kind)).map_err(|e| e.to_string())?,
                name: self.name.ok_or("Name fehlt.")?,
                parent: self.parent,
                quantity: self.quantity,
                source: source.clone(),
            });
        } else if self.key.is_none() || self.name.is_some() || self.parent.is_some() || self.quantity.is_some() {
            return Err("Art oder Eigenschaft fehlt.".into());
        }
        if let Some(key) = self.key {
            let key = serde_json::from_value(json!(key)).map_err(|e| e.to_string())?;
            let value = serde_json::from_value(self.value.ok_or("Belegter Wert fehlt.")?).map_err(|e| e.to_string())?;
            actions.push(Action::Set { id: self.id, key, status: Status::Proposed, evidence: Evidence { value: Some(value), unit: self.unit.unwrap_or_default(), source }, reason: String::new() });
        } else if self.value.is_some() || self.unit.is_some() {
            return Err("Eigenschaft fehlt.".into());
        }
        Ok(())
    }
}

impl Workspace {
    pub(crate) fn ai_planning(&mut self, si: usize, input: PlanningInput) -> ToolResult {
        if input.rows.len() > 100 {
            return Err("Maximal 100 Belege.".into());
        }
        let mut actions = Vec::new();
        for (i, row) in input.rows.into_iter().enumerate() {
            row.actions(&mut actions).map_err(|e| format!("Zeile {} · {e}", i + 1))?;
        }
        let target = serde_json::from_value(json!(input.target.as_deref().unwrap_or("brief"))).map_err(|e| e.to_string())?;
        if let Some(study) = input.study {
            if !actions.is_empty() {
                return Err("Vergleich einzeln abrufen".into());
            }
            let result = self.study(serde_json::from_str(&study).map_err(|e| e.to_string())?)?;
            return Ok((result, "Varianten geprüft. Keine Freigabe.".into()));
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
