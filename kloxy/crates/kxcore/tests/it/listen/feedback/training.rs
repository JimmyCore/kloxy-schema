//! Keep native training checks separate from script-produced views and reviewed issues.
use kxcore::{ai::evidence::training, jobs::ProjectDraft, Workspace};
use kxdocs::revisions::issue::{list_evidence, verify_rows};
use serde_json::{json, Value};
use std::collections::BTreeSet;

const LISTS: [&str; 4] = ["datenpunkte", "klemmen", "kabel", "stueck"];

pub(super) fn collect(coverage: &Value) -> Value {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("native-training");
    let _company = kxcore::projdata::CompanyDirHere::enter(temp.path().join("Company"));
    let mut results = json!({});
    for &preset in training::PRESETS {
        drop(kxcore::jobs::open_training_copy(temp.path(), preset, preset).unwrap());
        let root = temp.path().join(preset);
        let target = temp.path().join(format!("delivery-{preset}"));
        let native = ProjectDraft::open(&root.join("Project.kxp")).unwrap();
        native.publish(&target).unwrap();
        assert_eq!(std::fs::read_dir(&target).unwrap().count(), 2);
        let before = crate::projekt::twin::snapshot(&target);
        let mut w = Workspace::open(&target.join("Project.kxs"));
        assert_eq!(&w.doc.project.as_ref().unwrap().project, native.project());
        let drawing = if preset.starts_with("h01-") { json!(kxcore::ai::evidence::heating::review(&mut w, preset).unwrap()) } else { json!(training::review(&mut w, preset).unwrap()) };
        let revision = drawing["revision"].as_str().unwrap();
        let mut independent = kxcore::ai::evidence::functions::inspect(&mut w, preset, revision).unwrap();
        if let Some(clauses) = super::super::release::clauses(coverage, &independent) {
            let checks = independent["checks"].as_array_mut().unwrap();
            let scope = checks.iter_mut().find(|row| row["field"] == "normative.clause").unwrap();
            assert_eq!(scope["status"], "unverified");
            scope.as_object_mut().unwrap().remove("requiredEvidence");
            scope["observed"] = json!("reviewed");
            scope["review"] = clauses;
            scope["severity"] = json!("info");
            scope["status"] = json!("verified");
            if checks.iter().all(|c| c["status"] == "verified") {
                independent["status"] = json!("completed");
                independent["verdict"] = json!("verified");
            }
        }
        // The combined air path crosses two different ports of the same register.
        if preset.starts_with("combined-") {
            let row = independent["checks"].as_array().unwrap().iter().find(|r| r["object"] == "L02.T01" && r["field"] == "principle.branch").unwrap();
            let v = &row["observed"];
            let sheet = w.doc.model(v["page"].as_i64().unwrap()).unwrap();
            let ports = kxsdk::api::principle::ports::points_of(&sheet);
            let owner = |name: &str| ports.iter().find(|(pin, _, _)| v[name] == pin.as_u32()).and_then(|(_, _, placement)| *placement).unwrap();
            let register = owner("peer");
            assert_eq!(register, owner("back"));
            assert!(sheet.placement(register).unwrap().master.is_none());
        }
        let mut lists = json!({});
        for kind in LISTS {
            let data = w.doc.table_data(kind).unwrap();
            let rows = list_evidence(revision, kind, &data).unwrap();
            let csv = kxdocs::lists::csv_text(&data);
            verify_rows(revision, kind, &rows, &csv).unwrap();
            lists[kind] = json!({"table":rows,"csv":csv});
        }
        drop(w);
        assert!(crate::projekt::twin::changed(&before, &crate::projekt::twin::snapshot(&target)).is_empty());
        results[preset] = json!({"drawing":drawing,"lists":lists,"independent":independent});
    }
    results
}

