//! Read independent results from an explicitly selected local evidence directory.
use super::Observation;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    id: String,
    baseline: String,
    artifact: String,
    sha256: String,
    runner: String,
    reviewer: String,
    #[serde(default)]
    trade_reviewer: String,
    executed: bool,
    waived: bool,
    passed: bool,
    within_budget: bool,
}

pub(super) fn read(root: &Path, name: &str) -> Result<Vec<u8>, String> {
    if name.is_empty() || name.starts_with('.') || name.ends_with('.') || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) {
        return Err("invalid artifact name".into());
    }
    let path = root.join(name);
    if !path.is_file() || path.canonicalize().ok().as_ref() != Some(&path) {
        return Err("missing or external artifact".into());
    }
    kxkxp::io::read_limited(&path).map_err(|_| "unreadable artifact".into())
}

fn independent(name: &str, runner: &str) -> bool {
    !name.trim().is_empty()
        && !name.trim().eq_ignore_ascii_case(runner.trim())
        && !["agent", "reporter", "local", "kloxy", "codex"].iter().any(|x| name.trim().split(|c: char| !c.is_alphabetic()).any(|part| x.eq_ignore_ascii_case(part)))
}

pub(super) fn score(root: &Path, candidate: &str, inputs: &Value) -> Result<Value, String> {
    let root = root.canonicalize().map_err(|_| "missing evidence directory")?;
    let records: Vec<Record> = serde_json::from_slice(&read(&root, "observations.json")?).map_err(|_| "invalid observations")?;
    let empty = super::calculate(candidate, inputs, &[]);
    let required = empty["crossChecks"]["required"].as_array().unwrap();
    let mut ids = BTreeSet::new();
    let mut artifacts = BTreeSet::new();
    let mut observations = Vec::new();
    let mut links = Vec::new();
    let mut runner_files = BTreeSet::new();
    if inputs["cases"].as_object().is_some_and(|m| m.keys().any(|id| !required.iter().any(|r| r == id))) {
        return Err("unknown frozen evidence identity".into());
    }
    for r in &records {
        if !required.iter().any(|id| id == &r.id) || !ids.insert(&r.id) {
            return Err("unknown or duplicate evidence identity".into());
        }
        if !artifacts.insert(r.artifact.to_ascii_lowercase()) || r.artifact.eq_ignore_ascii_case("observations.json") {
            return Err("reused artifact".into());
        }
        let bytes = read(&root, &r.artifact)?;
        if bytes.is_empty() || format!("{:x}", Sha256::digest(&bytes)) != r.sha256 {
            return Err("artifact digest mismatch".into());
        }
        let result: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid artifact")?;
        if result["id"] != r.id
            || result["baseline"] != r.baseline
            || result["runner"] != r.runner
            || result["executed"] != r.executed
            || result["passed"] != r.passed
            || result["waived"] != r.waived
            || result["within_budget"] != r.within_budget
            || result["observations"].as_array().is_none_or(Vec::is_empty)
        {
            return Err("artifact does not match submitted outcome".into());
        }
        let cases = super::cases::reconcile(&root, candidate, &r.id, &inputs["cases"][&r.id], &result["observations"])?;
        for case in cases["observed"].as_array().unwrap() {
            let file = case["file"].as_str().unwrap().to_ascii_lowercase();
            if file == "observations.json" || artifacts.contains(&file) || !runner_files.insert(file) {
                return Err("reused runner evidence".into());
            }
        }
        if runner_files.contains(&r.artifact.to_ascii_lowercase()) {
            return Err("runner used as index".into());
        }
        let reviewed = !candidate.trim().eq_ignore_ascii_case("local")
            && !r.runner.trim().is_empty()
            && independent(&r.reviewer, &r.runner)
            && (r.id != "SCHEMA-R" || (independent(&r.trade_reviewer, &r.runner) && independent(&r.trade_reviewer, &r.reviewer)));
        observations.push(Observation {
            id: &r.id,
            key: &r.baseline,
            path: &r.artifact,
            executed: r.executed,
            waived: r.waived,
            passed: r.passed && cases["complete"] == true,
            reviewed,
            within_budget: r.within_budget,
        });
        links.push(json!({"cases":cases,"id":r.id,"artifact":r.artifact,"sha256":r.sha256,"executed":r.executed,"reviewed":reviewed}));
    }
    let mut report = super::calculate(candidate, inputs, &observations);
    report["artifacts"] = json!(links);
    Ok(report)
}

#[test]
fn observations_must_reference_the_recorded_result() {
    let temp = kxtest::Temp::new("independent-evidence");
    let inputs = json!({"profile":"public","cases":{"PLAN-V":[{"case":"school","path":"editor","revision":"1","profile":"ch","expected":"ok"}]}});
    let raw = json!({"case":"school","candidate":"build","path":"editor","revision":"1","profile":"ch","actual":"ok","executed":true,"waived":false,"acceptedCritical":false}).to_string();
    std::fs::write(temp.join("run.json"), &raw).unwrap();
    let hash = format!("{:x}", Sha256::digest(raw));
    let key = super::calculate("build", &inputs, &[])["baseline"].clone();
    let artifact = json!({"id":"PLAN-V","baseline":key,"runner":"test-runner","passed":true,"executed":true,"waived":false,"within_budget":true,"observations":[{"case":"school","file":"run.json","sha256":hash}]});
    let bytes = serde_json::to_vec(&artifact).unwrap();
    std::fs::write(temp.join("result.json"), &bytes).unwrap();
    let mut row = artifact;
    row.as_object_mut().unwrap().remove("observations");
    row["artifact"] = json!("result.json");
    row["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
    row["reviewer"] = json!("independent");
    let run = |records: Value| {
        std::fs::write(temp.join("observations.json"), records.to_string()).unwrap();
        score(temp.path(), "build", &inputs)
    };
    assert_eq!(run(json!([row])).unwrap()["crossChecks"]["passed"], 1);
    assert!(run(json!([row, row])).is_err());
    for (field, value) in [("id", "UNKNOWN"), ("artifact", "../result.json"), ("sha256", "stale"), ("baseline", "other")] {
        let mut invalid = row.clone();
        invalid[field] = json!(value);
        assert!(run(json!([invalid])).is_err());
    }
    row["reviewer"] = row["runner"].clone();
    assert_eq!(run(json!([row])).unwrap()["crossChecks"]["issues"]["PLAN-V"], "unreviewed");
}
