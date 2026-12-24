//! Match independently selected cases to immutable runner outputs before accepting the review.
use super::observations::read;
use serde::Deserialize;
use serde_json::json;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    case: String,
    revision: String,
    path: String,
    profile: String,
    expected: String,
    #[serde(default)]
    study: Option<Value>,
    #[serde(default)]
    product_role: Option<String>,
    #[serde(default)]
    clause: Option<String>,
    #[serde(default)]
    rule: Option<Rule>,
    #[serde(default)]
    render: Option<String>,
    #[serde(default)]
    budgets: BTreeMap<String, u64>,
}

/// Reviewed rule metadata is frozen separately from runner evidence.
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct Rule {
    jurisdiction: String,
    edition: String,
    amendment: String,
    method: String,
    scope: String,
    severity: String,
    object: String,
    positive: String,
    negative: String,
}

impl Rule {
    fn matches(&self, actual: &Value) -> bool {
        [&self.jurisdiction, &self.edition, &self.amendment, &self.method, &self.scope, &self.severity, &self.object, &self.positive, &self.negative].into_iter().all(|s| present(s))
            && self.positive.trim() != self.negative.trim()
            && actual["rule"] == json!(self)
            && actual["controls"]["positive"] == self.positive
            && actual["controls"]["negative"] == self.negative
            && actual["controls"]["positivePassed"] == true
            && actual["controls"]["negativeRejected"] == true
    }
}

#[test]
fn rule_controls_cannot_share_a_case_or_skip_the_negative() {
    let definition = json!({"jurisdiction":"CH","edition":"example","amendment":"none","method":"trace","scope":"example","severity":"blocker","object":"X1","positive":"valid","negative":"changed"});
    let mut rule: Rule = serde_json::from_value(definition.clone()).unwrap();
    let mut observation = json!({"rule":definition,"controls":{"positive":"valid","negative":"changed","positivePassed":true,"negativeRejected":true}});
    assert!(rule.matches(&observation));
    observation["controls"]["negativeRejected"] = json!(false);
    assert!(!rule.matches(&observation));
    observation["controls"]["negativeRejected"] = json!(true);
    observation["rule"]["edition"] = json!("old");
    assert!(!rule.matches(&observation));
    rule.negative = rule.positive.clone();
    observation["rule"] = json!(rule);
    observation["controls"]["negative"] = json!("valid");
    assert!(!rule.matches(&observation));
}

fn present(s: &str) -> bool {
    !s.trim().is_empty()
}

