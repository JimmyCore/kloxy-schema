//! Rank authorised, reviewed assemblies before allowing a change.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Transport {
    Wired,
    Bus,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Interface {
    pub roles: BTreeSet<String>,
    pub ports: BTreeSet<String>,
    pub signal: String,
    pub transport: Option<Transport>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Assembly {
    pub source: String,
    pub interface: Interface,
    pub affected: BTreeSet<String>,
    pub unresolved: BTreeSet<String>,
}

#[derive(Debug, Serialize)]
pub struct Choice {
    pub assembly: Assembly,
    pub blocked: Vec<String>,
    pub manual: usize,
}

pub fn preview(required: &Interface, authorized: &BTreeSet<String>, protected: &BTreeSet<String>, manual: &BTreeSet<String>, candidates: Vec<Assembly>) -> Vec<Choice> {
    let mut choices = Vec::new();
    for mut a in candidates.into_iter().filter(|a| !a.source.trim().is_empty() && authorized.contains(&a.source)) {
        let mut blocked = Vec::new();
        let spec = &a.interface;
        for role in required.roles.difference(&spec.roles) {
            blocked.push(format!("Rolle {role} fehlt."));
        }
        for port in required.ports.difference(&spec.ports) {
            blocked.push(format!("Anschluss {port} fehlt."));
        }
        if required.roles.is_empty() || required.ports.is_empty() {
            a.unresolved.insert("Rollen und Anschlüsse festlegen.".into());
        }
        if required.signal.trim().is_empty() {
            a.unresolved.insert("Signal festlegen.".into());
        } else if !spec.signal.trim().eq_ignore_ascii_case(required.signal.trim()) {
            blocked.push(format!("Signal {} statt {}.", spec.signal, required.signal));
        }
        if spec.transport.is_none() || required.transport.is_some() && spec.transport != required.transport {
            blocked.push("Anbindungsart nicht bestätigt.".into());
        }
        if required.transport.is_none() {
            a.unresolved.insert("Bus oder Verdrahtung wählen.".into());
        }
        for object in a.affected.intersection(protected) {
            blocked.push(format!("{object} ist geschützt."));
        }
        let manual = a.affected.intersection(manual).count();
        choices.push(Choice { assembly: a, blocked, manual });
    }
    choices.sort_by(|a, b| {
        (a.blocked.len(), a.assembly.unresolved.len(), a.manual, a.assembly.affected.len(), &a.assembly.source).cmp(&(
            b.blocked.len(),
            b.assembly.unresolved.len(),
            b.manual,
            b.assembly.affected.len(),
            &b.assembly.source,
        ))
    });
    choices
}

#[test]
fn shape_cannot_compensate_for_the_wrong_feedback() {
    let required = Interface { roles: ["feedback".into()].into(), ports: ["return".into()].into(), signal: "DI".into(), transport: None };
    let candidate =
        |name: &str, transport| Assembly { source: name.into(), interface: Interface { transport: Some(transport), ..required.clone() }, affected: [name.into()].into(), unresolved: BTreeSet::new() };
    let mut wrong = candidate("a", Transport::Wired);
    wrong.interface.signal = "DO".into();
    let choices = preview(
        &required,
        &["a".into(), "project".into(), "company".into()].into(),
        &BTreeSet::new(),
        &["project".into()].into(),
        vec![wrong, candidate("project", Transport::Wired), candidate("company", Transport::Bus), candidate("hidden", Transport::Bus)],
    );
    assert_eq!(choices.len(), 3);
    assert_eq!(choices[0].assembly.source, "company");
    assert_eq!(choices[1].manual, 1);
    assert!(!choices[2].blocked.is_empty());
}
