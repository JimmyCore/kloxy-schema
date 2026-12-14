//! The runs of the check pipeline (`checks.json`). They are a log, not part of the model: no undo step holds them.

use super::Project;
use kxmodel::pipeline::{CheckHistory, Report};

impl Project {
    /// The runs kept with the project, the newest last.
    pub fn checks(&self) -> &CheckHistory {
        &self.folder.data.checks
    }

    /// Adds a run to the history; the oldest ones beyond the limit go.
    pub fn record_check(&mut self, report: Report) {
        self.folder.data.checks.push(report);
    }
}
