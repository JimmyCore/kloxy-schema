//! One revision-bound writer for desktop planning and agent proposals.
use crate::{base::users, plant::principle::catalog_dir, workspace::Workspace};
use kxproject::{
    planning::{Authority, Request},
    ObjectId, Project,
};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
};

impl Workspace {
    pub(crate) fn planning_preview(&self, request: &Request, authority: Authority) -> Result<Value, String> {
        self.planning_draft(request, authority).map(|(view, _)| view)
    }

    pub(crate) fn planning_draft(&self, request: &Request, authority: Authority) -> Result<(Value, Project), String> {
        let p = self.doc.objects_project().ok_or("Kein Projekt geöffnet.")?;
        let mut next = p.as_ref().clone();
        let schematic = self.doc.project.as_ref().map(|l| l.schematic);
        if !request.actions.is_empty() {
            let cat = kxcatalog::store::company(&catalog_dir());
            next.plan_batch(request, authority, &planner(), schematic, &cat, &self.doc.derive_rules())?;
        }
        let mut preview = p.planning_preview(&next, request.target);
        if request.target >= kxproject::planning::Target::Hardware {
            preview.include_missing(&next, &kxcatalog::store::company(&catalog_dir()));
        }
        let mut sheets = BTreeMap::<i64, BTreeSet<String>>::new();
        let affected = &preview.impact.objects;
        if let Some((k, g)) = self.doc.kloxy.as_ref().and_then(|k| k.generated().map(|g| (k, g))).filter(|_| !affected.is_empty()) {
            let codes = affected.iter().map(|o| o.code()).collect::<BTreeSet<_>>();
            let pages = self.doc.page_nums().into_iter().filter_map(|page| Some((k.sheet_numbered(page)?.as_u32(), page))).collect::<BTreeMap<_, _>>();
            for part in &g.parts {
                if codes.contains(&part.aggregate) || codes.contains(&part.plant) {
                    if let Some(&page) = pages.get(&part.sheet) {
                        sheets.entry(page).or_default().insert(part.aggregate.clone());
                    }
                }
            }
        }
        let mut io = BTreeMap::new();
        let mut traces = BTreeMap::new();
        let mut inputs = super::trace::TraceInputs::default();
        for &object in affected {
            let ObjectId::Aggregate(_) = object else { continue };
            let trace = self.trace_in(&next, object, &mut inputs)?;
            for &page in &trace.pages {
                sheets.entry(page).or_default().insert(object.code());
            }
            for fact in &trace.facts {
                if let super::trace::Evidence::Point { id, key, channels, bus, address, .. } = fact {
                    let paths: Vec<_> = channels.iter().map(|c| format!("{}/{}/{}", c.station, c.slot, c.channel)).collect();
                    io.insert(id.clone(), json!({"key":key,"channels":paths,"bus":bus,"address":address}));
                }
            }
            traces.insert(object.code(), json!({"plant":trace.plant,"tag":trace.tag,"pages":trace.pages,"gaps":trace.gaps,"candidates":trace.candidates}));
        }
        for id in preview.impact.points.keys() {
            io.entry(id.clone()).or_insert_with(|| json!({"key":null,"channels":[],"gap":"aggregate"}));
        }
        let mut lists = vec![];
        if !affected.is_empty() {
            lists.push("Geräte");
        }
        if !preview.impact.points.is_empty() {
            lists.extend(["Datenpunkte", "I/O"]);
        }
        if !preview.impact.affected.is_empty() {
            lists.push("Mengen");
        }
        let mut view = json!({"functions":next.functional_evidence(),"snapshot":preview.snapshot,"impact":preview.impact,"sheets":sheets,"io":io,"traces":traces,"lists":lists});
        let mut hash = DefaultHasher::new();
        serde_json::to_vec(&(request, &view, self.doc.gen, self.doc.settings_revision(), self.doc.catalog_revision(), self.doc.rules_revision())).map_err(|e| e.to_string())?.hash(&mut hash);
        view["token"] = json!(format!("{:016x}", hash.finish()));
        Ok((view, next))
    }

