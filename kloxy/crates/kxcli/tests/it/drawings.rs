//! Author fresh drawings through the public project API.
use serde_json::{json, Value};
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub(super) fn cli(root: &Path, args: &[&str], input: Value, status: i32) -> Value {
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
            ("heating", include_str!("../../../kxcore/tests/it/ki/public_planning/heating.json"), 6),
            ("cooling", include_str!("../../../kxcore/src/plant/jobs/starter/cooling.json"), 3),
            ("ventilation", include_str!("../../../kxcore/src/plant/jobs/starter/ventilation.json"), 9),
            ("rooms", include_str!("../../../kxcore/src/plant/jobs/starter/rooms.json"), 1),
            ("combined", include_str!("../../../kxcore/src/plant/jobs/starter/combined.json"), 7),
        ] {
            let actions = proposals(raw);
            let title = format!("West {first}");
            let labels = if family == "heating" { json!([{"key":"H01.PU001","point":"H01.PU001.R01","port":"R","text":"Pumpe in Betrieb"}]) } else { json!([]) };
            let script = format!("kx.plant.propose({}); return kx.plant.draw(kx.project.info().drawings[0]!.id,'{family}','{title}',{labels});", json!(actions));
            let preview = ["native", "run", &path, "--revision", base, "--preview"];
            if first == 100 {
                if family == "heating" {
                    run(&preview, json!(script.replace("\"port\":\"R\"", "\"port\":\"S\"")), 5);

                    let incompatible = script.replace(&format!(",{labels});"), &format!(",{labels},[{{kind:'running',command:'H01.PU001.S01',feedback:'H01.PU001.S01'}}]);"));
                    assert_ne!(script, incompatible);
                    run(&preview, json!(incompatible), 5);
                    let guard = "kx.plant.advice({key:'H01',targets:['principle'],required:['pump','pump']});kx.plant.advice({key:'H01',targets:['principle']});";
                    let denied = script.replace("return kx.plant.draw", &format!("{guard}return kx.plant.draw"));
                    run(&preview, json!(denied), 5);
                    let batch = json!({"version":1,"operations":[{"op":"plan","actions":actions},{"op":"advice","request":{"targets":["principle"],"key":"H01","incomplete":true}},{"op":"draw","family":"heating","drawing":info["drawings"][0]["id"],"title":title}]});
                    run(&["native", "batch", &path, "--revision", base, "--preview"], batch, 5);
                    let partial = run(&preview, json!("return kx.plant.assess('heating');"), 0);
                    assert_eq!(partial["value"]["eligible"], false);
                }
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
            let review = &first_view["project"]["drawingReview"];
            assert_eq!(review["status"], "partial", "{family} {review}");
            assert_eq!(review["engineeringRelease"], false);
            assert!(!review["pending"].as_array().unwrap().is_empty());
            assert_eq!(review["faults"], json!([]));
            for field in ["physical.paths", "print.warnings", "handover.points"] {
                assert!(review["observed"].as_array().unwrap().iter().any(|c| c["field"] == field));
            }
            assert_eq!(drawing["title"], title);
            let groups = drawing["groups"].as_array().unwrap();
            assert_eq!(groups[0]["principle"], first + 1);
            assert_eq!(groups.iter().map(|g| g["points"].as_array().unwrap().len()).sum::<usize>(), count);
            let copy = format!("delivery-{family}-{first}");
            let published = run(&["native", "run", &path, "--revision", base, "--copy", &copy, "--expect", first_view["previewId"].as_str().unwrap()], json!(script), 0);
            assert_eq!(published["value"], *drawing);
            let saved = published["file"].as_str().unwrap();
            let preset = match family {
                "heating" => "h01",
                "rooms" => "r01",
                "ventilation" => "l01",
                "cooling" => "k01",
                _ => "combined",
            };
            let profile = if first == 100 { "ch" } else { "compact" };
            let mut workspace = kxcore::Workspace::open(&root.join(&copy).join("Project.kxs"));
            if preset == "h01" {
                let feedback = kxcore::ai::evidence::heating::review(&mut workspace, &format!("h01-{profile}")).unwrap();
                assert!(feedback.verified);
                assert!(workspace.doc.project.as_ref().unwrap().project.objects().data_points.iter().any(|(_, p)| p.text == "Pumpe in Betrieb"));
                assert_eq!(groups[0]["devices"][0]["tag"], "PU001");
                assert!(groups[0]["devices"][0]["pins"]["R"].is_number());
            } else {
                let checked = kxcore::ai::evidence::training::review(&mut workspace, &format!("{preset}-{profile}")).unwrap();
                assert_eq!(checked.paths.len(), count);
                assert!(!checked.issued);
            }
            drop(workspace);
            let current = run(&["native", "info", saved], Value::Null, 0);
            let revision = current["revision"].as_str().unwrap();
            let report = run(&["native", "verify", saved, "--revision", revision, "--preset", &format!("{preset}-{profile}")], Value::Null, 5);
            assert_eq!(report["revision"], revision);
            assert_eq!(report["functions"].as_array().unwrap().len(), groups.len());
            assert_eq!(report["protocols"].as_array().unwrap().len(), groups.len());
            assert_eq!(report["engineeringRelease"], false);
            assert_eq!(report["status"], "blocked");
            for check in report["checks"].as_array().unwrap() {
                assert_eq!(check["revision"], revision);
                match check["field"].as_str().unwrap() {
                    "print.warnings" => assert!(check["observed"].is_array()),
                    "article.variant" | "function.evidence" | "normative.clause" => {
                        assert_eq!(check["status"], "unverified");
                        let request = &check["requiredEvidence"];
                        match check["field"].as_str().unwrap() {
                            "article.variant" => {
                                assert_eq!(request["kind"], "catalogue");
                                assert!(request["points"].as_array().unwrap().iter().all(|point| point.as_str().unwrap().starts_with(request["device"].as_str().unwrap())));
                            }
                            "normative.clause" => assert_eq!(request["kind"], "independentClause"),
                            _ if check["object"] == "operatingModes" => assert_eq!(request["tests"].as_array().unwrap().len(), groups.len()),
                            _ => assert!(request["kind"].is_string()),
                        }
                    }
                    _ => assert_eq!(check["status"], "verified", "{family} {check}"),
                }
            }
            let overview = run(&["native", "query", saved, "--scope", "project", "--revision", revision], json!({"op":"overview"}), 0);
            assert!(!overview["items"].as_array().unwrap().is_empty());
            let repeat = run(&["native", "run", saved, "--revision", revision, "--preview"], json!(script), 0);
            assert_eq!(repeat["value"], *drawing);
            assert_eq!(repeat["project"]["drawingReview"], *review);
            assert_eq!(repeat["project"]["changed"], false);
            assert_eq!(repeat["project"]["undo"], 0);
            let again = format!("return kx.plant.draw(kx.project.info().drawings[0]!.id,'{family}','Overwrite');");
            run(&["native", "run", saved, "--revision", revision, "--preview"], json!(again), 5);
            if first == 100 && family == "heating" {
                for echo in [false, true] {
                    damaged_copy(root, saved, &script, groups[0]["field"].as_i64().unwrap(), echo);
                }
                regenerate(root, &copy, saved, &script, groups[0]["field"].as_i64().unwrap());
            }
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

/// Real CLI processes, a Studio move, a discarded proposal and one recoverable publication.
fn regenerate(root: &Path, copy: &str, saved: &str, script: &str, field: i64) {
    use kxmodel::edit::{Edit, Wires};
    let drawing = root.join(copy).join("Project.kxs");
    let mut editor = kxcore::Workspace::open(&drawing);
    let model = editor.doc.model(field).unwrap();
    let terminal = model.devices.iter().find(|d| d.class == kxmodel::Class::Terminal && d.tag().ends_with("X1")).unwrap();
    let ids = terminal.members.clone();
    let id = terminal.id;
    let at = terminal.at;
    editor.doc.edit(field, |book| kxsdk::api::ops::apply(book, field, |sheet| Edit::Move { sheet, ids: ids.clone(), by: [0., 10.], wires: Wires::Follow })).unwrap();
    editor.save().unwrap();
    drop(editor);
    let info = |file| cli(root, &["native", "info", file], Value::Null, 0);
    let current = info(saved);
    let revision = current["revision"].as_str().unwrap();
    let changed = script.replace("Pumpe in Betrieb", "Laufmeldung West");
    let preview = ["native", "run", saved, "--revision", revision, "--preview-archive"];
    let proposed = cli(root, &preview, json!(changed), 0);
    assert_eq!(proposed["value"]["regeneration"]["drawingPreserved"], true);
    assert_eq!(proposed["value"]["regeneration"]["changes"][0]["base"], "Pumpe in Betrieb");
    assert_eq!(info(saved), current);
    let undo = changed.replace("return kx.plant.draw", "kx.plant.draw") + "return kx.project.undo();";
    assert_eq!(cli(root, &preview, json!(undo), 0)["value"]["changed"], false);
    let redo = undo.replace("return kx.project.undo();", "kx.project.undo();return kx.project.redo();");
    assert_eq!(cli(root, &preview, json!(redo), 0)["value"]["changed"], true);
    let fresh = cli(root, &preview, json!(changed), 0);
    let publish = ["native", "run", saved, "--revision", revision, "--archive", "Revised", "--expect", fresh["previewId"].as_str().unwrap()];
    cli(root, &publish, json!(script), 4);
    let applied = cli(root, &publish, json!(changed), 0);
    cli(root, &publish, json!(changed), 4);
    let file = applied["file"].as_str().unwrap();
    let reopened = kxcore::Workspace::open(&root.join("Revised/Project.kxs"));
    let after = reopened.doc.model(field).unwrap();
    let moved = after.devices.iter().find(|d| d.id == id).unwrap();
    assert_eq!(moved.at, [at[0], at[1] + 10.]);
    assert!(reopened.doc.project.as_ref().unwrap().project.objects().data_points.iter().any(|(_, p)| p.text == "Laufmeldung West"));
    drop(reopened);
    let cold = info(file);
    let again = cli(root, &["native", "run", file, "--revision", cold["revision"].as_str().unwrap(), "--preview"], json!(changed), 0);
    assert_eq!(again["project"]["changed"], false);
    let history = cli(root, &["native", "history", file], Value::Null, 0);
    assert_eq!(history["revisions"].as_array().unwrap().len(), 2);
    let recovered = cli(root, &["native", "restore", file, history["revisions"][0].as_str().unwrap(), "--copy", "Recovered"], Value::Null, 0);
    assert_eq!(info(recovered["file"].as_str().unwrap()), current);

    // Simulate a second author editing just the native point, leaving its generated origin intact.
    let before = std::fs::read_to_string(file).unwrap();
    let manual = before.replace(r#""text": "Laufmeldung West""#, r#""text": "Handeintrag""#);
    assert_ne!(manual, before);
    std::fs::write(file, &manual).unwrap();
    let updated = info(file);
    let check = ["native", "run", file, "--revision", updated["revision"].as_str().unwrap(), "--preview"];
    let protected = cli(root, &check, json!(changed), 0);
    assert_eq!(protected["value"]["regeneration"]["changes"][0]["protected"], true);
    assert_eq!(protected["project"]["changed"], false);
    cli(root, &check, json!(script), 5);
    assert_eq!(std::fs::read_to_string(file).unwrap(), manual);
    let mut edited = kxcore::Workspace::open(&root.join("Revised/Project.kxs"));
    edited.doc.edit(field, |book| kxsdk::api::ops::apply(book, field, |sheet| Edit::Delete { sheet, ids: ids.clone() })).unwrap();
    edited.save().unwrap();
    drop(edited);
    let deleted = info(file);
    assert_ne!(deleted["revision"], updated["revision"]);
    cli(root, &["native", "run", file, "--revision", deleted["revision"].as_str().unwrap(), "--preview"], json!(changed), 5);
    assert_eq!(info(file), deleted);
    assert_eq!(info(saved), current);
}

/// Inject each fault into a different saved copy. A script cannot hide host findings with its return value.
fn damaged_copy(root: &Path, saved: &str, script: &str, field: i64, echo: bool) {
    use kxmodel::edit::Edit;
    let folder = if echo { "Echo" } else { "Clipping" };
    let draft = kxcore::jobs::ProjectDraft::open(&root.join(saved)).unwrap();
    let file = draft.publish(&root.join(folder)).unwrap();
    let path = file.to_str().unwrap();
    let mut w = kxcore::Workspace::open(&root.join(folder).join("Project.kxs"));
    let model = w.doc.model(field).unwrap();
    if echo {
        let device = model.devices.iter().find(|d| d.tag().trim_start_matches('-') == "PU001").unwrap();
        let pin = |key: &str| device.pins.iter().find(|p| p.name == key).unwrap().at;
        let (from, to) = (pin("S"), pin("R"));
        w.doc.edit(field, |book| kxsdk::api::ops::apply(book, field, |sheet| Edit::AddWire { sheet, from, to, stroke: None })).unwrap();
    } else {
        let [x, y, width, height] = model.header.paper;
        w.doc
            .edit(field, |book| kxsdk::api::ops::apply(book, field, |sheet| Edit::AddText { sheet, at: [x + width - 1., y + height / 2.], text: "Abgeschnittene Beschriftung".into(), size: 12. }))
            .unwrap();
    }
    w.save().unwrap();
    drop(w);
    let before = cli(root, &["native", "info", path], Value::Null, 0);
    let revision = before["revision"].as_str().unwrap();
    let body = json!(script.replace("return kx.plant.draw", "kx.plant.draw") + "return true;");
    let preview = cli(root, &["native", "run", path, "--revision", revision, "--preview"], body.clone(), 0);
    assert_eq!(preview["value"], true);
    let review = &preview["project"]["drawingReview"];
    assert_eq!(review["status"], "blocked", "{review}");
    let expected = if echo { "physical.paths" } else { "print.warnings" };
    assert!(review["faults"].as_array().unwrap().iter().any(|f| f["check"]["field"] == expected), "{review}");
    if !echo {
        assert!(review["faults"].to_string().contains("beschnitten"));
    }
    cli(root, &["native", "run", path, "--revision", revision, "--copy", "Rejected", "--expect", preview["previewId"].as_str().unwrap()], body, 4);
    assert!(!root.join("Rejected").exists());
    assert_eq!(cli(root, &["native", "info", path], Value::Null, 0), before);
}
