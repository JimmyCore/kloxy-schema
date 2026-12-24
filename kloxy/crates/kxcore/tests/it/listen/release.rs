//! The plan owns the denominator. Only observations from a separate run can fill it.
mod cases;
mod norms;
pub(super) use norms::clauses;
mod observations;
mod replays;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

const PLAN: &str = include_str!("../../../../../../docs/README.md");

fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines().filter(|line| line.starts_with("| ")).map(|line| line.split('|').map(str::trim).collect())
}

fn packages(field: &str) -> impl Iterator<Item = String> + '_ {
    field.split(", ").flat_map(|part| {
        let (start, end) = part.split_once('–').unwrap_or((part, part));
        (start.parse::<usize>().unwrap()..=end.parse::<usize>().unwrap()).map(|n| format!("SCHEMA-{n}"))
    })
}

#[derive(Clone, Copy)]
struct Observation<'a> {
    id: &'a str,
    key: &'a str,
    path: &'a str,
    executed: bool,
    waived: bool,
    passed: bool,
    reviewed: bool,
    within_budget: bool,
}

fn reconcile<'a>(ids: impl IntoIterator<Item = &'a str>, key: &str, observations: &[Observation<'_>]) -> Value {
    let mut passed = Vec::new();
    let mut issues = BTreeMap::new();
    let mut required = BTreeSet::new();
    for id in ids {
        assert!(required.insert(id) && !id.is_empty());
        let mut matches = observations.iter().filter(|o| o.id == id);
        let issue = match (matches.next(), matches.next()) {
            (None, _) => "missing",
            (_, Some(_)) => "duplicate",
            (Some(o), _) if key.is_empty() || o.key != key => "stale",
            (Some(o), _) if !o.executed => "skipped",
            (Some(o), _) if o.waived => "waived",
            (Some(o), _) if !o.passed => "failed",
            (Some(o), _) if !o.reviewed => "unreviewed",
            (Some(o), _) if !o.within_budget => "overBudget",
            (Some(o), _) if o.path.trim().is_empty() => "missingLink",
            (Some(o), _) => {
                passed.push(json!({"id":id,"path":o.path}));
                continue;
            }
        };
        issues.insert(id, issue);
    }
    json!({"required":required,"passed":passed.len(),"evidence":passed,"issues":issues,"complete":!required.is_empty() && issues.is_empty()})
}

pub(super) fn coverage(candidate: &str, inputs: &Value) -> Value {
    let mut report = match std::env::var_os("KLOXY_EVIDENCE_DIR") {
        Some(dir) => observations::score(std::path::Path::new(&dir), candidate, inputs).expect("invalid independent observations"),
        None => calculate(candidate, inputs, &[]),
    };
    report["replays"] = json!(replays::collect(candidate).expect("invalid replay evidence"));
    report
}

/// Local findings can veto a release, but can never grant independent credit.
pub(super) fn reconcile_local(report: &mut Value, counts: &Value, training: &Value) {
    let mut blockers = BTreeMap::new();
    if counts != &json!({"passed":120,"failed":0,"unrun":0,"partial":0}) {
        blockers.insert("SCHEMA-20", counts.clone());
    }
    let mut missing = BTreeMap::<&str, usize>::new();
    let mut incomplete = Vec::new();
    for &preset in kxcore::ai::evidence::training::PRESETS {
        let independent = &training[preset]["independent"];
        let rows = independent["checks"].as_array();
        if independent["status"] != "completed" || independent["verdict"] != "verified" || rows.is_none_or(|checks| checks.is_empty() || checks.iter().any(|c| c["status"] != "verified")) {
            incomplete.push(preset);
        }
        for check in rows.into_iter().flatten().filter(|r| r["status"] != "verified") {
            *missing.entry(check["field"].as_str().unwrap_or("unknown")).or_default() += 1;
        }
    }
    if !incomplete.is_empty() {
        blockers.insert("SCHEMA-25", json!({"presets":incomplete,"findings":missing}));
    }
    report["localBlockers"] = json!(blockers);
    if blockers.is_empty() {
        return;
    }
    let mut accepted = 0;
    for area in report["areas"].as_object_mut().unwrap().values_mut() {
        let affected: Vec<_> = area["packages"].as_array().unwrap().iter().filter(|v| blockers.contains_key(v.as_str().unwrap())).cloned().collect();
        if !affected.is_empty() {
            area["localBlockers"] = json!(affected);
            area["accepted"] = json!(false);
        }
        accepted += usize::from(area["accepted"] == true);
    }
    report["accepted"] = json!(accepted);
    report["readyForReview"] = json!(false);
    report["eligible"] = json!(false);
}

