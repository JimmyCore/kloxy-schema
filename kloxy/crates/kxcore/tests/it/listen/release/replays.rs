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
                out.push(summary(input, candidate)?);
            } else {
                for record in records {
                    out.push(summary(record, candidate)?);
                }
            }
        }
    }
    Ok(out)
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
        if v["package"] == candidate
            && v["attempt"]["mode"] == "offlineReplay"
            && v["revision"].is_string()
            && ["interrupt", "discard", "init", "render"].iter().all(|op| steps.iter().any(|s| s["command"] == *op))
            && steps.iter().all(|s| match s["command"].as_str() {
                Some("interrupt") => s["signal"] == "SIGTERM" || s["exit"].as_i64().is_some_and(|n| n != 0),
                Some("discard") => s["exit"] == 6 && s["signal"].is_null(),
                Some(_) => s["exit"].is_number() && s["exit"] == s["expected"] && s["digest"].as_str().is_some_and(|d| d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())),
                None => false,
            })
        {
            ("sdk", steps.len())
        } else if v["candidate"] == candidate && v["reinstalled"] == true && v["studio"]["pages"].as_u64().is_some_and(|n| n > 1) && steps.iter().any(|s| s["action"] == "Rollback") {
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
