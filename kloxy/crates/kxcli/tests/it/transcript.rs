//! Public fixture replay. Never persist input scripts, source documents or local paths.
use serde_json::{json, Value};
use std::{cell::RefCell, path::Path};

#[derive(Default)]
pub(super) struct Transcript(RefCell<Vec<Value>>);

impl Transcript {
    pub fn record(&self, args: &[&str], exit: i32, result: &Value) {
        let args: Vec<_> = args.iter().map(|s| if Path::new(s).is_absolute() { Path::new(s).file_name().unwrap().to_str().unwrap() } else { *s }).chain(["--json"]).collect();
        let mut row = json!({"args":args,"exit":exit});
        for field in ["code", "revision", "base", "status", "previewId", "affected", "verdict", "published"] {
            if let Some(value) = result.get(field) {
                row[field] = value.clone()
            }
        }
        if let Some(pump) = result.pointer("/pump/pump") {
            row["pump"] = pump.clone();
        }
        if let Some(drawings) = result["drawings"].as_array() {
            row["drawings"] = drawings.iter().map(|r| r["id"].clone()).collect();
        }
        self.0.borrow_mut().push(row);
    }
    pub fn finish(self, case: &str) {
        let rows = self.0.into_inner();
        assert!(rows.iter().any(|r| r["exit"] == 0 && r["revision"].is_string()));
        assert!(rows.iter().any(|r| r["exit"] == 4));
        let report = json!({"version":1,"case":case,"candidate":std::env::var("KLOXY_CANDIDATE").unwrap_or_else(|_|"local".into()),"mode":"offlineReplay","release":"open","commands":rows});
        println!("KLOXY_CLI {report}");
    }
}
