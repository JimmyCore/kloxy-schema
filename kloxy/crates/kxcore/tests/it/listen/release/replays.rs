//! Redacted local diagnostics. No replay enters independent acceptance.
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub(super) fn collect(candidate: &str) -> Result<Vec<Value>, String> {
    let mut out = Vec::new();
    if let Some(list) = std::env::var_os("KLOXY_REPLAY_FILES") {
        for file in std::env::split_paths(&list) {
            let bytes = kxkxp::io::read_limited(&file).map_err(|_| "missing replay")?;
            let input = std::str::from_utf8(&bytes).map_err(|_| "invalid replay encoding")?;
            let records: Vec<_> = input.lines().filter_map(|line| line.strip_prefix("KLOXY_CLI ")).collect();
            if records.is_empty() {
                let result = summary(input, candidate)?;
                let report: Value = serde_json::from_str(input).map_err(|_| "invalid replay")?;
                if report["kind"] == "scriptedReplay" && report["attempt"].is_object() {
                    let page = kxkxp::io::read_limited(&file.with_file_name("review.json")).map_err(|_| "missing draft review")?;
                    if !matches_review(&report, &page) {
                        return Err("mismatched draft review".into());
                    }
                }
                out.push(result);
            } else {
                for record in records {
                    out.push(summary(record, candidate)?);
                }
            }
        }
    }
    let mut unique = std::collections::BTreeSet::new();
    if out.iter().any(|row| !unique.insert(row["sha256"].as_str().unwrap())) {
        return Err("duplicate replay".into());
    }
    Ok(out)
}

fn matches_review(report: &Value, bytes: &[u8]) -> bool {
    if bytes.len() > 8 * 1024 * 1024 || report["review"]["file"] != format!("{:x}", Sha256::digest(bytes)) {
        return false;
    }
    let Ok(bundle) = serde_json::from_slice::<Value>(bytes) else { return false };
    let page = &bundle["current"];
    let Some(svg) = page["asset"]["svg"].as_str() else { return false };
    bundle["kind"] == "privateDraft"
        && bundle["issued"] == false
        && bundle["engineeringRelease"] == false
        && bundle.get("before").is_none()
        && bundle["revision"] == report["review"]["revision"]
        && page["revision"] == bundle["revision"]
        && page["page"] == 101
        && bundle["page"] == page["page"]
        && page["asset"]["sha256"] == report["review"]["image"]
        && page["asset"]["sha256"] == format!("{:x}", Sha256::digest(svg.as_bytes()))
        && digest(&page["print"]["pdfSha256"])
        && page["print"]["findings"].is_array()
        && page["regions"].as_object().is_some_and(|m| !m.is_empty())
}

