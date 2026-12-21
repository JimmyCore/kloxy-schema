//! Measurements from the supplied brief through independent review.
use crate::eval::Outcome;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effort {
    pub overridden: bool,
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
        first_pass: verified.clone().filter(|r| r.effort.clean_first_pass()).count(),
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
    assert_eq!((result.first_submitted, result.first_pass, result.reviewed, result.stopped), (0, 0, 2, 1));
    assert_eq!(result.missing_review, 1);
    assert_eq!(result.cost_per_accepted, Some(2.0));
    assert_eq!(result.peak_bytes.unavailable, 4);
    assert_eq!(result.review_ms.median, None);
}

/// First observations belong to the task, including across save and resume.
#[derive(Clone, Debug, Default, Hash, Serialize, Deserialize)]
#[serde(default)]
pub struct DraftHistory {
    overridden: bool,
    submitted: Option<bool>,
    shown: Option<bool>,
    repairs: u32,
    retries: u32,
}

impl DraftHistory {
    pub fn overridden(&self) -> bool {
        self.overridden
    }

    pub fn override_gate(&mut self) {
        self.overridden = true;
    }

    pub fn submit(&mut self, ok: bool) {
        if self.submitted.is_some() {
            self.retries = self.retries.saturating_add(1);
        } else {
            self.submitted = Some(ok);
        }
    }

    pub fn repair(&mut self) {
        if self.shown.is_none() {
            self.repairs = self.repairs.saturating_add(1);
        }
    }

    pub fn needs_display(&self) -> bool {
        self.submitted.is_some() && self.shown.is_none()
    }

    pub fn display(&mut self, ok: bool) {
        if self.needs_display() {
            self.shown = Some(ok);
        }
    }

    pub fn report(&self, effort: &mut Effort) {
        effort.overridden = self.overridden;
        effort.first_submitted_ok = self.submitted;
        effort.first_shown_ok = self.shown;
        effort.repairs_before_display = self.shown.map(|_| self.repairs);
        effort.retries = self.submitted.map(|_| self.retries);
    }
}

#[test]
fn retries_and_repairs_survive_resume_without_inventing_review() {
    let mut history = DraftHistory::default();
    history.submit(false);
    history.repair();
    let mut resumed: DraftHistory = serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
    resumed.submit(true);
    resumed.display(true);
    resumed.display(false);
    resumed.repair();
    let mut run = Outcome { accepted: true, checks_ok: true, ..Default::default() };
    resumed.report(&mut run.effort);
    let results = summarize(std::slice::from_ref(&run));
    assert_eq!((results.first_submitted, results.reviewed, results.missing_review), (0, 0, 1));
    assert_eq!((run.effort.first_shown_ok, run.effort.retries, run.effort.repairs_before_display), (Some(true), Some(1), Some(1)));
    run.effort.reviewed_ok = Some(true);
    run.effort.correction_ms = Some(0);
    assert_eq!(summarize(&[run]).first_pass, 0);
}

impl Effort {
    fn clean_first_pass(&self) -> bool {
        self.first_submitted_ok == Some(true) && self.first_shown_ok == Some(true) && self.correction_ms == Some(0) && self.retries == Some(0) && self.repairs_before_display == Some(0)
    }
}