pub(super) fn reconcile(root: &Path, candidate: &str, id: &str, frozen: &Value, actual: &Value) -> Result<Value, String> {
    let cases: Vec<Case> = serde_json::from_value(frozen.clone()).map_err(|_| "missing or invalid frozen cases")?;
    let mut expected = BTreeMap::new();
    for case in &cases {
        if !present(&case.case) || expected.insert(&case.case, case).is_some() {
            return Err("duplicate or blank frozen case".into());
        }
    }
    let mut seen = BTreeSet::new();
    let mut passed = 0;
    let mut issues = BTreeMap::new();
    let mut results = Vec::new();
    for run in actual.as_array().ok_or("missing case results")? {
        let name = run["case"].as_str().ok_or("missing case")?.to_owned();
        let case = expected.get(&name).ok_or("unknown case")?;
        if !seen.insert(name.clone()) {
            return Err("duplicate case".into());
        }
        let file = run["file"].as_str().ok_or("missing runner link")?;
        let bytes = read(root, file)?;
        if run["sha256"] != format!("{:x}", Sha256::digest(&bytes)) {
            return Err("runner digest mismatch".into());
        }
        let raw: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid runner result")?;
        let trial = if matches!(id, "SCHEMA-AGENT" | "SCHEMA-CLI-L" | "SCHEMA-L") {
            let mut frozen = case.study.clone().ok_or("missing frozen study")?;
            if !frozen.is_object() || frozen.get("runs").is_some() || frozen["profile"] != case.profile || frozen["path"] != case.path {
                return Err("invalid frozen protocol".into());
            }
            let tasks = frozen["tasks"].as_object().ok_or("missing tasks")?;
            let unique = tasks.values().filter_map(|r| r["fixture"].as_str()).collect::<BTreeSet<_>>();
            if unique.len() != tasks.len() {
                return Err("duplicate or missing fixture".into());
            }
            frozen["runs"] = raw["runs"].clone();
            let study: kxagents::trials::Comparison = serde_json::from_value(frozen).map_err(|_| "missing independent study")?;
            Some(study.evaluate(candidate)?)
        } else {
            None
        };
        let metrics = trial.as_ref().unwrap_or(&raw["metrics"]);
        let issue = if ![&case.path, &case.revision, &case.profile, &case.expected].into_iter().all(|s| present(s))
            || raw["candidate"] != candidate
            || raw["case"] != name
            || raw["path"] != case.path
            || raw["revision"] != case.revision
            || raw["profile"] != case.profile
        {
            "stale"
        } else if raw["executed"] != true || raw["waived"] != false {
            "skipped"
        } else if raw["actual"] != case.expected || raw["acceptedCritical"] != false {
            "failed"
        } else if case.render.as_ref().is_some_and(|v| !present(v) || raw["render"] != *v) {
            "staleRender"
        } else if case.product_role.as_ref().is_some_and(|v| !present(v) || raw["product_role"] != *v) {
            "missingProduct"
        } else if case.clause.as_ref().is_some_and(|v| !present(v) || raw["clause"] != *v || run["reviewed"] != true) {
            "unreviewedClause"
        } else if (id == "NORM-1a" || case.rule.is_some()) && (case.clause.is_none() || case.rule.as_ref().is_none_or(|rule| !rule.matches(&raw))) {
            "missingRuleEvidence"
        } else if case.budgets.iter().any(|(k, max)| metrics[k].as_u64().is_none_or(|n| n > *max)) {
            "overBudget"
        } else if id.starts_with("PERF-") || id == "SCHEMA-CLI-P" {
            if case.budgets.is_empty() {
                "missingBudget"
            } else {
                ""
            }
        } else if matches!(id, "SCHEMA-AGENT" | "SCHEMA-CLI-L" | "SCHEMA-L") {
            if raw["mode"] != "live"
                || metrics["targetsMet"] != true
                || metrics["path"] != case.path
                || (id == "SCHEMA-CLI-L" && case.path != "coding")
                || metrics["attempts"].as_u64().unwrap_or(0) < 2
                || metrics["acceptedCritical"] != 0
            {
                "missingTrial"
            } else {
                ""
            }
        } else {
            ""
        };
        if issue.is_empty() {
            passed += 1;
        } else {
            issues.insert(name, issue);
        }
        results.push(json!({"case":case.case,"profile":case.profile,"clause":case.clause,"rule":case.rule,"expected":case.expected,"actual":raw["actual"],"file":file,"sha256":run["sha256"],"revision":raw["revision"],"path":raw["path"],"metrics":metrics,"executed":raw["executed"]}));
    }
    for name in expected.keys() {
        if !seen.contains(*name) {
            issues.insert((*name).clone(), "missing");
        }
    }
    Ok(json!({"expected":expected.keys().collect::<Vec<_>>(),"observed":results,"passed":passed,"required":cases.len(),"issues":issues,"complete":passed>0 && passed==cases.len()}))
}

#[test]
fn evidence_must_cover_the_actual_revision_and_every_frozen_case() {
    let temp = kxtest::Temp::new("case-check");
    let root = temp.path().canonicalize().unwrap();
    let case = json!({"case":"example","path":"editor","profile":"ch","revision":"r","expected":"ok","render":"image","product_role":"pump","clause":"rule","budgets":{"ms":50}});
    let raw = json!({"case":"example","path":"editor","profile":"ch","revision":"r","actual":"ok","render":"image","product_role":"pump","clause":"rule","metrics":{"ms":50},"candidate":"test","acceptedCritical":false,"executed":true,"waived":false});
    let check = |run: Value, reviewed: bool, twice: bool| {
        let bytes = serde_json::to_vec(&run).unwrap();
        std::fs::write(root.join("run.json"), &bytes).unwrap();
        let link = json!({"case":"example","file":"run.json","sha256":format!("{:x}",Sha256::digest(&bytes)),"reviewed":reviewed});
        let links = if twice { json!([link, link]) } else { json!([link]) };
        reconcile(&root, "test", "PLAN-V", &json!([case]), &links)
    };
    assert_eq!(check(raw.clone(), true, false).unwrap()["complete"], true);
    assert!(check(raw.clone(), true, true).is_err());
    assert_eq!(check(raw.clone(), false, false).unwrap()["complete"], false);
    for (field, bad) in [
        ("profile", json!("")),
        ("render", json!("old")),
        ("product_role", json!("")),
        ("executed", json!(false)),
        ("actual", json!("failed")),
        ("acceptedCritical", json!(true)),
        ("metrics", json!({"ms":51})),
    ] {
        let mut changed = raw.clone();
        changed[field] = bad;
        assert_eq!(check(changed, true, false).unwrap()["complete"], false, "{field}");
    }
}