    pub(crate) fn planning_commit(&mut self, request: &Request, authority: Authority, token: &str) -> Result<String, String> {
        self.planning_commit_guarded(request, authority, token, || true)
    }
    pub(crate) fn planning_commit_guarded(&mut self, request: &Request, authority: Authority, token: &str, allowed: impl Fn() -> bool) -> Result<String, String> {
        if !users::may(users::Role::Draw) {
            return Err("Keine Schreibberechtigung.".into());
        }
        if let Some(link) = &self.doc.project {
            if Project::read(&link.file).map_err(|e| e.to_string())? != link.project {
                return Err("Projektdatei geändert. Neu öffnen.".into());
            }
        }
        let checked = self.planning_preview(request, authority)?;
        if checked["token"] != token {
            return Err("Vorschau veraltet. Neu prüfen.".into());
        }
        let cat = kxcatalog::store::company(&catalog_dir());
        let rules = self.doc.derive_rules();
        self.doc.objects_commit(|p, schematic| {
            let delta = p.plan_batch(request, authority, &planner(), schematic, &cat, &rules)?;
            if checked["snapshot"]["revision"] != p.planning_revision() {
                return Err("Ableitung geändert. Neu prüfen.".into());
            }
            if !allowed() || !users::may(users::Role::Draw) {
                return Err("Auftrag abgebrochen.".into());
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
    pub(crate) fn study(&mut self, input: Value, task: Option<u64>) -> Result<Value, String> {
        use crate::plant::plc;
        #[derive(serde::Deserialize)]
        #[serde(tag = "kind", content = "data", rename_all = "snake_case", deny_unknown_fields)]
        enum Study {
            Advice { revision: String, request: Box<crate::jobs::advice::Request> },
            Context { revision: String, query: kxsdk::api::tools::context::Query },
            Rooms(Box<kxproject::planning::rooms::Comparison>),
            Selection(kxproject::planning::selection::Lookup),
            PumpCandidates(Box<kxproject::planning::selection::PumpSearch>),
            Capacity(Box<kxplc::capacity::Profile>),
        }
        let p = self.doc.objects_project().ok_or("Projekt fehlt")?;
        match serde_json::from_value(input).map_err(|e| e.to_string())? {
            Study::Advice { revision, request } => {
                if p.planning_revision() != revision {
                    return Err("Planung geändert. Übersicht erneut laden.".into());
                }
                if let Some(id) = task {
                    self.drawing_guards.entry(id).or_default().study(&p, *request)
                } else {
                    crate::jobs::advice::advise(&p, *request)
                }
            }
            Study::Context { revision, query } => {
                if p.planning_revision() != revision {
                    return Err("Planung geändert. Übersicht erneut laden.".into());
                }
                let trace = matches!(query, kxsdk::api::tools::context::Query::Trace { .. });
                let mut view = kxsdk::api::tools::context::query(&p, &revision, query, |_| true, None).map_err(|_| "Kontext fehlt oder ist nicht eindeutig.")?;
                if trace {
                    for item in &mut view.items {
                        self.engineering_trace(&p, item)?;
                    }
                }
                serde_json::to_value(view).map_err(|e| e.to_string())
            }
            Study::Rooms(c) => p.planning().compare_rooms(&c),
            Study::PumpCandidates(q) => p.planning().pump_candidates(&q),
            Study::Selection(q) => {
                let mut report = p.planning().lookup_equipment(&q)?;
                if let Some(id @ ObjectId::Aggregate(_)) = p.planning().items()[&q.item].binding {
                    let cat = kxcatalog::store::company(&catalog_dir());
                    match p.equipment(&cat, id) {
                        Ok(Some(e)) => {
                            use kxproject::planning::selection::Purpose;
                            let existing = match q.purpose {
                                Purpose::Protection => Some(&e.protection),
                                Purpose::Switching => Some(&e.switching),
                                Purpose::Cable => Some(&e.cable),
                                _ => None,
                            };
                            if let Some(article) = existing.filter(|s| !s.trim().is_empty()) {
                                report["generated_article"] = json!(article);
                                if report["issue"].is_null() && report["matches"][0]["article"] != article.as_str() {
                                    report["issue"] = json!("Abweichung zur generierten Auswahl")
                                }
                            }
                            report["generated_kw"] = json!(e.power_kw);
                        }
                        Ok(None) => report["generation_gap"] = json!("Keine Verbraucherwerte"),
                        Err(e) => report["generation_gap"] = json!(e),
                    }
                }
                Ok(report)
            }
            Study::Capacity(c) => {
                let cat = plc::plc_catalog();
                let d = plc::derived(self, &cat).ok_or("Stationsmodell fehlt")?;
                c.compare(&cat, &d.proj, &plc::demands(self))
            }
        }
    }
    pub fn planning(&mut self, input: Value, token: Option<String>) -> Result<Value, String> {
        if token.is_none() && input.get("study").is_some() {
            return Ok(json!({"study":self.study(input["study"].clone(),None)?}));
        }
        let request: Request = serde_json::from_value(input).map_err(|e| e.to_string())?;
        match token {
            None => self.planning_preview(&request, Authority::Planner),
            Some(token) => {
                let message = self.planning_commit(&request, Authority::Planner, &token)?;
                Ok(json!({"result":self.engineering_answer(Ok(message))}))
            }
        }
    }
}
