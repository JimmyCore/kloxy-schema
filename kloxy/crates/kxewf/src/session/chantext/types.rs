//! Findings and reports of the channel text check.

use crate::session::nets::Severity;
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

/// One text change of a repair.
#[derive(Clone, Debug, PartialEq)]
pub struct TextFix {
    pub page: i64,
    pub obj: kxmodel::ElementId,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChanFinding {
    pub severity: Severity,
    pub kind: ChanKind,
    pub page: i64,
    /// objects to select (the box and its text)
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    /// label of the repair button and the changes it makes (none: cannot be repaired here)
    pub fix: Option<(String, Vec<TextFix>)>,
    /// the channel (Sym), its data point text and the AKS of the wired device (for [`ChanBaseline`])
    pub sym: kxmodel::PlacementId,
    pub token: Option<String>,
    pub device: Option<String>,
}

/// Result of a run: the findings and the data point text of every channel (`None`: no text).
#[derive(Clone, Debug, Default)]
pub struct ChanReport {
    pub findings: Vec<ChanFinding>,
    pub tokens: HashMap<kxmodel::PlacementId, Option<String>>,
    /// AKS of every device that has one (main symbol → `L01.TF21`)
    pub devices: HashMap<kxmodel::PlacementId, String>,
    /// channel → the (first) device wired to it
    pub wired: HashMap<kxmodel::PlacementId, kxmodel::PlacementId>,
}
