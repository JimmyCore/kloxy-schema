//! Resolve examples against the active schematic and a reviewed target, never a supplied candidate list.
use crate::docs::engineering_typicals::TypicalSource;
use crate::workspace::Workspace;
use kxagents::intent::{Origin, Requirement};
use kxproject::ObjectId;
use kxsdk::api::plant::regenerate::fnv_hex;
use serde_json::{json, Value};

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct Selection {
    pub reference: String,
    pub source: String,
    #[serde(default)]
    pub token: Option<String>,
}

impl Workspace {
    pub(crate) fn point_examples(&self, si: usize, reference: &str) -> Result<Vec<Value>, String> {
        let session = &self.ai.sessions[si];
        let intent = session.intent.as_ref().ok_or("Geprüfter Auftrag fehlt.")?;
        let mut matching = intent.clauses.iter().filter(|c| c.reference == reference);
        let (Some(clause), None) = (matching.next(), matching.next()) else { return Err("Quelle nicht eindeutig.".into()) };
        let Requirement::Binding { point: ObjectId::DataPoint(id), key, bus, address, station, slot } = &clause.requirement else {
            return Err("Geprüfte Punktzuordnung wählen.".into());
        };
        let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
        let objects = project.objects();
        let target = objects.data_points.get(*id).ok_or("Datenpunkt fehlt.")?;
        let plant = objects.plants.get(target.plant).ok_or("Anlage fehlt.")?;
        let scope = self.doc.project.as_ref().map(|l| l.schematic);
        if !plant.belongs_to(scope) || !intent.plants.contains(&plant.code) || target.key(&plant.code) != *key {
            return Err("Punkt ausserhalb des Auftrags.".into());
        }
        let trace = self.equipment_trace(ObjectId::from(*id))?;
        for page in &trace.pages {
            self.may_call(si, "engineering_comparable", &json!({"page":page}))?;
        }
        let impact = json!({"point":ObjectId::from(*id).code(),"key":key,"address":address,"station":station,"slot":slot,"bus":bus,"pages":trace.pages,
            "actual":trace.facts,"manual":self.doc.generation_review(ObjectId::Plant(target.plant), &plant.code, None)});
        let mut examples = Vec::new();
        for (pid, p) in objects.data_points.iter() {
            let Some(owner) = objects.plants.get(p.plant) else { continue };
            if pid == *id || !owner.belongs_to(scope) || p.function != target.function || p.io != target.io || p.signal != target.signal {
                continue;
            }
            let mut blocked = Vec::new();
            if clause.origin == Origin::Protected {
                blocked.push("Geschützte Zuordnung.");
            }
            if p.device.is_some() != bus.is_some() || target.device.map(|d| ObjectId::from(d).code()).as_ref() != bus.as_ref() {
                blocked.push("Anbindungsart im Anlagenmodell zuerst ändern.");
            }
            if address.trim().is_empty() || trace.candidates.len() != 1 {
                blocked.push("Ziel oder Kanal unklar.");
            }
            let revision = fnv_hex(&format!("{owner:?}/{p:?}"));
            let source = format!("project:{}:{}:{revision}", ObjectId::Plant(p.plant).code(), ObjectId::from(pid).code());
            examples.push(json!({"source":source,"revision":revision,"key":p.key(&owner.code),"signal":p.signal,"io":p.io.code(),
                "transport":if p.device.is_some() {"bus"} else {"wired"},"blocked":blocked,"impact":impact}));
        }
        self.may_call(si, "list_typicals", &json!({}))?;
        if let Some(coverage) = self.doc.engineering_typical_coverage()?.into_iter().find(|c| c.tag == format!("{}.{}", plant.code, target.aggregate)) {
            for t in self.doc.engineering_typicals().into_iter().filter(|t| t.source != TypicalSource::Builtin && t.aggregate_types.contains(&coverage.aggregate_type)) {
                let mut blocked = Vec::new();
                if coverage.typical.as_ref() != Some(&t.id) {
                    blocked.push("Vorlage für diese Anbindung nicht im Anlagenmodell gewählt.");
                }
                if clause.origin == Origin::Protected || trace.candidates.len() != 1 || address.trim().is_empty() {
                    blocked.push("Ziel unklar oder geschützt.");
                }
                let filled = self.doc.engineering_typical_fill(coverage.aggregate, &t.id, &Default::default());
                let interface = match filled {
                    Ok(f) => {
                        let mut ports = f.parts.iter().filter(|p| p.channel.is_some_and(|ch| ch.code() == target.io.code()) && p.signal == target.signal);
                        if !f.unfilled.is_empty() || ports.next().is_none() || ports.next().is_some() || bus.is_some() {
                            blocked.push("Punktfunktion und Anschluss nicht eindeutig belegt.");
                        }
                        json!(f)
                    }
                    Err(_) => {
                        blocked.push("Vorlage lässt sich nicht auflösen.");
                        Value::Null
                    }
                };
                let revision = fnv_hex(&json!([t, interface]).to_string());
                examples.push(json!({"source":format!("company:{}:{revision}",t.id),"revision":revision,"interface":interface,
                    "transport":coverage.connection,"blocked":blocked,"impact":impact}));
            }
        }
        examples.sort_by_key(|row| (row["blocked"].as_array().map(Vec::len), row["source"].as_str().unwrap_or_default().to_owned()));
        Ok(examples)
    }

    pub(crate) fn generation_example(&self, si: usize, selected: &Selection, preview: bool) -> Result<Value, String> {
        let mut row = self.point_examples(si, &selected.reference)?.into_iter().find(|r| r["source"] == selected.source).ok_or("Vorlage geändert oder nicht verfügbar.")?;
        if !row["blocked"].as_array().is_some_and(Vec::is_empty) {
            return Err(format!("Variante gesperrt · {}", row["blocked"]));
        }
        let s = &self.ai.sessions[si];
        let token = fnv_hex(&json!([s.id, s.intent, selected.reference, row]).to_string());
        if !preview && selected.token.as_ref() != Some(&token) {
            return Err("Variante erneut prüfen.".into());
        }
        row["token"] = json!(token);
        Ok(row)
    }
}
