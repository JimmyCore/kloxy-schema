//! Running the rules of the catalogue. A check command runs the rules of its group and lists the findings of
//! `kxmodel::norm`; the lists the UI shows are made from them. Findings come in the order the rules find them, which is
//! the same on every run and on either store.

use crate::check::checks::{Finding as Listed, Findings};
use crate::workspace::Document;
use kxmodel::norm::{Finding, Group, RuleId, Severity};
use kxsdk::api::checks::attributes::ObjRef;

/// What a group of rules found.
#[derive(Clone, Debug, Default)]
pub struct Run {
    /// state of the schema at the check
    pub gen: u64,
    pub findings: Vec<Finding>,
    /// note when there was nothing to check (no principle sheet, no project …)
    pub note: String,
}

impl Run {
    /// The lists the UI shows: the findings numbered in their order, named by their rule.
    pub fn listed(self) -> Findings {
        let items = self
            .findings
            .into_iter()
            .enumerate()
            .map(|(idx, f)| Listed { idx, rule: f.rule.label().to_string(), severity: f.severity.word(), page: f.page, objs: f.objs, at: f.at, text: f.text, fix: f.fix })
            .collect();
        Findings { gen: self.gen, items, note: self.note }
    }
}

impl Document {
    /// Runs the rules of a group over the open project, on either store.
    pub fn run_group(&mut self, group: Group) -> Result<Run, String> {
        match group {
            Group::Connections => {
                let findings = self.connection_findings()?;
                Ok(Run { gen: self.gen, findings, note: String::new() })
            }
            Group::Designations => self.designations_run(),
            Group::Standard => self.standard_run(),
            Group::Texts => self.texts_run(""),
            Group::Pipes => self.pipes_run(),
            Group::Attributes => self.attributes_run(),
            Group::Devices => self.devices_run(),
            Group::Forms => Ok(Run { gen: self.gen, findings: self.form_findings(), note: String::new() }),
        }
    }
}

/// A finding of a rule that names its elements with their sheets: it shows on the sheet of the first element, with the
/// elements of that sheet.
pub(crate) fn finding_on_first_sheet(rule: RuleId, severity: Severity, objs: &[ObjRef], text: String) -> Finding {
    let page = objs.first().map(|o| o.page).unwrap_or(0);
    let on_page = objs.iter().filter(|o| o.page == page).map(|o| o.id).collect();
    Finding::new(rule, page, on_page, None, text).with_severity(severity)
}
