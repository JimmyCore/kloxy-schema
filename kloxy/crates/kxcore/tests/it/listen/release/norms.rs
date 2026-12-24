//! Attach external reviews only after the independent runner and baseline checks.
use serde_json::{json, Value};
use std::collections::BTreeSet;

pub(in crate::listen) fn clauses(report: &Value, native: &Value) -> Option<Value> {
    let passed = report["crossChecks"]["evidence"].as_array()?.iter().find(|e| e["id"] == "NORM-1a")?;
    let artifact = report["artifacts"].as_array()?.iter().find(|a| a["id"] == "NORM-1a" && a["artifact"] == passed["path"])?;
    if artifact["reviewed"] != true || artifact["cases"]["complete"] != true {
        return None;
    }
    let preset = native["preset"].as_str()?;
    let revision = native["revision"].as_str()?;
    let rows = native["checks"].as_array()?;
    let mut matched = Vec::new();
    let mut seen = BTreeSet::new();
    for case in artifact["cases"]["observed"].as_array()?.iter().filter(|r| r["profile"] == preset) {
        let rule = &case["rule"];
        let object = rule["object"].as_str()?;
        let field = rule["scope"].as_str()?;
        let clause = case["clause"].as_str()?;
        if revision.is_empty()
            || case["revision"] != revision
            || rule["jurisdiction"] != "CH"
            || clause.trim().is_empty()
            || !seen.insert((object, field, clause))
            || !rows.iter().any(|r| {
                r["object"] == object
                    && r["field"] == field
                    && r["status"] == "verified"
                    && r["revision"] == revision
                    && r["appliesTo"] == preset
                    && !r["observed"].is_null()
                    && field != "normative.clause"
            })
        {
            return None;
        }
        matched.push(json!({"clause":clause,"rule":rule,"case":case["case"],"sha256":case["sha256"]}));
    }
    (!matched.is_empty()).then(|| json!(matched))
}

#[test]
fn only_current_unambiguous_review_can_supplement_a_verified_native_check() {
    for &preset in kxcore::ai::evidence::training::PRESETS {
        let native = json!({"preset":preset,"revision":"r","checks":[{"appliesTo":preset,"revision":"r","field":"physical.paths","object":preset,"status":"verified","observed":true}]});
        let case = json!({"case":"test","sha256":"digest","profile":preset,"revision":"r","clause":"example","rule":{"scope":"physical.paths","object":preset,"jurisdiction":"CH"}});
        let mut report =
            json!({"crossChecks":{"evidence":[{"id":"NORM-1a","path":"file"}]},"artifacts":[{"id":"NORM-1a","artifact":"file","reviewed":true,"cases":{"complete":true,"observed":[case]}}]});
        assert!(clauses(&report, &native).is_some());
        for path in ["/crossChecks/evidence", "/artifacts/0/reviewed", "/artifacts/0/cases/complete", "/artifacts/0/cases/observed/0/revision", "/artifacts/0/cases/observed/0/rule/object"] {
            let mut altered = report.clone();
            *altered.pointer_mut(path).unwrap() = Value::Null;
            assert!(clauses(&altered, &native).is_none());
        }
        report["artifacts"][0]["cases"]["observed"] = json!([case, case]);
        assert!(clauses(&report, &native).is_none());
    }
}
