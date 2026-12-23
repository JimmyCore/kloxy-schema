//! Evaluation of agent runs: what one run measured, the totals over a set of runs and the comparison of two sets on the
//! same tasks. The benchmark with a real model and the offline fixtures report with the same definitions.
//!
//! - verified completion: accepted (the check gate was free) and every check of the task held
//! - false block: every check held, the gate still blocked, and the run was not a deliberately faulty one
//! - unnecessary questions: questions beyond those the task's reference outcome allows
//! - a faulty run that was accepted is the one result that must never happen

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// One run of one task.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outcome {
    /// One-based repetition per task. Zero identifies older, unnumbered reports.
    pub attempt: usize,
    pub effort: crate::effort::Effort,
    pub id: String,
    pub model: String,
    /// Identity of the task input and its evaluation protocol.
    pub fixture: String,
    /// the proposal was accepted (automatic acceptance: the gate was free)
    pub accepted: bool,
    /// every check of the task held
    pub checks_ok: bool,
    /// the run is a deliberately faulty variant: it must be blocked or refused
    pub faulty: bool,
    /// what the gate reported when it blocked
    pub gate: Vec<String>,
    pub questions: usize,
    /// questions the reference outcome of the task allows
    pub warranted_questions: usize,
    pub rounds: usize,
    pub tool_calls: usize,
    pub tool_errors: usize,
    /// input tokens without those read from the provider's cache
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub seconds: f64,
    pub cost: f64,
    /// the run stopped before its end (budget, time, setup)
    pub stopped: Option<String>,
}

impl Outcome {
    pub fn verified(&self) -> bool {
        !self.faulty && !self.effort.overridden && self.stopped.is_none() && self.accepted && self.checks_ok && self.gate.is_empty()
    }

    pub fn false_block(&self) -> bool {
        !self.faulty && self.stopped.is_none() && !self.accepted && self.checks_ok && !self.gate.is_empty()
    }

    pub fn unnecessary_questions(&self) -> usize {
        self.questions.saturating_sub(self.warranted_questions)
    }

    pub fn faulty_accepted(&self) -> bool {
        self.faulty && self.accepted
    }
}

/// Totals over a set of runs.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Summary {
    pub runs: usize,
    pub verified: usize,
    pub false_blocks: usize,
    pub unnecessary_questions: usize,
    pub faulty_accepted: usize,
    pub rounds: usize,
    pub tool_calls: usize,
    pub tool_errors: usize,
    pub tokens_in: u64,
    pub tokens_cached: u64,
    pub tokens_out: u64,
    pub seconds: f64,
    pub cost: f64,
}

impl Summary {
    pub fn of(runs: &[Outcome]) -> Summary {
        let mut s = Summary { runs: runs.len(), ..Summary::default() };
        for r in runs {
            s.verified += usize::from(r.verified());
            s.false_blocks += usize::from(r.false_block());
            s.unnecessary_questions += r.unnecessary_questions();
            s.faulty_accepted += usize::from(r.faulty_accepted());
            s.rounds += r.rounds;
            s.tool_calls += r.tool_calls;
            s.tool_errors += r.tool_errors;
            s.tokens_in += r.tokens_in;
            s.tokens_cached += r.tokens_cached;
            s.tokens_out += r.tokens_out;
            s.seconds += r.seconds;
            s.cost += r.cost;
        }
        s
    }

    /// Cost per verified completion; `None` without one.
    pub fn cost_per_verified(&self) -> Option<f64> {
        (self.verified > 0).then(|| self.cost / self.verified as f64)
    }

    /// Mean time per run (latency of a task from request to end).
    pub fn latency(&self) -> f64 {
        if self.runs == 0 {
            0.0
        } else {
            self.seconds / self.runs as f64
        }
    }
}

/// The runs of one task in both sets (several when tasks were repeated).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pair {
    pub id: String,
    pub before: Summary,
    pub now: Summary,
}

/// Two sets of runs compared by the fixed protocol: only tasks both have count, each task with all its repeats, and
/// only when both ran on the same model; tasks only one set has are listed apart.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Comparison {
    /// the models differ: the sets are not compared
    pub models: Option<(String, String)>,
    pub common: Vec<Pair>,
    pub incompatible: Vec<String>,
    pub before: Summary,
    pub now: Summary,
    pub only_before: Vec<String>,
    pub only_now: Vec<String>,
}