fn calculate(candidate: &str, inputs: &Value, observations: &[Observation<'_>]) -> Value {
    score_plan(PLAN, candidate, inputs, observations)
}

fn score_plan(plan: &str, candidate: &str, inputs: &Value, observations: &[Observation<'_>]) -> Value {
    let table = plan.split_once("## Release table").unwrap().1.split_once("## Stages").unwrap().0;
    let stages = plan.split_once("## Stages").unwrap().1.split_once("### Deferred").unwrap().0;
    let (implementation, trials) = stages.split_once("### Engineering inputs").unwrap();
    let mut packages_done = BTreeMap::new();
    let evidence: BTreeSet<_> = rows(trials).filter_map(|row| row[1].contains('-').then_some(row[1])).collect();
    for row in rows(implementation) {
        let id = row[1];
        if id.strip_prefix("SCHEMA-").is_some_and(|s| s.parse::<usize>().is_ok()) {
            assert!(packages_done.insert(id, row[4] == "done").is_none());
        }
    }
    let definitions: BTreeMap<_, _> = rows(stages).filter(|r| r[1].contains('-')).map(|r| (r[1], (r[2], r[3]))).collect();
    assert_eq!(definitions.len(), rows(stages).filter(|r| r[1].contains('-')).count(), "duplicate stage identity");
    let checks = plan.split_once("## Step 1").unwrap().1.split_once("## After Schema").unwrap().0;
    let key = if candidate.trim().is_empty() || inputs["profile"].as_str().is_none_or(|s| s.trim().is_empty()) {
        String::new()
    } else {
        kxdocs::versions::digest(json!([candidate, inputs, table.replace("\r\n", "\n"), definitions, checks.replace("\r\n", "\n")]).to_string().as_bytes())
    };
    let mut areas = BTreeMap::new();
    for row in rows(table).skip(1) {
        let mapped: Vec<_> = packages(row[3]).collect();
        assert!(!mapped.is_empty() && mapped.iter().all(|id| packages_done.contains_key(id.as_str())));
        let open: Vec<_> = mapped.iter().filter(|id| !packages_done[id.as_str()]).collect();
        let needed = row[4].trim_end_matches('.').rsplit_once(". ").unwrap().1.replace("PERF-1 through PERF-6", "PERF-1, PERF-2, PERF-3, PERF-4, PERF-5, PERF-6");
        let ids: Vec<_> = needed.split(", ").collect();
        assert!(ids.iter().all(|id| evidence.contains(id)), "{needed}");
        let mut status = reconcile(ids, &key, observations);
        status["accepted"] = json!(open.is_empty() && status["complete"] == true);
        status["openPackages"] = json!(open);
        status["packages"] = json!(mapped);
        assert!(areas.insert(row[1], status).is_none());
    }
    assert_eq!(areas.len(), 27);
    let accepted = areas.values().filter(|r| r["accepted"] == true).count();
    let sign_off = reconcile(["SCHEMA-R"], &key, observations);
    let prerequisites = reconcile(evidence.iter().copied().filter(|id| *id != "SCHEMA-R"), &key, observations);
    let all = reconcile(evidence, &key, observations);
    json!({"baseline":key,"candidate":candidate,"areas":areas,"accepted":accepted,"required":areas.len(),"crossChecks":all,
        "readyForReview":accepted==areas.len() && prerequisites["complete"]==true,
        "signOff":sign_off, "eligible":accepted==areas.len() && all["complete"]==true})
}

#[test]
fn incomplete_trials_never_count_as_accepted() {
    let ok = Observation { id: "trial", key: "current", path: "observations/1", executed: true, waived: false, passed: true, reviewed: true, within_budget: true };
    let score = |items: &[Observation<'_>]| reconcile(["trial"], "current", items);
    assert_eq!(score(&[ok])["complete"], true);
    assert_eq!(reconcile([], "current", &[])["complete"], false);
    assert_eq!(score(&[])["issues"]["trial"], "missing");
    assert_eq!(score(&[ok, ok])["issues"]["trial"], "duplicate");
    for (bad, reason) in [
        (Observation { key: "old", ..ok }, "stale"),
        (Observation { path: "", ..ok }, "missingLink"),
        (Observation { passed: false, ..ok }, "failed"),
        (Observation { reviewed: false, ..ok }, "unreviewed"),
        (Observation { executed: false, ..ok }, "skipped"),
        (Observation { waived: true, ..ok }, "waived"),
        (Observation { within_budget: false, ..ok }, "overBudget"),
    ] {
        assert_eq!(score(&[bad])["issues"]["trial"], reason);
    }
    let report = calculate("local", &json!({"profile":"public"}), &[]);
    let key = report["baseline"].as_str().unwrap();
    let mut observations: Vec<_> = report["crossChecks"]["required"].as_array().unwrap().iter().map(|id| Observation { id: id.as_str().unwrap(), key, ..ok }).collect();
    let scored = calculate("local", &json!({"profile":"public"}), &observations);
    assert_eq!(scored["crossChecks"]["complete"], true);
    assert_eq!(scored["areas"]["Internal SDK"]["complete"], true);
    assert_eq!(calculate("other", &json!({"profile":"public"}), &observations)["accepted"], 0);
    for (candidate, inputs) in [("local", json!({})), ("  ", json!({"profile":"public"})), ("local", json!({"profile":"changed"}))] {
        assert_eq!(calculate(candidate, &inputs, &observations)["crossChecks"]["passed"], 0);
    }
    observations.retain(|o| o.id != "NORM-1");
    assert_eq!(calculate("local", &json!({"profile":"public"}), &observations)["areas"]["Standards and rule coverage"]["issues"]["NORM-1"], "missing");
    assert_eq!(report["eligible"], false);
    assert_eq!(report["crossChecks"]["required"].as_array().unwrap().len(), 47);
}

#[test]
fn progress_does_not_replace_a_reviewed_run_or_final_approval() {
    let inputs = json!({"profile":"public"});
    let initial = calculate("build", &inputs, &[]);
    let done = PLAN.replace("active (code)", "done").replace("open (code)", "done");
    let scored = |runs: &[Observation<'_>]| score_plan(&done, "build", &inputs, runs);
    assert_eq!(scored(&[])["baseline"], initial["baseline"]);
    assert_eq!(scored(&[])["accepted"], 0);
    let changed = done.replace("Enforce one transaction", "Change the transaction");
    assert_ne!(score_plan(&changed, "build", &inputs, &[])["baseline"], initial["baseline"]);
    let mut runs: Vec<_> = initial["crossChecks"]["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|id| Observation { id: id.as_str().unwrap(), key: initial["baseline"].as_str().unwrap(), path: "test", executed: true, waived: false, passed: true, reviewed: true, within_budget: true })
        .collect();
    let final_review = runs.remove(runs.iter().position(|r| r.id == "SCHEMA-R").unwrap());
    let pending = scored(&runs);
    assert_eq!(pending["accepted"], 27);
    assert_eq!(pending["readyForReview"], true);
    assert_eq!(pending["eligible"], false);
    runs.push(final_review);
    assert_eq!(scored(&runs)["eligible"], true);
    let mut blocked = scored(&runs);
    reconcile_local(&mut blocked, &json!({"passed":119,"partial":1,"failed":0,"unrun":0}), &json!({}));
    assert_eq!(blocked["eligible"], false);
    assert_eq!(blocked["readyForReview"], false);
    assert_eq!(blocked["areas"]["Workshop and handover"]["accepted"], false);
    assert_eq!(blocked["areas"]["Checks and repairs"]["accepted"], false);
    assert!(blocked["accepted"].as_u64().unwrap() < 27);
    runs[0].passed = false;
    assert_eq!(scored(&runs)["eligible"], false);
}
