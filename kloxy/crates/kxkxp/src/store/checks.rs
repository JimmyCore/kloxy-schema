//! The runs of the check pipeline (`checks.json`). They are a log, not part of the model: no undo step holds them.

use super::Project;
use kxmodel::pipeline::{CheckHistory, Report};

impl Project {
    /// The runs kept with the project, the newest last.
    pub fn checks(&self) -> &CheckHistory {
        &self.folder.data.checks
    }

    /// Replaces the history (what an EWF project kept beside it comes over); returns whether that changed anything.
    pub fn set_checks(&mut self, checks: CheckHistory) -> bool {
        std::mem::replace(&mut self.folder.data.checks, checks.clone()) != checks
    }

    /// Adds a run to the history; the oldest ones beyond the limit go.
    pub fn record_check(&mut self, report: Report) {
        self.folder.data.checks.push(report);
    }
}
