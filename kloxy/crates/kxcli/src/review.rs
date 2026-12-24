//! One portable, private page. A bundle carries the exact pixels' source and
//! register together. The caller owns the output stream and any subsequent save.
use crate::Response;
use kxcore::jobs::HeatingJob;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::path::Path;

const MAX_BYTES: usize = 8 * 1024 * 1024;

fn load(path: &str, revision: &str, page: i64) -> Response {
    let mut job = HeatingJob::open(Path::new(path), true).map_err(|_| (2, "invalidJob"))?;
    let mut result = job.review_page(revision, page).map_err(|e| match e {
        kxsdk::api::tools::engineering::JobError::StaleRevision {} => (4, "draftChanged"),
        _ => (2, "invalidPage"),
    })?;
    if result["asset"]["bytes"].as_u64().unwrap_or_default() > MAX_BYTES as u64 {
        return Err((6, "assetLimit"));
    }
    result["project"] = json!(job.project().head().number);
    Ok(result)
}

fn delta(before: &Value, after: &Value) -> Value {
    let mut changes = serde_json::Map::new();
    for section in ["rows", "regions"] {
        let keys = |v: &Value| v[section].as_object().unwrap().keys().cloned().collect::<std::collections::BTreeSet<_>>();
        let (a, b) = (keys(before), keys(after));
        for key in a.union(&b).filter(|k| before[section][*k] != after[section][*k]) {
            changes.insert(format!("{section}/{key}"), json!({"before":before[section][key],"after":after[section][key]}));
        }
    }
    json!({"objects":changes,"printChanged":before["print"]["pdfSha256"]!=after["print"]["pdfSha256"],"imageChanged":before["asset"]["sha256"]!=after["asset"]["sha256"]})
}

pub(super) fn review(path: &str, revision: &str, number: &str, expected: &str, prior: Option<(&str, &str)>) -> Response {
    let _settings = kxcore::settings::SettingsHere::enter();
    let page = number.parse::<i64>().ok().filter(|n| *n > 0).ok_or((2, "invalidPage"))?;
    let current = load(path, revision, page)?;
    if current["asset"]["sha256"] != expected {
        return Err((4, "staleImage"));
    }
    let mut result = json!({"version":1,"status":"completed","operation":"review","kind":"privateDraft",
        "revision":revision,"page":page,"issued":false,"engineeringRelease":false,"verdict":"incomplete",
        "omitted":["otherPages","externalSources","engineeringRelease"]});
    if let Some((source, base)) = prior {
        let before = load(source, base, page)?;
        if before["project"] != current["project"] {
            return Err((2, "differentProjects"));
        }
        if before["sheet"] != current["sheet"] {
            return Err((2, "differentSheets"));
        }
        result["diff"] = delta(&before, &current);
        result["before"] = before;
    }
    result["current"] = current;
    let bytes = serde_json::to_vec(&result).map_err(|_| (5, "invalidReview"))?;
    if bytes.len() > MAX_BYTES - 128 {
        return Err((6, "assetLimit"));
    }
    result["sha256"] = json!(format!("{:x}", Sha256::digest(bytes)));
    Ok(result)
}

#[test]
fn a_renamed_pin_is_visible_even_with_unchanged_ink_and_neighbours() {
    let before = json!({"rows":{"pin/7":{"object":7,"name":"R"},"pin/8":{"object":8,"name":"M"}},"regions":{"7":[1,2,3,4],"8":[5,6,7,8]},"asset":{"sha256":"same"}});
    let mut after = before.clone();
    after["rows"]["pin/7"]["name"] = json!("S");
    let diff = delta(&before, &after);
    assert_eq!(diff["imageChanged"], false);
    assert_eq!(diff["objects"].as_object().unwrap().len(), 1);
    assert_eq!(diff["objects"]["rows/pin/7"]["after"]["name"], "S");
}
