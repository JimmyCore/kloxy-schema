//! Keep the approved expectations on the host while a proposal changes and reopens.
use super::{Finding, Status};
use crate::Workspace;
use kxagents::intent::Intent;
use serde_json::json;
use std::collections::BTreeSet;

pub struct Suite {
    approved: Intent,
    task: u64,
}

pub struct Assessment {
    pub revision: String,
    pub findings: Vec<Finding>,
}

impl Assessment {
    pub fn passed(&self) -> bool {
        !self.findings.is_empty() && self.findings.iter().all(|f| f.status == Status::Verified && f.reasons.is_empty() && !f.observed.is_null())
    }
}

fn intent(w: &Workspace, task: u64) -> Result<&Intent, String> {
    w.ai.sessions.iter().find(|s| s.id == task).and_then(|s| s.intent.as_ref()).ok_or_else(|| "Freigegebener Auftrag fehlt.".into())
}

impl Suite {
    pub fn freeze(w: &Workspace, task: u64) -> Result<Self, String> {
        let approved = intent(w, task)?.clone();
        let mut refs = BTreeSet::new();
        if approved.revision.trim().is_empty() || approved.clauses.is_empty() || approved.clauses.iter().any(|c| c.reference.trim().is_empty() || !refs.insert(c.reference.trim())) {
            return Err("Prüfauftrag unvollständig oder mehrdeutig.".into());
        }
        Ok(Self { approved, task })
    }

    /// Reopening may assign a new task ID. Compare the reviewed clauses before observing the copy.
    pub fn assess(&self, w: &mut Workspace, task: u64) -> Result<Assessment, String> {
        let current = intent(w, task)?;
        if current.clauses != self.approved.clauses || current.plants != self.approved.plants {
            return Err("Prüfauftrag geändert.".into());
        }
        let findings = w.check_clauses(&self.approved.clauses);
        if findings.len() != self.approved.clauses.len() || findings.iter().zip(&self.approved.clauses).any(|(f, c)| f.reference != c.reference || f.expected != c.requirement) {
            return Err("Prüfergebnisse unvollständig.".into());
        }
        Ok(Assessment { revision: w.repair_revision(task), findings })
    }

    /// Reuse normal tool permissions, proposal ownership and per-reference retry limits.
    pub fn repair(&self, w: &mut Workspace, revision: &str, reference: &str) -> Result<Assessment, String> {
        if intent(w, self.task)? != &self.approved || w.repair_revision(self.task) != revision {
            return Err("Auftrag oder Projekt geändert.".into());
        }
        if !w.reviewed_evidence(self.task).iter().any(|f| f.reference == reference && f.action == "request_repair" && f.status == Status::Failed) {
            return Err("Keine zulässige Korrektur.".into());
        }
        w.ai_tool(self.task, "engineering_repair", &json!({"revision":revision,"reference":reference}))?;
        self.assess(w, self.task)
    }
}
