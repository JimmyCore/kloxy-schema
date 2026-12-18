//! The pipelines that come with the program. A company or project file names one (`profile`) and builds on its steps.

use kxmodel::norm::Group;
use kxmodel::pipeline::{Pipeline, Step, Target, Trigger};
use serde::Serialize;

/// What a list of profiles shows.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ProfileInfo {
    pub id: String,
    pub label: String,
    /// how many steps it brings
    pub steps: usize,
}

struct Profile {
    id: &'static str,
    label: &'static str,
    build: fn() -> Pipeline,
}

/// The rule groups a schematic of any store is checked by.
fn basic() -> Pipeline {
    let groups = [Group::Connections, Group::Designations, Group::Devices, Group::Forms, Group::Texts, Group::Pipes];
    Pipeline::new("Grundprüfung", groups.into_iter().map(|g| Step::new(Target::Group(g))).collect())
}

fn release() -> Pipeline {
    let mut p = basic();
    p.name = "Freigabeprüfung".into();
    p.triggers.extend([Trigger::Release, Trigger::Pdf, Trigger::Print, Trigger::WriteBack]);
    p.steps.extend([Group::Standard, Group::Attributes].map(|group| Step::new(Target::Group(group))));
    p
}

const PROFILES: &[Profile] = &[
    Profile { id: "release", label: "Freigabeprüfung", build: release },
    Profile { id: "bern", label: "Freigabe · AKS Kanton Bern", build: release },
    Profile { id: "uzh", label: "Freigabe · AKS UZH", build: release },
    Profile { id: "iec-basis", label: "Grundprüfung nach Norm", build: basic },
];

/// Every profile, in the order the lists show them.
pub fn list() -> Vec<ProfileInfo> {
    PROFILES.iter().map(|p| ProfileInfo { id: p.id.to_string(), label: p.label.to_string(), steps: (p.build)().steps.len() }).collect()
}

/// The pipeline of a profile; `None` for an id the program does not know.
pub fn get(id: &str) -> Option<Pipeline> {
    PROFILES.iter().find(|p| p.id == id).map(|p| {
        let mut result = (p.build)();
        result.profile = p.id.into();
        result.name = p.label.into();
        result
    })
}