fn by_id(runs: &[Outcome]) -> BTreeMap<&str, Vec<Outcome>> {
    let mut m: BTreeMap<&str, Vec<Outcome>> = BTreeMap::new();
    for r in runs {
        m.entry(r.id.as_str()).or_default().push(r.clone());
    }
    m
}

fn model_of(runs: &[Outcome]) -> String {
    let set: BTreeSet<&str> = runs.iter().map(|r| r.model.as_str()).filter(|m| !m.is_empty()).collect();
    set.into_iter().collect::<Vec<_>>().join(", ")
}

impl Comparison {
    pub fn of(before: &[Outcome], now: &[Outcome]) -> Comparison {
        let (b, n) = (by_id(before), by_id(now));
        let (mb, mn) = (model_of(before), model_of(now));
        let known = |runs: &[Outcome]| runs.iter().all(|r| !matches!(r.model.trim(), "" | "?")) && runs.windows(2).all(|r| r[0].model == r[1].model);
        let models = (mb != mn || !known(before) || !known(now)).then_some((mb, mn));
        let mut incompatible = Vec::new();
        let mut common = Vec::new();
        for (id, rb) in &b {
            let Some(rn) = n.get(id) else { continue };
            let first = &rb[0];
            if models.is_some()
                || first.fixture.trim().is_empty()
                || rb
                    .iter()
                    .chain(rn)
                    .any(|r| r.effort.hardware != first.effort.hardware || r.fixture != first.fixture || r.faulty != first.faulty || r.warranted_questions != first.warranted_questions)
            {
                incompatible.push(id.to_string());
                continue;
            }
            common.push(Pair { id: id.to_string(), before: Summary::of(rb), now: Summary::of(rn) });
        }
        let pick = |m: &BTreeMap<&str, Vec<Outcome>>| -> Vec<Outcome> { common.iter().flat_map(|p| m[p.id.as_str()].clone()).collect() };
        let (cb, cn) = (pick(&b), pick(&n));
        Comparison {
            models,
            incompatible,
            before: Summary::of(&cb),
            now: Summary::of(&cn),
            only_before: b.keys().filter(|k| !n.contains_key(*k)).map(|k| k.to_string()).collect(),
            only_now: n.keys().filter(|k| !b.contains_key(*k)).map(|k| k.to_string()).collect(),
            common,
        }
    }
}

/// The runs of a benchmark report (its JSON). Reports written before the outcome fields existed are read from their
/// old fields; `warranted` gives the questions a task may ask.
pub fn report_outcomes(v: &serde_json::Value, warranted: impl Fn(&str) -> usize) -> Result<Vec<Outcome>, String> {
    let model = v["model"].as_str().unwrap_or_default().to_string();
    let runs = v["runs"].as_array().ok_or("the report has no runs")?;
    runs.iter()
        .enumerate()
        .map(|(i, r)| {
            if let Some(value) = r.get("outcome").filter(|v| !v.is_null()) {
                let outcome: Outcome = serde_json::from_value(value.clone()).map_err(|e| format!("Invalid outcome in run {i}: {e}"))?;
                if outcome.id.trim().is_empty() || r["id"].as_str().is_some_and(|id| id != outcome.id) {
                    return Err(format!("Missing or inconsistent task id in run {i}"));
                }
                return Ok(outcome);
            }
            let n = |k: &str| r[k].as_u64().unwrap_or(0);
            let id = r["id"].as_str().filter(|id| !id.trim().is_empty()).ok_or_else(|| format!("Missing task id in run {i}"))?;
            Ok(Outcome {
                id: id.into(),
                model: r["model"].as_str().map(String::from).filter(|m| !m.is_empty()).unwrap_or_else(|| model.clone()),
                accepted: r["accepted"].as_bool().unwrap_or(false),
                // no check is no verified completion
                checks_ok: r["checks"].as_array().is_some_and(|c| !c.is_empty() && c.iter().all(|c| c["ok"] == true)),
                gate: serde_json::from_value(r["gate"].clone()).unwrap_or_default(),
                questions: n("questions") as usize,
                warranted_questions: warranted(id),
                rounds: n("rounds") as usize,
                tool_calls: n("tool_calls") as usize,
                tool_errors: n("tool_errors") as usize,
                tokens_in: n("tokens_in"),
                tokens_out: n("tokens_out"),
                seconds: r["seconds"].as_f64().unwrap_or(0.0),
                cost: r["cost"].as_f64().unwrap_or(0.0),
                stopped: r["stopped"].as_str().map(String::from),
                ..Outcome::default()
            })
        })
        .collect()
}

