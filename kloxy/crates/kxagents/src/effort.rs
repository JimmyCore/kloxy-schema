//! Measurements from the supplied brief through independent review.
use crate::eval::Outcome;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effort {
    pub first_submitted_ok: Option<bool>,
    pub first_shown_ok: Option<bool>,
    pub reviewed_ok: Option<bool>,
    pub repairs_before_display: Option<u32>,
    pub interventions: Option<u32>,
    pub retries: Option<u32>,
    pub elapsed_ms: Option<u64>,
    pub review_ms: Option<u64>,
    pub correction_ms: Option<u64>,
    pub clarification_ms: Option<u64>,
    pub preparation_ms: Option<u64>,
    pub peak_bytes: Option<u64>,
    pub cpu_ms: Option<u64>,
    pub hardware: Option<String>,
}

#[derive(Serialize)]
pub struct Distribution {
    pub samples: usize,
    pub unavailable: usize,
    pub median: Option<u64>,
    pub p95: Option<u64>,
}

fn distribution(values: impl Iterator<Item = Option<u64>>) -> Distribution {
    let mut sorted = Vec::new();
    let mut unavailable = 0;
    for v in values {
        match v {
            Some(n) => sorted.push(n),
            None => unavailable += 1,
        }
    }
    sorted.sort_unstable();
    let samples = sorted.len();
    let at = |percent: usize| sorted.get((samples * percent).div_ceil(100).saturating_sub(1)).copied();
    Distribution { samples, unavailable, median: at(50), p95: at(95) }
}

#[derive(Serialize)]
pub struct Results {
    pub first_submitted: usize,
    pub first_pass: usize,
    pub reviewed: usize,
    pub missing_review: usize,
    pub missing_first_pass: usize,
    pub stopped: usize,
    pub elapsed_ms: Distribution,
    pub review_ms: Distribution,
    pub correction_ms: Distribution,
    pub clarification_ms: Distribution,
    pub preparation_ms: Distribution,
    pub peak_bytes: Distribution,
    pub cpu_ms: Distribution,
    pub interventions: Distribution,
    pub retries: Distribution,
    pub repairs_before_display: Distribution,
    pub cost_per_accepted: Option<f64>,
}

pub fn summarize(runs: &[Outcome]) -> Results {
    let feasible = runs.iter().filter(|r| !r.faulty);
    let verified = feasible.clone().filter(|r| r.verified() && r.effort.reviewed_ok == Some(true));
    let reviewed = verified.clone().count();
    let readings = |f: fn(&Effort) -> Option<u64>| distribution(feasible.clone().map(|r| f(&r.effort)));
    Results {
        first_submitted: feasible.clone().filter(|r| r.stopped.is_none() && r.effort.first_submitted_ok == Some(true)).count(),
        first_pass: verified.clone().filter(|r| r.effort.first_shown_ok == Some(true) && r.effort.correction_ms == Some(0)).count(),
        reviewed,
        missing_review: feasible.clone().filter(|r| r.effort.reviewed_ok.is_none()).count(),
        missing_first_pass: feasible.clone().filter(|r| r.effort.first_shown_ok.is_none()).count(),
        stopped: feasible.clone().filter(|r| r.stopped.is_some()).count(),
        elapsed_ms: distribution(verified.map(|r| r.effort.elapsed_ms)),
        review_ms: readings(|e| e.review_ms),
        correction_ms: readings(|e| e.correction_ms),
        clarification_ms: readings(|e| e.clarification_ms),
        preparation_ms: readings(|e| e.preparation_ms),
        peak_bytes: readings(|e| e.peak_bytes),
        cpu_ms: readings(|e| e.cpu_ms),
        interventions: readings(|e| e.interventions.map(u64::from)),
        retries: readings(|e| e.retries.map(u64::from)),
        repairs_before_display: readings(|e| e.repairs_before_display.map(u64::from)),
        cost_per_accepted: (reviewed > 0).then(|| runs.iter().map(|r| r.cost).sum::<f64>() / reviewed as f64),
    }
}

#[test]
fn repairs_and_missing_readings_are_not_first_passes() {
    let mut r = Outcome { accepted: true, checks_ok: true, cost: 1.0, ..Default::default() };
    let mut runs = vec![r.clone()];
    r.effort = Effort { first_submitted_ok: Some(false), first_shown_ok: Some(true), reviewed_ok: Some(true), correction_ms: Some(0), elapsed_ms: Some(100), ..Default::default() };
    runs.push(r.clone());
    r.effort.correction_ms = Some(12);
    runs.push(r.clone());
    r.stopped = Some("timeout".into());
    runs.push(r);
    let result = summarize(&runs);
    assert_eq!((result.first_submitted, result.first_pass, result.reviewed, result.stopped), (0, 1, 2, 1));
    assert_eq!(result.missing_review, 1);
    assert_eq!(result.cost_per_accepted, Some(2.0));
    assert_eq!(result.peak_bytes.unavailable, 4);
    assert_eq!(result.review_ms.median, None);
}
