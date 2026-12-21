//! One revision-bound writer for desktop planning and agent proposals.
use crate::{
    base::users,
    plant::principle::catalog_dir,
    workspace::{Document, Workspace},
};
use kxproject::{
    planning::{Authority, Request},
    ObjectId, Project,
};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    hash::{DefaultHasher, Hash, Hasher},
};

impl Document {
    pub(crate) fn planning_preview(&self, request: &Request, authority: Authority) -> Result<Value, String> {
        let p = self.objects_project().ok_or("Kein Projekt geöffnet.")?;
        let mut next = p.as_ref().clone();
        let schematic = self.project.as_ref().map(|l| l.schematic);
        if !request.actions.is_empty() {
            let cat = kxcatalog::store::company(&catalog_dir());
            next.plan_batch(request, authority, &planner(), schematic, &cat, &self.derive_rules())?;
        }
        let mut preview = p.planning_preview(&next, request.target);
        if request.target >= kxproject::planning::Target::Hardware {
            preview.include_missing(&next, &kxcatalog::store::company(&catalog_dir()));
        }
        let mut sheets = BTreeMap::new();
        let affected = &preview.impact.objects;
        if let Some(k) = &self.kloxy {
            if let Some(g) = k.generated() {
                for page in self.page_nums() {
                    if let Some(sheet) = k.sheet_numbered(page) {
                        let tags: Vec<_> =
                            g.parts.iter().filter(|r| r.sheet == sheet.as_u32() && affected.iter().any(|o| o.code() == r.aggregate || o.code() == r.plant)).map(|r| &r.aggregate).collect();
                        if !tags.is_empty() {
                            sheets.insert(page, tags);
                        }
                    }
                }
            }
        }
        let mut io = BTreeMap::new();
        if !preview.impact.points.is_empty() {
            let bindings = self.point_bindings();
            for (id, d) in next.objects().data_points.iter() {
                if !preview.impact.points.contains_key(&ObjectId::DataPoint(id).code()) {
                    continue;
                }
                let key = d.key(&next.objects().plants.get(d.plant).ok_or("Anlage fehlt.")?.code);
                let channels: Vec<_> = bindings.get(&key).into_iter().flatten().map(|c| format!("{}/{}/{}", c.station, c.slot, c.channel)).collect();
                io.insert(key, channels);
            }
        }
        let mut hash = DefaultHasher::new();
        (request.revision.as_str(), serde_json::to_string(request).map_err(|e| e.to_string())?, &preview.snapshot.revision, self.gen, &sheets, &io).hash(&mut hash);
        Ok(json!({"snapshot":preview.snapshot,"impact":preview.impact,"sheets":sheets,"io":io,"token":format!("{:016x}",hash.finish())}))
    }

    pub(crate) fn planning_commit(&mut self, request: &Request, authority: Authority, token: &str) -> Result<String, String> {
        if !users::may(users::Role::Draw) {
            return Err("Keine Schreibberechtigung.".into());
        }
        if let Some(link) = &self.project {
            if Project::read(&link.file).map_err(|e| e.to_string())? != link.project {
                return Err("Projektdatei geändert. Neu öffnen.".into());
            }
        }
        let checked = self.planning_preview(request, authority)?;
        if checked["token"] != token {
            return Err("Vorschau veraltet. Neu prüfen.".into());
        }
        let cat = kxcatalog::store::company(&catalog_dir());
        let rules = self.derive_rules();
        self.objects_commit(|p, schematic| {
            let delta = p.plan_batch(request, authority, &planner(), schematic, &cat, &rules)?;
            if checked["snapshot"]["revision"] != p.planning_revision() {
                return Err("Ableitung geändert. Neu prüfen.".into());
            }
            if delta.is_empty() {
                return Ok((vec![], "Planung unverändert.".into()));
            }
            Ok((vec![delta], "Anlagenplanung aktualisiert.".into()))
        })
    }
}
fn planner() -> String {
    let author = users::author();
    if author.trim().is_empty() {
        "Lokal".into()
    } else {
        author
    }
}
impl Workspace {
    pub fn planning(&mut self, input: Value, token: Option<String>) -> Result<Value, String> {
        let request: Request = serde_json::from_value(input).map_err(|e| e.to_string())?;
        match token {
            None => self.doc.planning_preview(&request, Authority::Planner),
            Some(token) => {
                let message = self.doc.planning_commit(&request, Authority::Planner, &token)?;
                Ok(json!({"result":self.engineering_answer(Ok(message))}))
            }
        }
    }
}
