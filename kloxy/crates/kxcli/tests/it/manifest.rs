//! Drive the copied application with an authored two-module job and no developer tools.
use serde_json::{json, Value};
use std::{fs, process::Command};

use super::fixture::saved_tree;

#[test]
fn manifest_repairs_one_sdk_typo_and_publishes_only_a_verified_draft() {
    let temp = kxtest::Temp::new("module-job");
    let root = temp.join("Schule Zürich");
    fs::create_dir(&root).unwrap();
    // Keep the installed binary outside the disposable authoring tree.
    let exe = temp.join("kloxy-cli.exe");
    fs::copy(env!("CARGO_BIN_EXE_kloxy-cli"), &exe).unwrap();
    let log = super::transcript::Transcript::default();
    let run = |args: &[&str], exit: i32| {
        let value = super::fixture::request(Command::new(&exe).current_dir(&root).env("PATH", ""), args, Value::Null, exit);
        log.record(args, exit, &value);
        value
    };
    let (profile, brief) = super::fixture::heating(100);
    fs::write(root.join("input.json"), json!({"version":1,"profile":profile,"brief":brief}).to_string()).unwrap();
    let manifest = root.join("plant.job.json");
    let mut spec = json!({"version":1,"entry":"main.ts","files":["main.ts","pump.ts"],"profile":"Kloxy-CH","inputs":"input.json","repair":false});
    let entry = r#"import { pump } from "./pump";
export function main(kx: HeatingApi) {
  const source = kx.inputs.require("heating",{version:"1"});
  const group = kx.plant.Ensure({key:"heating/main",label:"H01",type:"mixedHeating",source});
  const equipment = pump(group,source);
  const changes = kx.context.query({op:"impact"});
  if (!changes.staged || changes.affected === null) throw new Error("unstaged");
  return equipment;
}"#;
    let helper = r#"export function pump(group: ReturnType<HeatingApi["plant"]["ensure"]>,source: EnsurePlantInput["source"]) {
  const equipment = group.assembly({key:"circulation",connection:"wired",power:{state:"unknown"},source});
  if (!equipment.plan.staged) throw new Error("assembly missing");
  return equipment;
}"#;
    let main = root.join("main.ts");
    let file = root.join("pump.ts");
    fs::write(&main, entry).unwrap();
    fs::write(&file, helper).unwrap();
    fs::write(&manifest, spec.to_string()).unwrap();
    let check = ["check", "--manifest", "plant.job.json"];
    let draft = ["run", "--manifest", "plant.job.json", "--draft"];
    let target = root.join("plant.job.draft");
    assert!(run(&check, 2)["message"].as_str().unwrap().contains("TS2551"));
    spec["repair"] = true.into();
    fs::write(&manifest, spec.to_string()).unwrap();
    let checked = run(&check, 0);
    assert_eq!(checked["repairs"][0]["to"], "ensure");
    for (prefix, reason) in [(r#"import "./main";"#, "cycle"), (r#"import "./missing";"#, "undeclared"), (r#"import "fs";"#, "unsupported"), (r#"const load=()=>import("./main");"#, "unsupported")] {
        fs::write(&file, format!("{prefix}\n{helper}")).unwrap();
        let diagnostic = run(&draft, 2);
        let message = diagnostic["message"].as_str().unwrap();
        assert!(message.contains(reason) && message.contains("pump.ts:1"), "{message}");
        assert!(!target.exists());
    }
    fs::write(&main, entry.replace("Ensure", "ensure")).unwrap();
    fs::write(&file, helper.replace(r#"state:"unknown""#, r#"state:"known",value:20,unit:"V""#)).unwrap();
    assert!(run(&draft, 2)["message"].as_str().unwrap().contains("pump.ts"));
    fs::write(&file, helper.replace("circulation", "wrong")).unwrap();
    assert_eq!(run(&draft, 5)["code"], "previewFailed");
    assert!(!target.exists());
    fs::write(&main, entry).unwrap();
    fs::write(&file, helper).unwrap();
    let preview = run(&["run", "--manifest", "plant.job.json", "--preview"], 0);
    assert!(!target.exists());
    let guarded = ["run", "--manifest", "plant.job.json", "--draft", "--expect", preview["previewId"].as_str().unwrap()];
    fs::write(&file, format!("{helper}\n// changed")).unwrap();
    assert_eq!(run(&guarded, 4)["code"], "stalePreview");
    assert!(!target.exists());
    fs::write(&file, helper).unwrap();
    use super::approval::{approve, review};
    let before = || {
        let mut names: Vec<_> = fs::read_dir(&root).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        names
    };
    let initial = before();
    for reply in [None, Some(json!({"action":"discard"}))] {
        assert_eq!(review(&log, &exe, &root, None, 6, |_| reply)["code"], "cancelled");
        assert_eq!(before(), initial);
    }
    assert_eq!(review(&log, &exe, &root, None, 4, |_| Some(json!({"action":"apply","previewId":"other"})))["code"], "stalePreview");
    assert_eq!(
        review(&log, &exe, &root, None, 4, |p| {
            fs::write(&file, format!("{helper}\n// stale")).unwrap();
            approve(p)
        })["code"],
        "draftChanged"
    );
    fs::write(&file, helper).unwrap();
    assert_eq!(before(), initial);
    let saved = review(&log, &exe, &root, None, 0, approve);
    assert_eq!(saved["previewId"], preview["previewId"]);
    assert_eq!(saved["repairs"], checked["repairs"]);
    assert_eq!(saved["affected"], preview["affected"]);
    assert_eq!(saved["calls"], 4);
    assert_eq!(saved["pump"]["pump"], "H01.PU001");
    assert_eq!(fs::read_to_string(&main).unwrap(), entry);
    let resume = |base: &Value, exit| run(&["resume", "--job", "plant.job.draft", "--revision", base.as_str().unwrap()], exit);
    assert_eq!(resume(&preview["base"], 4)["code"], "draftChanged");
    let restore = |base: &Value, target: &str, exit| run(&["restore", "--job", "plant.job.draft", "--revision", base.as_str().unwrap(), "--copy", target], exit);
    assert_eq!(restore(&preview["base"], "Recovery", 4)["code"], "draftChanged");
    assert_eq!(restore(&saved["revision"], "plant.job.draft/nested", 4)["code"], "restoreFailed");
    let recovered = restore(&saved["revision"], "Recovery", 0);
    assert_ne!(recovered["revision"], saved["revision"]);
    assert_eq!(restore(&saved["revision"], "Recovery", 4)["code"], "targetExists");
    let cold_copy = run(&["resume", "--job", "Recovery", "--revision", recovered["revision"].as_str().unwrap()], 0);
    assert_eq!(fs::read(root.join("Recovery/Project.kxp")).unwrap(), fs::read(target.join("Project.kxp")).unwrap());
    let resumed = resume(&saved["revision"], 0);
    assert_eq!(cold_copy["items"], resumed["items"]);
    assert_eq!(resumed["executed"], false);
    assert_eq!(resumed["revision"], saved["revision"]);
    let cold = run(&["inspect", "--job", "plant.job.draft", "--scope", "project"], 0);
    assert_eq!(cold["revision"], saved["revision"]);
    assert_eq!(run(&draft, 4)["code"], "targetExists");
    spec.as_object_mut().unwrap().remove("inputs");
    fs::write(&manifest, spec.to_string()).unwrap();
    let update = ["run", "--manifest", "plant.job.json", "--job", "plant.job.draft", "--draft"];
    for name in ["original.ewf", "original.ewf.bak", "Project.kxs/local.cache"] {
        fs::write(target.join(name), b"unrelated").unwrap();
    }
    let snapshot = saved_tree(&target);
    assert_eq!(review(&log, &exe, &root, Some("plant.job.draft"), 6, |_| None)["code"], "cancelled");
    assert_eq!(saved_tree(&target), snapshot);
    assert_eq!(resume(&saved["revision"], 0)["revision"], saved["revision"]);
    let repeated = run(&update, 0);
    assert_eq!(repeated["affected"], json!([]));
    assert_eq!(repeated["revision"], saved["revision"]);
    let bytes = saved_tree(&target);
    fs::write(&file, helper.replace("circulation", "foreign")).unwrap();
    run(&update, 5);
    assert_eq!(bytes, saved_tree(&target));
    let alias = root.join("alias.ts");
    fs::hard_link(&file, &alias).unwrap();
    spec["files"][1] = "alias.ts".into();
    fs::write(&manifest, spec.to_string()).unwrap();
    assert_eq!(run(&check, 2)["code"], "invalidManifest");
    assert_eq!(saved_tree(&target), bytes);
    spec["files"][1] = "../pump.ts".into();
    fs::write(&manifest, spec.to_string()).unwrap();
    assert_eq!(run(&check, 2)["code"], "invalidManifest");

    let delivery = temp.join("Übergabe");
    run(&["copy", "plant.job.draft/Project.kxp", "--job", delivery.to_str().unwrap()], 0);
    super::native::handoff(&target, &delivery);
    let offline = temp.join("Offline");
    fs::create_dir(&offline).unwrap();
    let fresh = offline.join("kloxy-cli.exe");
    fs::copy(env!("CARGO_BIN_EXE_kloxy-cli"), &fresh).unwrap();
    let project = delivery.join("Project.kxp");
    let args = ["native", "info", project.to_str().unwrap()];
    let opened = super::fixture::request(Command::new(fresh).current_dir(&offline).env("PATH", "").env("APPDATA", &offline), &args, Value::Null, 0);
    assert_eq!(opened["drawings"].as_array().unwrap().len(), 1);
    assert_eq!(opened["changed"], false);
    log.record(&args, 0, &opened);
    log.finish("manifest");
}

#[test]
fn authored_heating_drawings_require_explicit_inputs_and_review() {
    for first in [100, 500] {
        check_drawings(first);
    }
}
fn check_drawings(first: i64) {
    let root = kxtest::Temp::new("draw-heating");
    let run = |args: &[&str], code: i32| super::fixture::cli(root.path(), args, Value::Null, code);
    let (profile, mut brief) = super::fixture::heating(first);
    let spec = json!({"version":1,"entry":"main.ts","files":["main.ts"],"profile":"Kloxy-CH","inputs":"input.json"});
    fs::write(root.join("draft.json"), spec.to_string()).unwrap();
    let script = r#"export function main(kx: HeatingApi){
 const source=kx.inputs.require("heating",{version:"1"});
 const group=kx.plant.ensure({key:"heating/main",label:"H01",type:"mixedHeating",source});
 group.assembly({key:"circulation",connection:"wired",power:{state:"unknown"},source});
 return kx.drawMixed({title:"Nord",feedback:"independentContact",input:"E0"});
}"#;
    let entry = root.join("main.ts");
    let inputs = root.join("input.json");
    fs::write(&entry, script).unwrap();
    fs::write(&inputs, json!({"version":1,"profile":profile,"brief":brief}).to_string()).unwrap();
    let preview = ["run", "--manifest", "draft.json", "--preview"];
    let incomplete = run(&preview, 0);
    assert_eq!(incomplete["drawing"]["ready"], false);
    assert!(incomplete["drawing"]["missing"].as_array().unwrap().contains(&json!("H01.PU001.power")));
    assert!(!root.join("draft.draft").exists());
    assert_eq!(run(&["run", "--manifest", "draft.json", "--draft"], 5)["code"], "drawingIncomplete");
    let rows = brief["rows"].as_array_mut().unwrap();
    rows[2]["key"] = "actuation".into();
    rows[2]["value"] = "2-10V".into();
    rows[4]["key"] = "communication".into();
    rows[4]["value"] = "wired".into();
    rows.push(json!({"id":"H01.PU001","key":"power","value":450,"unit":"W","input":"data_sheet","document":"Synthetic","version":"1","location":"1","author":"Fixture"}));
    fs::write(&inputs, json!({"version":1,"profile":profile,"brief":brief}).to_string()).unwrap();
    let complete = script.replace("state:\"unknown\"", "state:\"known\",unit:\"W\",value:450");
    fs::write(&entry, &complete).unwrap();
    let expected_page = first + 1;
    let first = run(&preview, 0);
    assert_eq!(first["drawing"]["ready"], true, "{first}");
    assert_eq!(run(&["run", "--manifest", "draft.json", "--draft"], 4)["code"], "previewRequired");
    assert!(!root.join("draft.draft").exists());
    let publish = ["run", "--manifest", "draft.json", "--draft", "--expect", first["previewId"].as_str().unwrap()];
    fs::write(&entry, complete.replace("Nord", "Sued")).unwrap();
    assert_eq!(run(&publish, 4)["code"], "stalePreview");
    assert!(!root.join("draft.draft").exists());
    fs::write(&entry, &complete).unwrap();
    let result = run(&publish, 0);
    assert_eq!(result["drawing"], first["drawing"]);
    assert_eq!(run(&publish, 4)["code"], "targetExists");
    assert_eq!(result["drawing"]["verified"], false);
    assert_eq!(result["drawing"]["input"]["point"], "H01.PU001.R01");
    assert_eq!(result["drawing"]["sheets"]["principle"], expected_page);
    assert_ne!(result["drawing"]["devices"][0]["pins"]["R"], result["drawing"]["devices"][0]["pins"]["S"]);
    let copied = run(&["copy", "draft.draft/Project.kxp", "--job", "delivery"], 0);
    let file = copied["project"].as_str().unwrap();
    assert_eq!(run(&["open", file], 0)["drawings"].as_array().unwrap().len(), 1);
}

#[test]
fn studio_save_while_cli_awaits_approval_preserves_the_drawing() {
    use super::approval::{approve, review};
    let temp = kxtest::Temp::new("concurrent-review");
    let root = temp.path();
    let exe = std::path::Path::new(env!("CARGO_BIN_EXE_kloxy-cli"));
    let log = super::transcript::Transcript::default();
    let (profile, brief) = super::fixture::heating(100);
    let init = json!({"version":1,"profile":profile,"brief":brief});
    super::fixture::cli(root, &["init", "Concurrent", "--profile", "Kloxy-CH"], init, 0);
    let spec = json!({"version":1,"entry":"main.ts","files":["main.ts"],"profile":"Kloxy-CH"});
    fs::write(root.join("plant.job.json"), spec.to_string()).unwrap();
    let body = kxcore::ai::worker::heating::EXAMPLE;
    fs::write(root.join("main.ts"), format!("export function main(kx: HeatingApi) {{\n{body}\n}}")).unwrap();
    // The approval pipe is the barrier: the CLI has finished its preview and
    // cannot commit until Studio has saved and the caller replies.
    let concurrent = root.join("Concurrent");
    let mut edited = None;
    let conflict = review(&log, exe, root, Some("Concurrent"), 4, |p| {
        let _settings = kxcore::settings::SettingsHere::enter();
        let mut studio = kxcore::Workspace::open(&concurrent.join("Project.kxs"));
        super::native::manual_edit(&mut studio);
        drop(studio);
        edited = Some(saved_tree(&concurrent));
        approve(p)
    });
    assert_eq!(conflict["code"], "draftChanged");
    assert_eq!(saved_tree(&concurrent), edited.unwrap());
}
