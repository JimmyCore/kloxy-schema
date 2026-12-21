//! A correction is always routed through the normal permission and proposal machinery.
use crate::workspace::Workspace;
use kxagents::intent::{Origin, Requirement};
use kxproject::ObjectId;
use serde_json::json;

impl Workspace {
    /// Only a unique failed bus address is safe to correct without rerouting a drawing.
    pub fn repair_binding(&mut self, task: u64, reference: &str, revision: u64) -> Result<Vec<String>, String> {
        self.repair_binding_inner(task, reference, revision, false)
    }

    pub(super) fn repair_binding_inner(&mut self, task: u64, reference: &str, revision: u64, nested: bool) -> Result<Vec<String>, String> {
        let i = self.session_index(task).ok_or("Auftrag fehlt.")?;
        let intent = self.ai.sessions[i].intent.clone().ok_or("Anforderungen fehlen.")?;
        if self.doc.project_revision() != revision || self.doc.proposal.current.as_ref().is_some_and(|p| p.session_id != task) {
            return Err("Vorschlag oder Projekt geändert.".into());
        }
        let mut clauses = intent.clauses.iter().filter(|c| c.reference == reference);
        let (Some(clause), None) = (clauses.next(), clauses.next()) else { return Err("Quelle nicht eindeutig.".into()) };
        let Requirement::Binding { point: ObjectId::DataPoint(pid), key, bus: Some(bus), address, station: None, slot: None } = &clause.requirement else {
            return Err("Zuordnung manuell prüfen.".into());
        };
        let point = ObjectId::from(*pid);
        if self.verify_requirements(std::slice::from_ref(clause)).is_empty() {
            return Ok(vec![]);
        }
        let approved = self.ai.sessions[i].repair_revision.as_ref().unwrap_or(&intent.revision);
        if self.requirement_revision(&intent.clauses)? != *approved {
            return Err("Quellen geändert. Auftrag erneut prüfen.".into());
        }
        if clause.origin == Origin::Protected
            || address.trim().is_empty()
            || intent.clauses.iter().any(|other| matches!(&other.requirement,Requirement::Binding{point:p,..} if *p==point && other!=clause))
        {
            return Err("Geschützte oder widersprüchliche Vorgabe.".into());
        }
        let old = {
            let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
            let objects = project.objects();
            let p = objects.data_points.get(*pid).ok_or("Datenpunkt fehlt.")?;
            let plant = objects.plants.get(p.plant).ok_or("Anlage fehlt.")?;
            if !intent.plants.contains(&plant.code)
                || !plant.belongs_to(self.doc.project.as_ref().map(|l| l.schematic))
                || p.key(&plant.code) != *key
                || p.device.map(|d| ObjectId::from(d).code()).as_ref() != Some(bus)
                || p.address == *address
                || objects.data_points.iter().any(|(id, other)| id != *pid && other.device == p.device && other.address == *address)
            {
                return Err("Quelle, Gerät oder Nachbarzuordnung prüfen.".into());
            }
            p.address.clone()
        };
        let input = json!({"base":revision,"cells":[{"object":point.code(),"key":"address","was":old,"text":address}]});
        self.may_call(i, "engineering_cells_set", &input)?;
        let attempts = &mut self.ai.sessions[i].repair_attempts;
        if attempts.len() >= 3 || !attempts.insert(reference.to_owned()) {
            return Err("Wiederholte Korrektur oder Aufgabenlimit erreicht.".into());
        }
        let before = self.check_clauses(&intent.clauses);
        let fresh = !self.proposal_open();
        let mark = self.doc.tool_mark().ok_or("Schema fehlt.")?;
        if nested {
            self.run_tool(i, "engineering_cells_set", &input)?;
        } else {
            self.ai_tool(task, "engineering_cells_set", &input)?;
        }
        let after = self.check_clauses(&intent.clauses);
        let valid = before.iter().zip(&after).all(
            |(old, row)| {
                if row.reference == reference {
                    row.status == super::evidence::Status::Verified
                } else {
                    old.status == row.status && old.observed == row.observed
                }
            },
        );
        if !valid {
            self.doc.tool_rollback(mark);
            if fresh {
                self.doc.proposal.current = None;
            }
            return Err("Zuordnung oder Nachbarprüfung nicht bestätigt.".into());
        }
        self.ai.sessions[i].repair_revision = self.requirement_revision(&intent.clauses).ok();
        self.ai.sessions[i].draft.repair();
        Ok(self.verify_requirements(&intent.clauses))
    }
}
