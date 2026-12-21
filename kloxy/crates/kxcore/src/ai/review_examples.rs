//! Only the desktop can opt a development task into local point review.
use crate::docs::engineering_typicals::{company_files_dir, typicals_in};
use crate::workspace::Workspace;
use kxagents::corrections::{Correction, Review};
use kxproject::{points::Change, ObjectId};
use kxsdk::api::plant::regenerate::fnv_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub(crate) struct Observation {
    session: u64,
    start: u64,
    wanted: String,
    profile: String,
    proposal: Option<(u64, Change)>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Development { wanted: String },
    Preview,
    Save { token: String },
    List,
    Delete { id: String },
    Match { key: String },
    Cancel,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    profile: String,
    example: kxagents::corrections::Example,
}

impl Workspace {
    pub(super) fn observe_point(&mut self, p: &kxsdk::api::tools::Proposal) {
        let Some(observation) = self.doc.observation.as_ref() else { return };
        if observation.session != p.session_id || p.point_edits.is_empty() {
            return;
        }
        let [change] = p.point_edits.as_slice() else {
            self.doc.observation = None;
            return;
        };
        let revision = self.doc.project_revision();
        if let Some(observation) = self.doc.observation.as_mut() {
            observation.proposal = Some((revision, change.clone()));
        }
    }

    fn review_profile(&self) -> Result<String, String> {
        let cat = kxcatalog::store::company(&crate::plant::principle::catalog_dir());
        let mut all = typicals_in(&cat, &company_files_dir());
        all.sort_by(|a, b| a.0.meta.id.cmp(&b.0.meta.id));
        serde_json::to_string(&(crate::base::settings::company_dir(), all)).map(|s| fnv_hex(&s)).map_err(|e| e.to_string())
    }

    fn example_role(&self, key: &str, profile: &str) -> Result<(ObjectId, String), String> {
        let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
        let objects = project.objects();
        let mut points = objects.data_points.iter().filter_map(|(id, p)| {
            let plant = objects.plants.get(p.plant)?;
            if !plant.belongs_to(self.doc.project.as_ref().map(|l| l.schematic)) || p.key(&plant.code) != key {
                return None;
            }
            let role = serde_json::json!([profile, plant.plant_type, plant.options, p.function, p.io, p.signal, p.device.is_some(), p.aggregate.trim_end_matches(|c: char| c.is_ascii_digit())]);
            Some((ObjectId::from(id), fnv_hex(&role.to_string())))
        });
        match (points.next(), points.next()) {
            (Some(pair), None) => Ok(pair),
            _ => Err("Datenpunkt fehlt oder ist nicht eindeutig.".into()),
        }
    }

    fn reviewed_example(&self, session: u64) -> Result<Saved, String> {
        let o = self.doc.observation.as_ref().filter(|o| o.session == session).ok_or("Zuerst einen Entwicklungsfall markieren.")?;
        let (revision, change) = o.proposal.as_ref().ok_or("Ein einzelner Punktvorschlag fehlt.")?;
        let (Some(start), Some(next)) = (&change.old, &change.next) else { return Err("Nur Änderungen bestehender Punkte sind möglich.".into()) };
        if o.profile != self.review_profile()? {
            return Err("Bausteine haben sich geändert.".into());
        }
        let (id, profile) = self.example_role(&o.wanted, &o.profile)?;
        if change.id != id || next.key == *start || o.wanted == *start {
            return Err("Punkt oder Korrektur stimmt nicht überein.".into());
        }
        let revisions = [o.start, *revision, self.doc.project_revision()];
        let correction = Correction { start, requested: &o.wanted, proposed: &next.key, manual_from: &next.key, manual_to: &o.wanted, saved: &o.wanted, revisions, review: Review::Reviewed };
        let example = correction.reviewed().ok_or("Keine passende Korrektur nach dem Vorschlag.")?;
        Ok(Saved { profile, example })
    }

    pub fn ai_point_examples(&mut self, session: u64, request: &str) -> Result<String, String> {
        let action: Action = serde_json::from_str(request).map_err(|e| e.to_string())?;
        let key = self.doc.task_key().ok_or("Schema zuerst speichern.")?;
        let i = self.session_index(session).ok_or("Auftrag fehlt.")?;
        let s = &self.ai.sessions[i];
        if self.owner_of(i) != session || s.project.as_ref() != Some(&key) || self.proposal_open() || s.status == kxagents::agents::Status::Running {
            return Err("Auftrag oder Vorschlag zuerst abschliessen.".into());
        }
        self.may_call(i, "engineering_cells_set", &serde_json::Value::Null)?;
        let root = self.ai.tasks_dir.as_ref().ok_or("Lokale Ablage fehlt.")?.join(kxagents::tasks::project_folder(Some(&key)));
        let company = fnv_hex(&crate::base::settings::company_dir().to_string_lossy());
        let path = root.join(format!("point-examples-{company}.json"));
        let mut entries: BTreeMap<String, Saved> = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| e.to_string())?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Default::default(),
            Err(e) => return Err(e.to_string()),
        };
        let mut write = false;
        let saving = matches!(action, Action::Save { .. });
        let mut result = serde_json::json!({});
        match action {
            Action::Development { wanted } => {
                if wanted.trim().is_empty() {
                    return Err("Gewünschten Punktschlüssel angeben.".into());
                }
                self.doc.observation = Some(Observation { session, start: self.doc.project_revision(), wanted, profile: self.review_profile()?, proposal: None });
            }
            Action::Preview | Action::Save { .. } => {
                let example = self.reviewed_example(session)?;
                let token = fnv_hex(&serde_json::to_string(&example).map_err(|e| e.to_string())?);
                if let Action::Save { token: expected } = action {
                    if expected != token {
                        return Err("Vorschau veraltet.".into());
                    }
                    entries.insert(token, example);
                    write = true;
                } else {
                    result["preview"] = serde_json::json!({"token":token,"aliases":example.example.aliases()});
                }
            }
            Action::Match { key } => {
                let (_, role) = self.example_role(&key, &self.review_profile()?)?;
                result["matches"] =
                    serde_json::json!(entries.iter().filter_map(|(id, v)| (v.profile == role && v.example.version == 1 && v.example.replay() == (false, true)).then_some(id)).collect::<Vec<_>>());
            }
            Action::Delete { id } => {
                if entries.remove(&id).is_none() {
                    return Err("Beispiel fehlt.".into());
                }
                write = true;
            }
            Action::Cancel => self.doc.observation = None,
            Action::List => {}
        }
        if write {
            std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
            kxmodel::files::write_atomic(&path, &serde_json::to_vec(&entries).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
            if saving {
                self.doc.observation = None;
            }
        }
        result["ids"] = serde_json::json!(entries.keys().collect::<Vec<_>>());
        Ok(result.to_string())
    }
}
