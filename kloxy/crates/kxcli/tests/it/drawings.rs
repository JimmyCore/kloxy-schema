//! Author fresh drawings through the public project API.
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn cli(root: &Path, args: &[&str], input: Value, status: i32) -> Value {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kloxy-cli")).current_dir(root).args(args).arg("--json").stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    if !input.is_null() {
        child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
    }
    let out = child.wait_with_output().unwrap();
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(out.status.code(), Some(status), "{args:?}: {result}");
    result
}

fn proposals(raw: &str) -> Vec<Value> {
    let brief: Value = serde_json::from_str(raw).unwrap();
    let mut actions = vec![];
    for row in brief["rows"].as_array().unwrap() {
        let source = json!({"document":row["document"],"author":row["author"],"location":row["location"],"version":row["version"]});
        let id = &row["id"];
        if row["kind"].is_string() {
            let mut add = json!({"op":"add","id":id,"name":row["name"],"kind":row["kind"],"source":source});
            for k in ["parent", "quantity"] {
                if !row[k].is_null() {
                    add[k] = row[k].clone();
                }
            }
            actions.push(add);
        }
        let value = match row["kind"].as_str() {
            Some("damper" | "valve") => Some(("actuation", json!("2-10V"))),
            Some("sensor") => Some(("communication", json!("wired"))),
            _ => row["key"].as_str().map(|k| (k, row["value"].clone())),
        };
        if let Some((key, v)) = value {
            actions.push(json!({"op":"set","id":id,"key":key,"status":"proposed","evidence":{"value":v,"source":source}}));
        }
    }
    actions
}

#[test]
fn authored_families_reopen_under_both_profiles() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let temp = kxtest::Temp::new("authored-families");
    let root = temp.path();
    let run = |args: &[&str], value, status| cli(root, args, value, status);
    for first in [100, 500] {
        let mut profile: Value = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/company/Standard/standard.json")).unwrap();
        if first == 500 {
            profile["values"]["generation.sheet_structure"] = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/compact.json")).unwrap();
        }
        let brief: Value = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/heating.json")).unwrap();
        let blank = format!("base-{first}");
        run(&["init", &blank, "--profile", "Kloxy-CH"], json!({"version":1,"profile":profile,"brief":brief}), 0);
        let path = format!("{blank}/Project.kxp");
        let info = run(&["native", "info", &path], Value::Null, 0);
        let base = info["revision"].as_str().unwrap();
        for (family, raw, count) in [
            ("cooling", include_str!("../../../kxcore/src/plant/jobs/starter/cooling.json"), 3),
            ("ventilation", include_str!("../../../kxcore/src/plant/jobs/starter/ventilation.json"), 9),
            ("rooms", include_str!("../../../kxcore/src/plant/jobs/starter/rooms.json"), 1),
            ("combined", include_str!("../../../kxcore/src/plant/jobs/starter/combined.json"), 7),
        ] {
            let actions = proposals(raw);
            let title = format!("West {first}");
            let script = format!("kx.plant.propose({}); return kx.plant.draw(kx.project.info().drawings[0]!.id,'{family}','{title}');", json!(actions));
            let preview = ["native", "run", &path, "--revision", base, "--preview"];
            if first == 100 {
                let bad = match family {
                    "rooms" => script.replace("\"value\":false", "\"value\":true"),
                    "combined" => script.replace("\"bus\"", "\"wired\""),
                    "ventilation" => script.replace("L01.F02", "L01.F01"),
                    _ => script.replace("2-10V", "3-point"),
                };
                assert_ne!(script, bad);
                run(&preview, json!(bad), 5);
            }
            let first_view = run(&preview, json!(script), 0);
            let drawing = &first_view["value"];
            assert_eq!(drawing["title"], title);
            let groups = drawing["groups"].as_array().unwrap();
            assert_eq!(groups[0]["principle"], first + 1);
            assert_eq!(groups.iter().map(|g| g["points"].as_array().unwrap().len()).sum::<usize>(), count);
            let copy = format!("delivery-{family}-{first}");
            let published = run(&["native", "run", &path, "--revision", base, "--copy", &copy, "--expect", first_view["previewId"].as_str().unwrap()], json!(script), 0);
            assert_eq!(published["value"], *drawing);
            let saved = published["file"].as_str().unwrap();
            let preset = match family {
                "rooms" => "r01",
                "ventilation" => "l01",
                "cooling" => "k01",
                _ => "combined",
            };
            let profile = if first == 100 { "ch" } else { "compact" };
            let mut workspace = kxcore::Workspace::open(&root.join(&copy).join("Project.kxs"));
            let checked = kxcore::ai::evidence::training::review(&mut workspace, &format!("{preset}-{profile}")).unwrap();
            assert_eq!(checked.paths.len(), count);
            assert!(!checked.issued);
            drop(workspace);
            let current = run(&["native", "info", saved], Value::Null, 0);
            let revision = current["revision"].as_str().unwrap();
            let overview = run(&["native", "query", saved, "--scope", "project", "--revision", revision], json!({"op":"overview"}), 0);
            assert!(!overview["items"].as_array().unwrap().is_empty());
            let repeat = run(&["native", "run", saved, "--revision", revision, "--preview"], json!(script), 0);
            assert_eq!(repeat["value"], *drawing);
            assert_eq!(repeat["project"]["changed"], false);
            assert_eq!(repeat["project"]["undo"], 0);
            let again = format!("return kx.plant.draw(kx.project.info().drawings[0]!.id,'{family}','Overwrite');");
            run(&["native", "run", saved, "--revision", revision, "--preview"], json!(again), 5);
            if first == 100 && family == "cooling" {
                let target = "Unchanged";
                run(&["native", "run", saved, "--revision", revision, "--copy", target, "--expect", repeat["previewId"].as_str().unwrap()], json!(script), 0);
                assert_eq!(run(&["native", "info", "Unchanged/Project.kxp"], Value::Null, 0), current);
                let mut edited = kxcore::Workspace::open(&root.join(&copy).join("Project.kxs"));
                super::native::manual_edit(&mut edited);
                drop(edited);
                let modified = run(&["native", "info", saved], Value::Null, 0);
                assert_ne!(modified["revision"], current["revision"]);
                run(&["native", "run", saved, "--revision", modified["revision"].as_str().unwrap(), "--preview"], json!(script), 5);
                assert_eq!(run(&["native", "info", saved], Value::Null, 0), modified);
            }
            assert_eq!(run(&["native", "info", &path], Value::Null, 0), info);
        }
    }
}