fn digest(v: &Value) -> bool {
    v.as_str().is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn installed(v: &Value, steps: &[Value], candidate: &str) -> bool {
    let previous = &v["previous"];
    if v["fromVersion"] != "0.1.0"
        || v["toVersion"] != "0.1.1"
        || !digest(previous)
        || !digest(&v["candidate"])
        || v["candidate"] != candidate
        || previous == candidate
        || v["reinstalled"] != true
        || !digest(&v["replay"])
        || !digest(&v["studio"]["digest"])
        || v["studio"]["pages"].as_u64().is_none_or(|n| n < 2)
    {
        return false;
    }
    let new = &v["candidate"];
    let expected = [
        ("Install", previous),
        ("Verify", previous),
        ("Preview", new),
        ("Verify", previous),
        ("Install", new),
        ("Verify", new),
        ("Rollback", previous),
        ("Verify", previous),
        ("Install", new),
        ("Verify", new),
    ];
    steps.len() == expected.len() && steps.iter().zip(expected).all(|(row, (action, id))| row["action"] == action && row["id"] == *id)
}

// The v1 package exposes seventeen job contracts, each with a pair of input controls.
const V1_JOBS: usize = 17;
const FLOW: &[(&str, i32)] = &[
    ("init", 0),
    ("restore", 0),
    ("run", 2),
    ("check", 0),
    ("run", 0),
    ("run", 0),
    ("run", 0),
    ("resume", 0),
    ("query", 0),
    ("query", 0),
    ("test", 0),
    ("validate", 5),
    ("diff", 0),
    ("open", 0),
    ("copy", 0),
    ("open", 0),
    ("copy", 4),
    ("open", 0),
    ("interrupt", -1),
    ("resume", 0),
    ("discard", 6),
    ("resume", 0),
    ("run", 0),
    ("run", 4),
    ("run", 0),
    ("render", 0),
    ("review", 4),
    ("review", 0),
    ("copy", 0),
    ("open", 0),
];
#[test]
fn sdk_requires_a_bound_correction_and_ordered_execution() {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let mut steps = vec![];
    for (cmd, exit) in [("types", 0), ("native", 0), ("isolation", 0), ("capabilities", 0), ("help", 0)]
        .into_iter()
        .chain((0..V1_JOBS).flat_map(|_| [("describe", 0), ("help", 0), ("check-input", 0), ("check-input", 2)]))
        .chain(FLOW.iter().copied())
    {
        steps.push(json!({"command":cmd,"exit":exit,"expected":exit,"digest":a}));
    }
    let start = steps.len() - FLOW.len();
    steps[start + 2]["outcome"] = json!("typeError");
    steps[start + 4]["digest"] = json!(b);
    steps[start + 26]["outcome"] = json!("staleImage");
    let v = json!({"review":{"image":b,"file":a,"digest":a,"revision":"drawing"},"drawing":{"revision":"drawing"},"package":a,"version":"test","revision":"r","attempt":{"build":a,"path":"coding","mode":"offlineReplay","reviewed":false,"task":"public-h01","tools":"test","attempt":1,"corrections":1,"calls":steps.len(),"elapsedMs":3,"final_revision":"r","script":a,"correctedScript":b,"profile":a,"initial":a,"displayed":b}});
    assert!(sdk(&v, &steps, &a));
    for key in ["image", "file", "revision"] {
        let mut stale = v.clone();
        stale["review"][key] = Value::Null;
        assert!(!sdk(&stale, &steps, &a));
    }
    for i in 0..steps.len() {
        let mut bad = steps.clone();
        bad[i]["command"] = json!("wrong");
        assert!(!sdk(&v, &bad, &a), "{i}");
    }
    steps[start + 2]["digest"] = json!(b);
    assert!(!sdk(&v, &steps, &a));
}
fn sdk(v: &Value, steps: &[Value], candidate: &str) -> bool {
    let a = &v["attempt"];
    if v["version"].as_str().is_none_or(|v| v.trim().is_empty())
        || v["package"] != candidate
        || !digest(&v["package"])
        || a["build"] != candidate
        || a["path"] != "coding"
        || a["mode"] != "offlineReplay"
        || a["reviewed"] != false
        || a["task"] != "public-h01"
        || a["tools"] != v["version"]
        || a["attempt"] != 1
        || a["corrections"] != 1
        || a["calls"] != steps.len()
        || a["elapsedMs"].as_u64().is_none()
        || a["final_revision"] != v["revision"]
        || v["revision"].as_str().is_none_or(|s| s.trim().is_empty())
        || a["script"] == a["correctedScript"]
        || ["profile", "script", "correctedScript", "initial", "displayed"].iter().any(|k| !digest(&a[*k]))
    {
        return false;
    }
    let Some(start) = steps.iter().position(|s| s["command"] == "init") else { return false };
    let prefix = &steps[..start];
    if prefix.len() != 5 + V1_JOBS * 4
        || prefix.iter().take(5).zip(["types", "native", "isolation", "capabilities", "help"]).any(|(s, c)| s["command"] != c || s["exit"] != 0)
        || prefix[5..]
            .chunks_exact(4)
            .any(|chunk| chunk.iter().zip([("describe", 0), ("help", 0), ("check-input", 0), ("check-input", 2)]).any(|(s, (cmd, exit))| s["command"] != cmd || s["exit"] != exit))
    {
        return false;
    }
    let flow = &steps[start..];
    flow.len() == FLOW.len()
        && flow.iter().zip(FLOW.iter().copied()).all(|(s, (cmd, exit))| s["command"] == cmd && (exit < 0 || s["exit"] == exit))
        && flow[26]["outcome"] == "staleImage"
        && flow[27]["digest"] == v["review"]["digest"]
        && digest(&v["review"]["image"])
        && v["review"]["file"] == v["review"]["digest"]
        && v["review"]["revision"].as_str().is_some_and(|s| !s.is_empty())
        && v["review"]["revision"] == v["drawing"]["revision"]
        && flow[2]["outcome"] == "typeError"
        && flow[2]["digest"] == a["initial"]
        && flow[4]["digest"] == a["displayed"]
        && steps.iter().all(|s| match s["command"].as_str() {
            Some("interrupt") => s["signal"] == "SIGTERM" || s["exit"].as_i64().is_some_and(|n| n != 0),
            Some("discard") => s["exit"] == 6 && s["signal"].is_null(),
            Some(_) => s["exit"].is_number() && s["exit"] == s["expected"] && digest(&s["digest"]),
            None => false,
        })
}

#[test]
fn installation_requires_the_full_ordered_history() {
    let a = "a".repeat(64);
    let b = "b".repeat(64);
    let v = json!({"fromVersion":"0.1.0","toVersion":"0.1.1","previous":a,"candidate":b,"reinstalled":true,"replay":a,"studio":{"pages":2,"digest":b}});
    let mut steps: Vec<_> = ["Install", "Verify", "Preview", "Verify", "Install", "Verify", "Rollback", "Verify", "Install", "Verify"]
        .iter()
        .enumerate()
        .map(|(i, action)| json!({"action":action,"id":if matches!(i,0|1|3|6|7){&a}else{&b}}))
        .collect();
    assert!(installed(&v, &steps, &b));
    let mut same = v.clone();
    same["fromVersion"] = same["toVersion"].clone();
    assert!(!installed(&same, &steps, &b));
    for i in 0..steps.len() {
        let mut bad = steps.clone();
        bad.remove(i);
        assert!(!installed(&v, &bad, &b));
    }
    steps.swap(6, 8);
    assert!(!installed(&v, &steps, &b));
}

fn summary(input: &str, candidate: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(input).map_err(|_| "invalid replay")?;
    let (kind, n) = if v["mode"] == "offlineReplay" && v["version"] == 1 && v["candidate"] == candidate {
        let commands = v["commands"].as_array().ok_or("missing commands")?;
        if !commands.iter().any(|r| r["exit"] == 0 && r["revision"].is_string()) || !commands.iter().any(|r| r["exit"] == 4) {
            return Err("incomplete CLI transcript".into());
        }
        ("cli", commands.len())
    } else if v["kind"] == "scriptedReplay" && v["format"] == 1 && v["status"] == "passed" {
        let steps = v["steps"].as_array().ok_or("missing replay steps")?;
        if sdk(&v, steps, candidate) {
            ("sdk", steps.len())
        } else if installed(&v, steps, candidate) {
            ("installation", steps.len())
        } else {
            return Err("stale or incomplete replay".into());
        }
    } else {
        return Err("unrecognised replay".into());
    };
    if v["release"] != "open" || n == 0 {
        return Err("invalid replay scope".into());
    }
    Ok(json!({"kind":kind,"steps":n,"sha256":format!("{:x}",Sha256::digest(input)),"reviewCredit":false}))
}

#[test]
fn caller_output_is_only_diagnostic() {
    let mut example = json!({"version":1,"mode":"offlineReplay","candidate":"build","release":"open","commands":[{"exit":0,"revision":"new"},{"exit":4}]});
    assert_eq!(summary(&example.to_string(), "build").unwrap()["reviewCredit"], false);
    assert!(summary(&example.to_string(), "other").is_err());
    example["commands"][1]["exit"] = json!(0);
    assert!(summary(&example.to_string(), "build").is_err());
}
