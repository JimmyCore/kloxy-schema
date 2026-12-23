//! Only the parent holding the private input pipe may accept this proposal.
use serde_json::{json, Value};
use std::{
    io::{BufRead, BufReader, Write},
    path::Path,
    process::{Command, Stdio},
};

pub(super) fn review(log: &super::transcript::Transcript, exe: &Path, root: &Path, job: Option<&str>, exit: i32, decide: impl FnOnce(&Value) -> Option<Value>) -> Value {
    let mut cmd = Command::new(exe);
    cmd.current_dir(root).env("PATH", "").args(["run", "--manifest", "plant.job.json"]);
    if let Some(dir) = job {
        cmd.args(["--job", dir]);
    }
    let mut child = cmd.args(["--review", "--json"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let mut next = || serde_json::from_str::<Value>(&lines.next().unwrap().unwrap()).unwrap();
    let proposal = next();
    assert_eq!(proposal["status"], "awaitingApproval", "{proposal}");
    assert_eq!(proposal["preview"]["mode"], "preview");
    assert!(proposal["previewId"].is_string());
    let mut input = child.stdin.take().unwrap();
    if let Some(answer) = decide(&proposal) {
        writeln!(input, "{answer}").unwrap();
    }
    drop(input);
    let result = next();
    assert_eq!(child.wait().unwrap().code(), Some(exit), "{result}");
    assert!(lines.next().is_none());
    let mut args = vec!["run", "--manifest", "plant.job.json"];
    if let Some(dir) = job {
        args.extend(["--job", dir]);
    }
    args.push("--review");
    let mut entry = result.clone();
    entry["previewId"] = proposal["previewId"].clone();
    log.record(&args, exit, &entry);
    result
}
pub(super) fn approve(preview: &Value) -> Option<Value> {
    Some(json!({"action":"apply","previewId":preview["previewId"]}))
}