pub(super) fn consistent(samples: &Value) -> bool {
    let expected = [("h01", 6), ("l01", 9), ("k01", 3), ("r01", 1), ("combined", 7)];
    if samples.as_object().is_none_or(|m| m.len() != 2 * expected.len()) {
        return false;
    }
    for (family, n) in expected {
        let signals = match family {
            "l01" => "L01.KL001.Y01 L01.KL002.Y01 L01.KL003.Y01 L01.VE001.S01 L01.VE001.R01 L01.VE002.S01 L01.VE002.R01 L01.TF001.X01 L01.TF002.X01",
            "k01" => "K01.RV001.Y01 K01.TF001.X01 K01.TF002.X01",
            "r01" => "R01.CO001.X01",
            "combined" => "H02.PU001.R01 H02.PU001.S01 H02.RV001.Y01 H02.TF001.X01 L02.TF001.X01 L02.VE001.R01 L02.VE001.S01",
            "h01" => "H01.PU001.S01 H01.PU001.R01 H01.MV001.Y01 H01.MV001.X01 H01.TF001.X01 H01.TF002.X01",
            _ => return false,
        };
        for (layout, base) in [("ch", 100), ("compact", 500)] {
            let sample = &samples[format!("{family}-{layout}")];
            let view = &sample["drawing"];
            let Some(revision) = view["revision"].as_str().filter(|s| !s.is_empty()) else { return false };
            let independent = &sample["independent"];
            if independent["revision"] != revision
                || independent["records"] != *view
                || independent["issued"] != false
                || independent["engineeringRelease"] != false
                || !super::checks::complete(independent, family, layout, signals, revision)
            {
                return false;
            }
            let lists = &sample["lists"];
            if view["issued"] != false || view["records"]["rows"] != n || lists["datenpunkte"]["table"] != view["records"] || lists.as_object().is_none_or(|m| m.len() != LISTS.len()) {
                return false;
            }
            for kind in LISTS {
                let Some(csv) = lists[kind]["csv"].as_str() else { return false };
                if verify_rows(revision, kind, &lists[kind]["table"], csv).is_err() {
                    return false;
                }
            }
            if family == "h01" {
                if view["verified"] != true || view["principle"] != base + 1 || view["control"]["status"] != "verified" {
                    return false;
                }
                continue;
            }
            let Some(paths) = view["paths"].as_array().filter(|v| v.len() == n) else { return false };
            let mut keys = BTreeSet::new();
            let mut ids = BTreeSet::new();
            for row in paths {
                let Some(key) = row["key"].as_str() else { return false };
                let Some(id) = row["point"].as_str() else { return false };
                let section = if family == "combined" && key.starts_with("L02.") {
                    if layout == "ch" {
                        200
                    } else {
                        550
                    }
                } else {
                    base
                };
                let bus = key.starts_with("H02.PU001.");
                let assignment = if bus { "busOpen" } else { "channelOpen" };
                let pin = if bus { "BUS" } else { key.rsplit('.').next().and_then(|s| s.get(..1)).unwrap_or("") };
                let Some(device) = key.split('.').nth(1) else { return false };
                let contact = if device.starts_with("VE") && pin == "R" { 2 } else { 1 };
                if id.is_empty()
                    || !ids.insert(id)
                    || !keys.insert(key)
                    || row["assignment"] != assignment
                    || row["pin"] != pin
                    || row["endpoint"] != format!("A{device}{contact}")
                    || row["field"] != section + 2
                    || row["principle"] != section + 1
                {
                    return false;
                }
            }
            if keys != signals.split_whitespace().collect() {
                return false;
            }
        }
    }
    true
}

pub(super) fn mutations(samples: &Value) {
    let mut missing = samples.clone();
    let checks = missing["combined-ch"]["independent"]["checks"].as_array_mut().unwrap();
    let role = checks.iter_mut().find(|r| r["field"] == "article.variant" && r["object"] == "H02.T01").unwrap();
    role.as_object_mut().unwrap().remove("requiredEvidence");
    assert!(!consistent(&missing));
    for fault in ["remove", "duplicate", "status", "value", "source", "object", "expected"] {
        let mut altered = samples.clone();
        let rows = altered["h01-ch"]["independent"]["checks"].as_array_mut().unwrap();
        let i = rows.iter().position(|r| r["field"] == "print.warnings" && r["object"] == "102").unwrap();
        let clean = rows[i]["observed"] == json!([]);
        match fault {
            "remove" => {
                rows.remove(i);
            }
            "duplicate" => rows.push(rows[i].clone()),
            "status" => rows[i]["status"] = if clean { json!("failed") } else { json!("verified") },
            "value" => rows[i]["observed"] = if clean { json!(["false warning"]) } else { json!([]) },
            "object" => rows[i]["object"] = json!("101"),
            "source" => rows[i]["source"] = json!("manufacturer"),
            _ => rows[i]["expected"] = json!(["ignored"]),
        }
        assert!(!consistent(&altered), "{fault}");
    }
}
