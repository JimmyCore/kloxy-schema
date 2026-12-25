//! Desktop-only approval. Tool inputs never write a task's reviewed requirements.
use crate::workspace::Workspace;
use kxagents::intent::{Clause, Intent, Origin, Requirement};
use kxproject::ObjectId;
use kxsdk::api::plant::regenerate::fnv_hex;
use serde_json::json;
use std::collections::BTreeSet;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Brief {
    plants: BTreeSet<String>,
    clauses: Vec<Clause>,
    #[serde(default)]
    binding: Option<PointRequest>,
    #[serde(default)]
    keep: Vec<Keep>,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Keep {
    page: i64,
    tag: String,
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct PointRequest {
    source: String,
    key: String,
    address: String,
    station: Option<u32>,
    slot: Option<u16>,
}

impl Workspace {
    pub fn ai_draft_review(&mut self, session: u64, brief: &str, approval: Option<String>) -> Result<String, String> {
        let i = self.session_index(session).ok_or("Auftrag fehlt.")?;
        if self.owner_of(i) != session || self.proposal_open() || self.ai.sessions[i].status == kxagents::agents::Status::Running {
            return Err("Zuerst den laufenden Auftrag oder Vorschlag abschliessen.".into());
        }
        let Brief { plants, mut clauses, binding, keep } = serde_json::from_str(brief).map_err(|e| format!("Auftrag prüfen · {e}"))?;
        let codes = plants.iter().cloned().collect::<Vec<_>>();
        self.may_call(i, "engineering_generate", &json!({"codes":codes,"preview":true}))?;
        if let Some(input) = binding {
            let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
            let objects = project.objects();
            let mut matches = objects.data_points.iter().filter(|(_, point)| {
                objects.plants.get(point.plant).is_some_and(|p| plants.contains(&p.code) && p.belongs_to(self.doc.project.as_ref().map(|l| l.schematic)) && point.key(&p.code) == input.key)
            });
            let (Some((id, p)), None) = (matches.next(), matches.next()) else { return Err("Datenpunkt fehlt oder ist nicht eindeutig.".into()) };
            if input.address.trim().is_empty() {
                return Err("Kanal oder Busadresse angeben.".into());
            }
            let requirement =
                Requirement::Binding { station: input.station, slot: input.slot, point: ObjectId::from(id), key: input.key, address: input.address, bus: p.device.map(|d| ObjectId::from(d).code()) };
            clauses.push(Clause { reference: input.source, origin: Origin::Request, requirement });
        }
        for Keep { page, tag } in keep {
            self.may_call(i, "engineering_comparable", &json!({"page":page}))?;
            let sheet = self.doc.model(page).ok_or("Blatt für Handschutz fehlt.")?;
            let mut found = sheet.devices.iter().chain(&sheet.locked_devices).filter(|d| d.tag() == tag);
            let (Some(d), None) = (found.next(), found.next()) else { return Err(format!("Blatt {page} · {tag} fehlt oder ist nicht eindeutig.")) };
            let reference = format!("Blatt {page} · {tag} · {}", d.id.as_u32());
            let requirement = Requirement::Placement(kxsdk::api::tools::ExpectedDevice {
                source: reference.clone(),
                page,
                tag,
                symbol: d.symbol_name.clone(),
                article: (!d.article.is_empty()).then(|| d.article.clone()),
                at: Some(d.at),
                label: None,
                links: Default::default(),
                forbidden: Default::default(),
                assignments: Default::default(),
            });
            clauses.push(Clause { origin: Origin::Protected, reference, requirement });
        }
        let revision = self.requirement_revision(&clauses)?;
        let intent = Intent { plants, clauses, revision };
        let mut blockers = Vec::new();
        if let Err(reason) = intent.reconcile(&codes, &intent.revision, &mut Vec::new()) {
            blockers.push(reason);
        }
        let mut references = BTreeSet::new();
        for c in &intent.clauses {
            if !references.insert(c.reference.trim()) {
                blockers.push(format!("Quelle {} mehrmals angegeben.", c.reference));
            }
            if let Requirement::Path { pins, .. } = &c.requirement {
                for p in pins {
                    self.may_call(i, "engineering_comparable", &json!({"page":p.page}))?;
                }
            }
            if let Requirement::Circuit(e) | Requirement::Placement(e) = &c.requirement {
                self.may_call(i, "engineering_comparable", &json!({"page":e.page}))?;
                for target in e.links.values().chain(e.forbidden.values()).flatten() {
                    self.may_call(i, "engineering_comparable", &json!({"page":target.page}))?;
                }
            }
        }
        let rows = self.doc.engineering_plant_states();
        let mut sources = Vec::new();
        for code in &codes {
            let plant = rows.iter().find(|r| &r.code == code).ok_or_else(|| format!("Anlage {code} fehlt."))?.plant;
            let ObjectId::Plant(owner) = plant else { return Err("Anlage fehlt.".into()) };
            let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
            if self.doc.generation_owner(&project, code)? != owner {
                return Err("Anlagenzuordnung unklar.".into());
            }
            if let Some(guard) = self.drawing_guards.get(&session) {
                if let Err(reason) = guard.check_plant(&project, owner, code) {
                    blockers.push(reason);
                }
            }
            let planning = project.planning_context(owner, None);
            if let Some(reason) = planning.as_ref().and_then(|p| p.blocked.clone()) {
                blockers.push(reason);
            }
            sources.push(json!({"code":code,"plant":plant,"planning":planning,"impact":self.doc.generation_review(plant, code, None)}));
        }
        let protected = intent.clauses.iter().filter(|c| c.origin == Origin::Protected).collect::<Vec<_>>();
        let mut result = json!({"session":session,"intent":intent,"sources":sources,"protected":protected,"blockers":blockers});
        let token = fnv_hex(&result.to_string());
        if let Some(previous) = approval {
            if previous != token || !blockers.is_empty() {
                return Err("Vorgaben geändert oder gesperrt. Erneut prüfen.".into());
            }
            self.freeze_requirements(session, intent.plants, intent.clauses)?;
            self.ai.bump();
            result["approved"] = json!(true);
        }
        result["token"] = json!(token);
        Ok(result.to_string())
    }
}
