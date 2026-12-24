//! Public synthetic expectations. Blind inputs are never loaded into the development suite.
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const FAMILIES: [&str; 5] = ["heating", "ventilation", "cooling", "rooms", "combined"];
const VARIANTS: [&str; 4] = ["normal", "partial", "conflict", "unseen"];
const FORMATS: [&str; 3] = ["native", "standalone", "linked"];
const CLIENTS: [&str; 2] = ["desktop", "agent"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(deny_unknown_fields)]
struct Job {
    roles: Vec<String>,
    required: Vec<[String; 2]>,
    forbidden: Vec<[String; 2]>,
    open: Vec<String>,
    protected: Vec<String>,
    outputs: Vec<String>,
    cases: BTreeMap<String, String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Matrix {
    version: u32,
    partition: String,
    jobs: Vec<(String, Job)>,
}

fn load() -> Matrix {
    serde_json::from_str(include_str!("reference_jobs.json")).unwrap()
}

fn coverage(m: &Matrix) -> Result<BTreeSet<String>, String> {
    if m.version != 1 || m.partition != "development" || m.jobs.len() != FAMILIES.len() {
        return Err("matrix".into());
    }
    let mut ids = BTreeSet::new();
    for (family, j) in &m.jobs {
        if !FAMILIES.contains(&family.as_str()) || j.cases.len() != VARIANTS.len() {
            return Err(family.clone());
        }
        for fields in [&j.roles, &j.open, &j.protected, &j.outputs] {
            if fields.is_empty() || fields.iter().any(|v| v.trim().is_empty()) || fields.iter().collect::<BTreeSet<_>>().len() != fields.len() {
                return Err(family.clone());
            }
        }
        let mut pairs = BTreeSet::new();
        if j.required.is_empty() || j.forbidden.is_empty() {
            return Err(family.clone());
        }
        for [a, b] in j.required.iter().chain(&j.forbidden) {
            if a == b || !pairs.insert((a.min(b), a.max(b))) {
                return Err(family.clone());
            }
            for pin in [a, b] {
                let (owner, port) = pin.rsplit_once('.').ok_or_else(|| pin.clone())?;
                if !j.roles.iter().any(|r| r == owner) || port.is_empty() || j.open.contains(pin) {
                    return Err(pin.clone());
                }
            }
        }
        for variant in VARIANTS {
            if j.cases.get(variant).is_none_or(|v| v.trim().is_empty() || v.to_ascii_lowercase().contains("skip")) {
                return Err(variant.into());
            }
            for format in FORMATS {
                for client in CLIENTS {
                    let id = format!("{family}/{variant}/{format}/{client}");
                    if !ids.insert(id.clone()) {
                        return Err(id);
                    }
                }
            }
        }
    }
    Ok(ids)
}

pub(super) fn expectations() -> BTreeMap<String, serde_json::Value> {
    let mut expected = BTreeMap::new();
    for (family, job) in load().jobs {
        for (variant, goal) in &job.cases {
            expected.insert(
                format!("{family}/{variant}"),
                serde_json::json!({"goal":goal,"roles":job.roles,"required":job.required,"forbidden":job.forbidden,"open":job.open,"protected":job.protected,"outputs":job.outputs}),
            );
        }
    }
    expected
}

pub(super) fn required_cases() -> BTreeSet<String> {
    coverage(&load()).expect("valid development matrix")
}

#[test]
fn coverage_is_pinned_before_replay() {
    let m = load();
    let expected = coverage(&m).unwrap();
    assert_eq!(expected.len(), 120);
    assert!(expected.contains("heating/normal/linked/agent"));
    for change in 0..6 {
        let mut bad = load();
        match change {
            0 => {
                bad.jobs.pop();
            }
            1 => bad.jobs[2] = bad.jobs[1].clone(),
            2 => {
                bad.jobs[0].1.cases.insert("partial".into(), "skip".into());
            }
            3 => bad.partition = "blind".into(),
            4 => bad.jobs[0].1.required.clear(),
            _ => bad.jobs[1].1.roles.push("L30.fan".into()),
        }
        assert!(coverage(&bad).is_err());
    }
}
