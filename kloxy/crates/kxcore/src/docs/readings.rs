//! Evidence supplied by a brief, shared by local job and agent planning.
use kxproject::planning::{Action, Evidence, Source, Status};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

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
pub(crate) struct Reading {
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

pub(crate) fn actions(rows: Vec<Reading>) -> Result<Vec<Action>, String> {
    if rows.len() > 100 {
        return Err("Maximal 100 Belege.".into());
    }
    let mut actions = Vec::new();
    for (i, row) in rows.into_iter().enumerate() {
        row.actions(&mut actions).map_err(|e| format!("Zeile {} · {e}", i + 1))?;
    }
    Ok(actions)
}