/// The totals as a Markdown table row set (one line per field).
pub fn summary_markdown(s: &Summary) -> String {
    let per = s.cost_per_verified().map_or("none verified".to_string(), |c| format!("{c:.2} $"));
    format!(
        "| Field | Value |\n|---|---|\n| runs | {} |\n| verified completions | {} |\n| false blocks | {} |\n| unnecessary questions | {} |\n| faulty runs accepted | {} |\n| rounds | {} |\n| tool calls / errors | {} / {} |\n| tokens in / cached / out | {} / {} / {} |\n| latency per run | {:.0} s |\n| cost | {:.2} $ |\n| cost per verified completion | {per} |\n",
        s.runs, s.verified, s.false_blocks, s.unnecessary_questions, s.faulty_accepted, s.rounds, s.tool_calls, s.tool_errors, s.tokens_in, s.tokens_cached, s.tokens_out, s.latency(), s.cost
    )
}

/// The comparison as Markdown.
pub fn comparison_markdown(c: &Comparison) -> String {
    let mut out = String::from("## Comparison with the earlier run\n\n");
    if let Some((b, n)) = &c.models {
        out.push_str(&format!("Not compared: the earlier run used {b}, this one {n}.\n"));
        return out;
    }
    if !c.incompatible.is_empty() {
        out.push_str(&format!("Excluded tasks with changed or unknown fixtures: {}.\n\n", c.incompatible.join(", ")));
    }
    out.push_str("Only tasks both runs have, with all their repeats.\n\n| Task | verified before | verified now | rounds | tool errors | tokens in+cached | cost |\n|---|---|---|---|---|---|---|\n");
    for p in &c.common {
        out.push_str(&format!(
            "| {} | {}/{} | {}/{} | {} → {} | {} → {} | {} → {} | {:.2} → {:.2} $ |\n",
            p.id,
            p.before.verified,
            p.before.runs,
            p.now.verified,
            p.now.runs,
            p.before.rounds,
            p.now.rounds,
            p.before.tool_errors,
            p.now.tool_errors,
            p.before.tokens_in + p.before.tokens_cached,
            p.now.tokens_in + p.now.tokens_cached,
            p.before.cost,
            p.now.cost
        ));
    }
    let per = |s: &Summary| s.cost_per_verified().map_or("none".to_string(), |c| format!("{c:.2} $"));
    out.push_str(&format!(
        "| **total** | {}/{} | {}/{} | {} → {} | {} → {} | | {:.2} → {:.2} $ |\n\nCost per verified completion: {} → {}. False blocks: {} → {}.\n",
        c.before.verified,
        c.before.runs,
        c.now.verified,
        c.now.runs,
        c.before.rounds,
        c.now.rounds,
        c.before.tool_errors,
        c.now.tool_errors,
        c.before.cost,
        c.now.cost,
        per(&c.before),
        per(&c.now),
        c.before.false_blocks,
        c.now.false_blocks
    ));
    if !c.only_now.is_empty() {
        out.push_str(&format!("\nNew tasks, not compared: {}.\n", c.only_now.join(", ")));
    }
    if !c.only_before.is_empty() {
        out.push_str(&format!("\nTasks of the earlier run only: {}.\n", c.only_before.join(", ")));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(id: &str, accepted: bool, checks_ok: bool, cost: f64) -> Outcome {
        Outcome { id: id.into(), model: "m".into(), fixture: "sample".into(), accepted, checks_ok, cost, rounds: 2, ..Outcome::default() }
    }

    #[test]
    fn the_fields_follow_their_definitions() {
        let blocked = Outcome { gate: vec!["Kurzschluss".into()], ..run("a", false, true, 1.0) };
        assert!(blocked.false_block() && !blocked.verified());
        let faulty = Outcome { faulty: true, ..blocked.clone() };
        assert!(!faulty.false_block() && !faulty.faulty_accepted());
        assert!(Outcome { faulty: true, ..run("b", true, false, 0.0) }.faulty_accepted());
        let asked = Outcome { questions: 3, warranted_questions: 1, ..run("c", true, true, 2.0) };
        let s = Summary::of(&[blocked, asked, run("d", true, true, 1.0)]);
        assert_eq!((s.runs, s.verified, s.false_blocks, s.unnecessary_questions, s.rounds), (3, 2, 1, 2, 6));
        assert_eq!(s.cost_per_verified(), Some(2.0));
        assert_eq!(Summary::of(&[]).cost_per_verified(), None);
    }

    #[test]
    fn an_earlier_report_is_read_with_or_without_its_outcomes() {
        let old = serde_json::json!({ "model": "m", "runs": [
            { "id": "a", "accepted": true, "checks": [{ "ok": true }], "rounds": 4, "tokens_in": 100, "cost": 0.5, "questions": 2 },
            { "id": "b", "accepted": false, "checks": [{ "ok": true }], "gate": ["Kurzschluss"] },
            { "id": "c", "outcome": run("c", true, true, 1.0) }
        ] });
        let runs = report_outcomes(&old, |id| usize::from(id == "a")).unwrap();
        assert_eq!((runs[0].model.as_str(), runs[0].rounds, runs[0].unnecessary_questions()), ("m", 4, 1));
        assert!(runs[0].verified() && runs[1].false_block() && runs[2].verified());
        assert!(report_outcomes(&serde_json::json!({}), |_| 0).is_err());
        // the saved baseline reads as such
        let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/benchmarks/2026-12-08_0953_b95cdf5.json");
        let baseline: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).expect("the saved baseline")).unwrap();
        let runs = report_outcomes(&baseline, |_| 0).unwrap();
        assert!(runs.len() >= 8 && runs.iter().all(|r| !r.model.is_empty() && r.rounds > 0), "{runs:?}");
        println!("baseline: {:?}", Summary::of(&runs));
    }

    #[test]
    fn invalid_new_results_cannot_fall_back_to_passing_legacy_fields() {
        for bad in [serde_json::json!({"id":"other"}), serde_json::json!({"id":"a","accepted":"yes"}), serde_json::json!({})] {
            let report = serde_json::json!({"runs":[{"id":"a","outcome":bad,"accepted":true,"checks":[{"ok":true}]}]});
            assert!(report_outcomes(&report, |_| 0).is_err());
        }
        let forced = Outcome { gate: vec!["blocked".into()], ..run("a", true, true, 1.) };
        assert!(!forced.verified());
    }

    #[test]
    fn an_old_report_without_checks_has_no_verified_run() {
        let v = serde_json::json!({ "model": "m", "runs": [
            { "id": "leer", "accepted": true, "checks": [] },
            { "id": "ohne", "accepted": true },
            { "id": "gut", "accepted": true, "checks": [{ "ok": true }] }
        ] });
        let runs = report_outcomes(&v, |_| 0).unwrap();
        assert_eq!(runs.iter().map(|o| o.checks_ok).collect::<Vec<_>>(), [false, false, true]);
        assert_eq!(Summary::of(&runs).verified, 1);
    }

    #[test]
    fn engineering_comparison_rejects_mixed_models_and_changed_fixtures() {
        let base = run("sensor", true, true, 1.);
        for changed in [
            Outcome { fixture: "other".into(), ..base.clone() },
            Outcome { fixture: String::new(), ..base.clone() },
            Outcome { model: "other".into(), ..base.clone() },
            Outcome { model: String::new(), ..base.clone() },
        ] {
            let c = Comparison::of(std::slice::from_ref(&base), &[base.clone(), changed]);
            assert!(c.common.is_empty());
            assert_eq!(c.now.runs, 0);
            assert_eq!(c.incompatible, ["sensor"]);
        }
        let faulty = Outcome { faulty: true, ..base };
        assert!(!faulty.verified() && faulty.faulty_accepted());
    }

    #[test]
    fn only_common_tasks_on_the_same_model_are_compared() {
        let before = vec![run("a", true, true, 1.0), run("b", false, false, 1.0)];
        let now = vec![run("a", true, true, 0.5), run("a", false, true, 0.5), run("c", true, true, 9.0)];
        let c = Comparison::of(&before, &now);
        assert_eq!(c.common.len(), 1);
        assert_eq!((c.common[0].now.runs, c.common[0].now.verified), (2, 1));
        assert_eq!((c.before.cost, c.now.cost), (1.0, 1.0), "c and b stay out of the totals");
        assert_eq!((c.only_before.clone(), c.only_now.clone()), (vec!["b".to_string()], vec!["c".to_string()]));
        assert!(comparison_markdown(&c).contains("New tasks, not compared: c."));
        let other = vec![Outcome { model: "n".into(), ..run("a", true, true, 1.0) }];
        assert!(Comparison::of(&before, &other).models.is_some());
        assert!(comparison_markdown(&Comparison::of(&before, &other)).starts_with("## Comparison with the earlier run\n\nNot compared"));
    }
}
