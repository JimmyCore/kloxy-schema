//! Shared comparison for the desktop preview and the generation transaction.
use super::*;
use kxkxp::file::{GeneratedPart, GeneratedRec};
use kxsdk::api::plant::regenerate::fnv_hex;
use serde_json::{json, Value};

type Records = Vec<(Recorded, GeneratedPart)>;

pub(super) fn compare(s: &kxkxp::store::Project, rec: &GeneratedRec, in_plant: &[String], parts: &[&Step]) -> (Records, Vec<Action>) {
    let recorded: Records = rec
        .parts
        .iter()
        .filter(|p| in_plant.contains(&p.aggregate))
        .filter_map(|p| {
            let aggregate = ObjectId::from_code(&p.aggregate)?;
            Some((Recorded { aggregate, typical: p.typical.clone(), part: p.part.clone(), script: p.script.clone(), drawn: p.drawn.clone() }, p.clone()))
        })
        .collect();
    let wanted = parts
        .iter()
        .filter_map(|p| match p {
            Step::Part { origin, .. } => Some(Wanted { aggregate: origin.aggregate, typical: origin.typical.clone(), part: origin.part.clone(), script: p.fingerprint() }),
            _ => None,
        })
        .collect::<Vec<_>>();
    let mut looks = BTreeMap::new();
    for (r, p) in &recorded {
        let elements = p.elements.iter().map(|id| ElementId::from_u32(*id)).collect::<Vec<_>>();
        let now = s.sheet(kxmodel::SheetId::from_u32(p.sheet)).map(|m| look(&m, &elements)).unwrap_or(Now::Gone);
        looks.insert((r.aggregate, r.typical.clone(), r.part.clone()), now);
    }
    let actions = decide(&recorded.iter().map(|(r, _)| r.clone()).collect::<Vec<_>>(), &wanted, &|r| looks.get(&(r.aggregate, r.typical.clone(), r.part.clone())).cloned().unwrap_or(Now::Gone));
    (recorded, actions)
}

impl Workspace {
    pub(super) fn generated_scope(&self, plant: &str) -> Result<(String, Vec<String>), String> {
        let project = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        let id = self.doc.generation_owner(&project, plant)?;
        let owner = ObjectId::Plant(id).code();
        let mut scope: Vec<_> = project.aggregate_ids(id).into_iter().map(|a| a.code()).collect();
        if let Some(rec) = self.doc.kloxy.as_ref().and_then(|k| k.generated()) {
            scope.extend(rec.parts.iter().filter(|p| p.plant == owner && ObjectId::from_code(&p.aggregate).is_some_and(|id| project.get(id).is_none())).map(|p| p.aggregate.clone()));
        }
        Ok((owner, scope))
    }

    pub fn generation_preview(&self, code: Option<&str>) -> Result<Value, String> {
        let k = self.doc.kloxy.as_ref().ok_or("Kein Schema geöffnet.")?;
        let empty = GeneratedRec::default();
        let rec = k.generated().unwrap_or(&empty);
        let mut changes = Vec::new();
        let mut notes = Vec::new();
        let mut inputs = Vec::new();
        let keep = self.generated_numbers();
        let mut found = false;
        for row in self.doc.engineering_plant_states().into_iter().filter(|r| code.is_none_or(|c| c == r.code)) {
            found = true;
            if row.state == crate::insert::PlantState::Released || row.lacking > 0 {
                notes.push(format!("{} · freigegeben oder unvollständig, bleibt unverändert.", row.code));
                continue;
            }
            let Ok(script) = self.doc.engineering_script_with(&row.code, if row.parts > 0 { &keep } else { &[] }) else {
                notes.push(format!("{} · Zeichnungsplan nicht verfügbar.", row.code));
                continue;
            };
            let (_, scope) = self.generated_scope(&row.code)?;
            let parts = script.steps.iter().filter(|step| matches!(step, Step::Part { .. })).collect::<Vec<_>>();
            let (records, actions) = compare(k, rec, &scope, &parts);
            for action in actions.into_iter().filter(|a| a.what != Do::Keep) {
                let before = records
                    .iter()
                    .find(|(r, _)| r.aggregate == action.aggregate && r.typical == action.typical && r.part == action.part)
                    .map(|(_, p)| json!({"version":p.version,"equipment":p.equipment}));
                let after = parts.iter().find_map(|s| match s {
                    Step::Part { origin, equipment, .. } if origin.aggregate == action.aggregate && origin.typical == action.typical && origin.part == action.part => {
                        Some(json!({"version":origin.version,"equipment":equipment}))
                    }
                    _ => None,
                });
                changes.push(json!({"plant":row.code,"action":action,"before":before,"after":after}));
            }
            notes.extend(script.gaps.iter().map(|gap| format!("{} · {} · {}", row.code, gap.part, gap.why)));
            inputs.push((row.code, script));
        }
        if !found {
            return Err("Anlage fehlt.".into());
        }
        let token = fnv_hex(
            &serde_json::to_string(&(code, self.doc.task_key(), self.doc.gen, self.doc.project_revision(), self.doc.settings_revision(), self.doc.catalog_revision(), inputs, &changes, &notes))
                .map_err(|e| e.to_string())?,
        );
        Ok(json!({"token":token,"changes":changes,"notes":notes}))
    }

    pub fn check_generation_preview(&self, code: Option<&str>, token: &str) -> Result<(), String> {
        if self.generation_preview(code)?["token"] != token {
            return Err("Projekt oder Bausteine geändert. Vorschau erneut prüfen.".into());
        }
        Ok(())
    }
}
