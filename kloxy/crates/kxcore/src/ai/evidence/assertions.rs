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

#[derive(Debug, PartialEq, Eq)]
pub enum Stop {
    Verified,
    Cancelled,
    Budget,
    NeedsReview,
    RepeatedFault,
    Regression,
}

pub struct RepairReport {
    pub initial: Assessment,
    pub stop: Stop,
    pub attempted: Vec<String>,
    pub assessment: Assessment,
}

#[derive(Clone, serde::Serialize)]
pub struct Assessment {
    pub source_revision: String,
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
        Ok(Assessment { source_revision: self.approved.revision.clone(), revision: w.repair_revision(task), findings })
    }

    /// Work only on the owned proposal. Approval and publication remain separate.
    pub fn repair_until_checked(&self, w: &mut Workspace, base: &str, budget: usize) -> Result<RepairReport, String> {
        self.repair_guarded(w, base, budget, || true)
    }

    /// Cancellation keeps the first comparison and all completed attempts available for review.
    pub fn repair_guarded(&self, w: &mut Workspace, base: &str, budget: usize, mut allowed: impl FnMut() -> bool) -> Result<RepairReport, String> {
        let mut assessment = self.assess(w, self.task)?;
        if assessment.revision != base || intent(w, self.task)? != &self.approved {
            return Err("Auftrag oder Projekt geändert.".into());
        }
        let initial = assessment.clone();
        let mut attempted = Vec::new();
        let stop = loop {
            if !allowed() {
                break Stop::Cancelled;
            }
            if assessment.passed() {
                break Stop::Verified;
            }
            if attempted.len() >= budget.min(3) {
                break Stop::Budget;
            }
            let actionable = w.reviewed_evidence(self.task);
            let mut candidates = actionable.iter().filter(|f| f.status == Status::Failed && f.action == "request_repair");
            let Some(row) = candidates.next() else { break Stop::NeedsReview };
            if candidates.next().is_some() {
                break Stop::NeedsReview;
            }
            if attempted.contains(&row.reference) {
                break Stop::RepeatedFault;
            }
            if !allowed() {
                break Stop::Cancelled;
            }
            let next = self.repair(w, &assessment.revision, &row.reference)?;
            attempted.push(row.reference.clone());
            let regression = assessment.findings.iter().zip(&next.findings).any(|(a, b)| a.status == Status::Verified && b.status != Status::Verified);
            let repeated = next.revision == assessment.revision || !next.findings.iter().any(|f| f.reference == row.reference && f.status == Status::Verified);
            assessment = next;
            if regression {
                break Stop::Regression;
            }
            if repeated {
                break Stop::RepeatedFault;
            }
        };
        Ok(RepairReport { initial, stop, attempted, assessment })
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
