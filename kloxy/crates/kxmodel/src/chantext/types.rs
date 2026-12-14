//! Findings and reports of the channel text check.

use crate::connections::Severity;
use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ChanKind {
    /// the text names another device than the one wired to the channel
    WrongDevice,
    /// two channels with the same text (and the same, correct device)
    Duplicate,
    /// a text, but nothing is wired to the channel
    NoDevice,
    /// the data point code does not fit the channel type (MW on a digital output …)
    CodeMismatch,
    /// the wired device has no AKS, the text cannot be checked
    DeviceWithoutAks,
    /// a wired device with AKS, but no text on the channel
    Missing,
}

impl ChanKind {
    /// The rule that finds it.
    pub fn rule(&self) -> crate::norm::RuleId {
        use crate::norm::RuleId;
        match self {
            ChanKind::WrongDevice => RuleId::TextWrongDevice,
            ChanKind::Duplicate => RuleId::TextDuplicate,
            ChanKind::NoDevice => RuleId::TextNoDevice,
            ChanKind::CodeMismatch => RuleId::TextCodeMismatch,
            ChanKind::DeviceWithoutAks => RuleId::TextDeviceWithoutAks,
            ChanKind::Missing => RuleId::TextMissing,
        }
    }
}

/// One text change of a repair.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFix {
    pub page: i64,
    pub obj: crate::ElementId,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChanFinding {
    pub severity: Severity,
    pub kind: ChanKind,
    pub page: i64,
    /// objects to select (the box and its text)
    pub objs: Vec<crate::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    /// label of the repair button and the changes it makes (none: cannot be repaired here)
    pub fix: Option<(String, Vec<TextFix>)>,
    /// the channel (Sym), its data point text and the AKS of the wired device (for [`ChanBaseline`])
    pub sym: crate::PlacementId,
    pub token: Option<String>,
    pub device: Option<String>,
}

impl ChanFinding {
    /// The finding of the catalogue, with the label of its repair.
    pub fn finding(&self) -> crate::norm::Finding {
        let f = crate::norm::Finding::new(self.kind.rule(), self.page, self.objs.clone(), self.at, self.text.clone()).with_severity(self.severity);
        match &self.fix {
            Some((label, _)) => f.with_fix(label.clone()),
            None => f,
        }
    }
}

/// Result of a run: the findings and the data point text of every channel (`None`: no text).
#[derive(Clone, Debug, Default)]
pub struct ChanReport {
    pub findings: Vec<ChanFinding>,
    pub tokens: HashMap<crate::PlacementId, Option<String>>,
    /// AKS of every device that has one (main symbol → `L01.TF21`)
    pub devices: HashMap<crate::PlacementId, String>,
    /// channel → the (first) device wired to it
    pub wired: HashMap<crate::PlacementId, crate::PlacementId>,
}
