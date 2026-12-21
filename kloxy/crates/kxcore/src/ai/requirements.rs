//! Freeze independently reviewed clauses on the task, before any generator call.
use crate::workspace::Workspace;
use kxagents::intent::{Clause, Intent, Requirement};
use kxsdk::api::plant::regenerate::fnv_hex;
use std::collections::BTreeSet;

impl Workspace {
    /// Called by the reviewer. The generator has no write access to the baseline.
    pub fn freeze_requirements(&mut self, task: u64, plants: BTreeSet<String>, clauses: Vec<Clause>) -> Result<(), String> {
        if self.proposal_open() {
            return Err("Zuerst den offenen Vorschlag abschliessen.".into());
        }
        let i = self.session_index(task).ok_or("Auftrag fehlt.")?;
        let revision = self.requirement_revision(&clauses)?;
        self.ai.sessions[i].signal_choices.clear();
        self.ai.sessions[i].selected_example = None;
        self.ai.sessions[i].repair_revision = None;
        self.ai.sessions[i].intent = Some(Intent { plants, clauses, revision });
        Ok(())
    }

    pub(crate) fn requirement_revision(&self, clauses: &[Clause]) -> Result<String, String> {
        let project = self.doc.objects_project().ok_or("Projekt fehlt.")?;
        let mut state = vec![fnv_hex(&project.to_text()), self.doc.catalog_revision().to_string(), self.doc.rules_revision().to_string(), self.doc.settings_revision().to_string()];
        let mut pages = clauses
            .iter()
            .filter_map(|clause| match &clause.requirement {
                Requirement::Placement(d) | Requirement::Circuit(d) => Some(d.page),
                Requirement::Medium { page, .. } => Some(*page),
                _ => None,
            })
            .collect::<BTreeSet<_>>();
        // PLC assignment is stored on the schematic and can change without a project-file edit.
        for clause in clauses {
            if let Requirement::Path { pins, .. } = &clause.requirement {
                pages.extend(pins.iter().map(|p| p.page));
            }
            if let Requirement::Binding { point, .. } = &clause.requirement {
                let connections = self
                    .equipment_trace(*point)
                    .map(|trace| trace.facts.into_iter().filter(|f| matches!(f, crate::docs::trace::Evidence::Point { id, .. } if *id == point.code())).collect::<Vec<_>>());
                state.push(serde_json::to_string(&connections).map_err(|e| e.to_string())?);
            }
            if let Requirement::Circuit(d) | Requirement::Placement(d) = &clause.requirement {
                pages.extend(d.links.values().chain(d.forbidden.values()).flatten().map(|e| e.page));
            }
        }
        for page in pages {
            let devices = self.doc.model(page).map(|m| fnv_hex(&format!("{:?}", (&m.devices, &m.locked_devices, &m.nets, &m.wires))));
            state.push(format!("{page}:{devices:?}"));
        }
        Ok(fnv_hex(&state.join("|")))
    }
}
