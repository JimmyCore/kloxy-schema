//! Paired live results. A missing run, family or fixture never silently drops out.
use crate::eval::{Comparison, Outcome, Summary};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone)]
pub struct Trial {
    pub outcome: Outcome,
    pub edits_after_review: usize,
    pub reviewed: bool,
}

#[derive(serde::Serialize)]
pub struct Score {
    pub effort: crate::effort::Results,
    pub totals: Summary,
    pub cost_per_verified: Option<f64>,
    pub edits_after_review: usize,
    pub feasible: usize,
}
#[derive(serde::Serialize)]
pub struct Family {
    pub before: Score,
    pub now: Score,
    pub regression: bool,
}

#[derive(serde::Serialize)]
pub struct Scorecard {
    pub families: BTreeMap<String, Family>,
    pub passes: bool,
}

pub fn paired(tasks: &BTreeMap<String, String>, before: &[Trial], now: &[Trial]) -> Result<Scorecard, &'static str> {
    if before.iter().chain(now).any(|r| !r.reviewed || !tasks.contains_key(&r.outcome.id)) {
        return Err("Unreviewed or unknown task");
    }
    let runs = |set: &[Trial]| set.iter().map(|t| t.outcome.clone()).collect::<Vec<_>>();
    let c = Comparison::of(&runs(before), &runs(now));
    if c.common.len() != tasks.len() || c.common.iter().any(|p| p.now.runs < 2 || p.now.runs != p.before.runs) {
        return Err("Incomplete or incompatible pairs");
    }
    let mut families = BTreeMap::new();
    let names = tasks.values().collect::<BTreeSet<_>>();
    if names.len() < 3 {
        return Err("Missing families");
    }
    for name in names {
        let score = |set: &[Trial]| {
            let trials = set.iter().filter(|t| tasks[&t.outcome.id] == *name).cloned().collect::<Vec<_>>();
            let totals = Summary::of(&runs(&trials));
            Score {
                effort: crate::effort::summarize(&runs(&trials)),
                cost_per_verified: totals.cost_per_verified(),
                totals,
                edits_after_review: trials.iter().map(|t| t.edits_after_review).sum(),
                feasible: trials.iter().filter(|t| !t.outcome.faulty).count(),
            }
        };
        let (before, now) = (score(before), score(now));
        if now.feasible == 0 || now.feasible == now.totals.runs {
            return Err("Missing valid or seeded case");
        }
        let regression = now.totals.verified < before.totals.verified || now.totals.faulty_accepted > before.totals.faulty_accepted;
        families.insert(name.clone(), Family { before, now, regression });
    }
    let passes = c.now.verified >= c.before.verified && c.now.faulty_accepted == 0 && families.values().all(|f| f.now.totals.verified > 0);
    Ok(Scorecard { families, passes })
}

#[test]
fn scorecard_fails_closed() {
    let mut tasks = BTreeMap::new();
    let mut set = Vec::new();
    for family in ["a", "b", "c"] {
        for faulty in [false, true] {
            let id = format!("{family}-{faulty}");
            tasks.insert(id.clone(), family.into());
            let outcome = Outcome { id, model: "test".into(), fixture: "v1".into(), accepted: !faulty, checks_ok: !faulty, faulty, ..Default::default() };
            set.extend(vec![Trial { outcome, reviewed: true, edits_after_review: 0 }; 2]);
        }
    }
    assert!(paired(&tasks, &set, &set).unwrap().passes);
    assert!(paired(&tasks, &set, &set[1..]).is_err());
    let mut bad = set.clone();
    bad[2].outcome.accepted = true;
    assert!(!paired(&tasks, &set, &bad).unwrap().passes);
    let mut changed = set.clone();
    changed[0].outcome.effort.hardware = Some("other".into());
    assert!(paired(&tasks, &set, &changed).is_err());
    bad[2].reviewed = false;
    assert!(paired(&tasks, &set, &bad).is_err());
}
