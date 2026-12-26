//! Exercise the copied executable without a source tree, a project, or a developer toolchain.
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn offline_contract_discovery_in_an_independent_process() {
    let root = kxtest::Temp::new("offline-contract");
    let folder = root.join("Schule Zürich");
    std::fs::create_dir(&folder).unwrap();
    let exe = folder.join(format!("kloxy-cli{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(env!("CARGO_BIN_EXE_kloxy-cli"), &exe).unwrap();
    let log = transcript::Transcript::default();
    let run = |args: &[&str], input: Value, exit: i32| {
        let mut child = Command::new(&exe).current_dir(&folder).env("PATH", "").args(args).arg("--json").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        if !input.is_null() {
            child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(exit), "{args:?} {out:?}");
        let value = serde_json::from_slice::<Value>(&out.stdout).unwrap();
        log.record(args, exit, &value);
        value
    };
    let available = run(&["capabilities"], Value::Null, 0);
    assert_eq!(available["execution"], true);
    assert!(available["nativeProjects"].as_array().unwrap().contains(&json!("nativeQuery")));
    assert_eq!(available["operations"], available["contracts"]);
    let help = run(&["help"], Value::Null, 0);
    assert_eq!(available["jobs"], help["jobs"]);
    let jobs = available["jobs"].as_array().unwrap();
    assert_eq!(jobs.len(), 17);
    for job in jobs {
        let id = job.as_str().unwrap();
        let description = run(&["describe", id], Value::Null, 0);
        assert_eq!(description, run(&["help", id], Value::Null, 0));
        let mut input = json!({"version":1,"input":description["example"]});
        assert_eq!(run(&["check-input", id], input.clone(), 0)["executed"], false);
        input["version"] = json!(2);
        assert_eq!(run(&["check-input", id], input.clone(), 2)["code"], "incompatibleVersion");
        input["version"] = json!(1);
        input["input"]["unexpected"] = json!(true);
        assert_eq!(run(&["check-input", id], input, 2)["code"], "invalidInput");
    }
    let types = run(&["types"], Value::Null, 0);
    assert_eq!(types["declarations"].as_str().unwrap().replace('\r', ""), include_str!("../sdk/engineering.d.ts").replace('\r', ""));
    let prior: Vec<Value> = serde_json::from_str(include_str!("../sdk/v1.json")).unwrap();
    for previous in prior {
        let id = previous["id"].as_str().unwrap();
        assert_eq!(run(&["describe", id], Value::Null, 0), previous);
        let input = json!({"version":previous["version"],"input":previous["example"]});
        assert_eq!(run(&["check-input", id], input, 0)["executed"], false);
    }
    for id in ["kx.plant.ensure", "kx.plant.pump"] {
        let description = run(&["describe", id], Value::Null, 0);
        let mut envelope = json!({"version":description["version"],"input":description["example"]});
        let checked = run(&["check-input", id], envelope.clone(), 0);
        assert_eq!(checked["executed"], false);
        if id == "kx.plant.pump" {
            assert_eq!(envelope["input"]["power"]["state"], "unknown");
            envelope["input"]["power"] = json!({"state":"known","value":2,"unit":"kW"});
            assert_eq!(run(&["check-input", id], envelope.clone(), 2)["code"], "invalidInput");
        }
        envelope["version"] = json!(2);
        assert_eq!(run(&["check-input", id], envelope, 2)["code"], "incompatibleVersion");
    }
    assert_eq!(run(&["run", "--draft"], Value::Null, 3)["code"], "executionUnavailable");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    let profile: Value = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/company/Standard/standard.json")).unwrap();
    let brief: Value = serde_json::from_str(include_str!("../../../kxcore/tests/it/ki/public_planning/heating.json")).unwrap();
    let data = json!({"version":1,"profile":profile,"brief":brief});
    let name = "Neubau Zürich";
    let init = ["init", name, "--profile", "Kloxy-CH"];
    let blank = run(&init, data.clone(), 0);
    assert_eq!(blank["items"], json!([]));
    assert_eq!(run(&init, data.clone(), 4)["code"], "targetExists");
    let inspect = ["inspect", "--job", name, "--scope", "project"];
    assert_eq!(run(&inspect, Value::Null, 0), blank);
    let query = ["query", "--job", name, "--scope", "project", "--revision", blank["revision"].as_str().unwrap()];
    let context = run(&query, json!({"op":"overview"}), 0);
    assert_eq!(context["items"], json!([]));
    let empty = run(&query, json!({"op":"intake","target":"principle"}), 0);
    assert_eq!(empty["intake"]["scope"], "noPlan");
    assert_eq!(empty["intake"]["planningBlocked"], true);
    assert_eq!(context["staged"], false);
    assert_eq!(run(&query, json!({"op":"overview","scope":"all"}), 2)["code"], "invalidInput");
    let source = folder.join(name).join("Project.kxp");
    let contract = run(&["help", "agent"], Value::Null, 0);
    assert_eq!(available["agent"], contract);
    let types = run(&["native", "types"], Value::Null, 0);
    assert_eq!(types["version"], contract["version"]);
    assert!(types["declarations"].as_str().unwrap().contains("interface AgentComparison"));
    assert!(run(&["agent", "skill"], Value::Null, 0)["guide"].as_str().unwrap().contains("Zeichne mir eine Heizung"));
    let source_name = source.to_str().unwrap();
    let info = run(&["native", "info", source_name], Value::Null, 0);
    let plan = ["agent", "plan", source_name, "--revision", info["revision"].as_str().unwrap()];
    let mut request = contract["example"].clone();
    let result = run(&plan, request.clone(), 0);
    assert!(result["question"].as_str().unwrap().contains("Heizkreise"));
    assert_eq!(result["decision"]["next"]["kind"], "scope");
    for (brief, topic) in [("Ich benötige eine Wärmepumpenanlage.", "Heizkreise"), ("Bitte projektiere die Lüftungszentrale.", "Lüftung")] {
        let mut variant = request.clone();
        variant["brief"] = json!(brief);
        let answer = run(&plan, variant, 0);
        assert!(answer["question"].as_str().unwrap().contains(topic));
        assert_eq!(answer["decision"], result["decision"]);
        assert_eq!(answer["published"], false);
    }
    assert_eq!(result["published"], false);
    assert_eq!(run(&["agent", "plan", source_name, "--revision", "stale"], request.clone(), 4)["code"], "draftChanged");
    request["version"] = json!(0);
    assert_eq!(run(&plan, request.clone(), 2)["code"], "incompatibleVersion");
    request["version"] = json!(1);
    request["capability"] = json!("issue");
    assert_eq!(run(&plan, request, 2)["code"], "unsupportedCapability");
    assert_eq!(run(&["native", "info", source_name], Value::Null, 0), info);
    let member = format!("{name}/Project.kxs");
    let drawing = run(&["open", &member], Value::Null, 0);
    assert_eq!(drawing["standalone"], false);
    assert_eq!(drawing["format"], "KXS");
    let conflict = folder.join(name).join("Zweite.kxp");
    std::fs::copy(&source, &conflict).unwrap();
    assert_eq!(run(&["open", &member], Value::Null, 2)["code"], "invalidDrawing");
    std::fs::remove_file(conflict).unwrap();
    let detached = folder.join("Einzeln.kxs");
    kxtest::copy_dir(&folder.join(&member), &detached);
    assert_eq!(run(&["open", "Einzeln.kxs"], Value::Null, 0)["standalone"], true);
    let ewf = kxtest::Projekt::mehrzweckhalle("offline-open");
    let legacy = run(&["open", ewf.path().to_str().unwrap()], Value::Null, 0);
    assert_eq!(legacy["format"], "EWF");
    assert_eq!(legacy["standalone"], true);
    assert!(legacy["sheets"].as_u64().unwrap() > 0);
    let before = std::fs::read(&source).unwrap();
    let script = folder.join(name).join("main.ts");
    let check = run(&["validate", "--job", name], Value::Null, 5);
    assert_eq!(check["checks"]["emptyPlan"], true);
    assert_eq!(check["checks"]["engineeringRelease"], false);
    let probe = run(&["isolation"], Value::Null, 0);
    assert_eq!(probe, json!({"readDenied":true,"writeDenied":true,"studioTools":true,"childDenied":true,"cancelled":true,"revoked":true,"bounded":true,"loopbackDenied":true}));
    let source_text = r#"const building: string = "H01";
const source = kx.inputs.require("heating", {version:"1"});
const circuit = kx.plant.ensure({type:"mixedHeating",label:building,key:"heating/main",source});
const equipment = circuit.assembly({connection:"wired",key:"circulation",source,power:{state:"unknown"}});
if (!equipment.plan.staged || equipment.plan.items.length < 2) throw new Error("missing equipment");
const affected = kx.context.query({op:"impact"});
if (!affected.staged || affected.affected === null) throw new Error("missing impact");
if (equipment.ref.pump !== building + ".PU001") throw new Error("unexpected identity");
return equipment;"#;
    let draft = ["run", "--job", name, "--entry", "main.ts", "--draft"];
    let preview = ["run", "--job", name, "--entry", "main.ts", "--preview"];
    let verify = ["check", "--job", name, "--entry", "main.ts"];
    assert_eq!(run(&["check", "--job", name, "--entry", "../main.ts"], Value::Null, 2)["code"], "invalidEntry");
    std::fs::write(&script, source_text.replace(r#"state:"unknown""#, r#"state:"known",value:10,unit:"V""#)).unwrap();
    assert_eq!(run(&verify, Value::Null, 2)["code"], "typeError");
    assert_eq!(run(&draft, Value::Null, 2)["code"], "typeError");
    for failed in [source_text.replace("circulation", "foreign"), source_text.replace("return equipment;", "throw new Error('cancel');")] {
        std::fs::write(&script, failed).unwrap();
        assert_eq!(run(&draft, Value::Null, 5)["code"], "previewFailed");
        assert_eq!(run(&inspect, Value::Null, 0), blank);
        assert_eq!(std::fs::read(&source).unwrap(), before);
    }
    std::fs::write(&script, source_text).unwrap();
    assert_eq!(run(&verify, Value::Null, 0)["checked"], true);
    let trial = run(&preview, Value::Null, 0);
    assert_eq!(std::fs::read(&source).unwrap(), before);
    let saved_base = run(&["restore", "--job", name, "--revision", blank["revision"].as_str().unwrap(), "--copy", "Original"], Value::Null, 0);
    let applied = run(&draft, Value::Null, 0);
    let revision = applied["revision"].as_str().unwrap();
    let diff = |other: &str, prior: &str, exit| run(&["diff", "--job", name, "--revision", revision, "--against", other, "--base", prior], Value::Null, exit);
    let changes = diff("Original", saved_base["revision"].as_str().unwrap(), 0);
    assert!(changes["objects"].as_array().unwrap().iter().any(|obj| obj["id"] == "H01.PU001" && obj["change"] == "added"));
    let unchanged = diff(name, revision, 0);
    assert_eq!(unchanged["objects"], json!([]));
    assert_eq!(unchanged["sheets"], json!([]));
    assert_eq!(diff(name, "stale", 4)["code"], "draftChanged");
    assert_eq!(trial["calls"], 4);
    assert_eq!(trial["affected"], applied["affected"]);
    assert_eq!(applied["pump"]["pump"], "H01.PU001");
    assert_eq!(run(&inspect, Value::Null, 0)["revision"], applied["revision"]);
    assert_eq!(run(&query, json!({"op":"overview"}), 4)["code"], "draftChanged");
    let fresh = ["query", "--job", name, "--scope", "project", "--revision", applied["revision"].as_str().unwrap()];
    assert_eq!(run(&fresh, json!({"op":"resolve","key":"PU001"}), 0)["items"][0]["id"], "H01.PU001");
    let repeat = run(&draft, Value::Null, 0);
    assert_eq!(repeat["affected"], json!([]));
    assert_eq!(repeat["revision"], applied["revision"]);
    let request = ["example", "heating", "--job", "Primarschule Zürich"];
    let result = run(&request, data.clone(), 0);
    assert_eq!(result["calls"], 2);
    assert_eq!(result["reopened"], true);
    assert_eq!(result["verdict"], "incomplete");
    assert_eq!(result["pump"]["pump"], "H01.PU001");
    assert_ne!(result["base"], result["revision"]);
    let cold = run(&["inspect", "--job", request[3], "--scope", "project"], Value::Null, 0);
    assert_eq!(cold["revision"], result["revision"]);
    assert!(cold["items"].as_array().unwrap().contains(&result["pump"]["pump"]));
    let checked = run(&["validate", "--job", request[3]], Value::Null, 5);
    let test = ["test", "--job", request[3], "--revision", checked["revision"].as_str().unwrap()];
    let suite = |pointer: &str, equals: Value| serde_json::json!({"version":1,"assertions":[{"pointer":pointer,"equals":equals}]});
    let passed = run(&test, suite("/items", checked["items"].clone()), 0);
    assert_eq!(passed["engineeringRelease"], false);
    assert_eq!(passed["results"][0]["passed"], true);
    assert_eq!(run(&test, suite("/missing", Value::Null), 5)["results"][0]["found"], false);
    assert_eq!(run(&test, suite("/items", Value::Null), 5)["results"][0]["found"], true);
    assert_eq!(run(&test, suite("/~2", Value::Null), 2)["code"], "invalidAssertions");
    assert_eq!(run(&["test", "--job", request[3], "--revision", "stale"], suite("/items", Value::Null), 4)["code"], "draftChanged");
    assert_eq!(checked["checks"]["emptyPlan"], false);
    assert!(checked["checks"]["fields"].as_array().unwrap().iter().any(|f| f["id"] == "H01.PU001" && f["property"] == "power" && f["decision"].is_null()));
    let project = folder.join(request[3]).join("Project.kxp");
    let saved = std::fs::read(&project).unwrap();
    assert_eq!(run(&request, data, 4)["code"], "targetExists");
    assert_eq!(std::fs::read(project).unwrap(), saved);

    for (preset, page) in [("h01-ch", 101), ("h01-compact", 501)] {
        let name = format!("Übung {page}");
        let args = ["example", preset, "--job", &name];
        let result = run(&args, Value::Null, 0);
        let file = format!("{name}/Project.kxp");
        let snapshot = run(&["inspect", "--job", &name, "--scope", "project"], Value::Null, 0);
        let revision = snapshot["revision"].as_str().unwrap();
        let render = |number: &str, exit| run(&["render", "--job", &name, "--revision", revision, "--page", number], Value::Null, exit);
        let asset = &render(&page.to_string(), 0)["asset"];
        let svg = asset["svg"].as_str().unwrap();
        assert!(svg.contains("<svg"));
        assert_eq!(asset["bytes"], svg.len());
        assert_eq!(asset["sha256"], format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(svg.as_bytes())));
        let number = page.to_string();
        let bundle = |rev: &str, hash: &str, exit| run(&["review", "--job", &name, "--revision", rev, "--page", &number, "--expect", hash], Value::Null, exit);
        let hash = asset["sha256"].as_str().unwrap();
        assert_eq!(bundle("stale", hash, 4)["code"], "draftChanged");
        assert_eq!(bundle(revision, "stale", 4)["code"], "staleImage");
        let evidence = bundle(revision, hash, 0);
        assert_eq!(evidence["current"]["asset"], *asset);
        assert_eq!(evidence["issued"], false);
        assert_eq!(evidence["current"]["page"], page);
        assert!(evidence.get("before").is_none());
        let pair = run(&["review", "--job", &name, "--revision", revision, "--page", &number, "--expect", hash, "--against", &name, "--base", revision], Value::Null, 0);
        assert_eq!(pair["current"], pair["before"]);
        assert_eq!(pair["diff"]["objects"], json!({}));
        assert_eq!(pair["diff"]["printChanged"], false);
        assert_eq!(pair["current"]["print"]["pdfSha256"].as_str().unwrap().len(), 64);
        assert_eq!(render("999999", 2)["code"], "invalidPage");
        let original = run(&["open", &file], Value::Null, 0);
        if page == 101 {
            let info = run(&["native", "info", &file], Value::Null, 0);
            let base = info["revision"].as_str().unwrap();
            let preview = ["native", "run", &file, "--revision", base, "--preview"];

            let query = ["native", "query", &file, "--scope", "project", "--revision", base];
            let request = json!({"op":"trace","key":"H01.PU001"});
            let intake = json!({"op":"intake","target":"principle","key":"H01","required":["pump","valve"]});
            let result = run(&query, intake.clone(), 0);
            assert_eq!(result["intake"]["missingRoles"], json!([]));
            assert_eq!(result, run(&preview, json!(format!("return kx.context.query({intake});")), 0)["value"]);
            let direct = run(&query, request.clone(), 0);
            assert_eq!(direct["items"][0]["id"], "H01.PU001");
            let evidence = run(&query, json!({"op":"evidence","key":"H01.PU001","property":"communication"}), 0);
            assert_eq!(evidence["evidence"][0]["relation"], "selected");
            assert!(evidence["evidence"][0]["source"]["version"].is_string());
            assert_eq!(evidence, run(&preview, json!("return kx.context.query({op:'evidence',key:'H01.PU001',property:'communication'});"), 0)["value"]);
            let rows: Vec<_> = (0..33)
                .map(|n| {
                    json!({"op":"set","id":"H01.PU001","key":"power","status":"proposed",
                "evidence":{"value":100+n,"unit":"W","source":{"document":"Pump","version":n.to_string(),"location":"p1","author":"Supplier"}}})
                })
                .collect();
            let claims = format!("kx.plant.propose({}); return kx.context.query({{op:'evidence',key:'H01.PU001',property:'power',offset:32}});", json!(rows));
            let page = run(&preview, json!(claims), 0);
            assert_eq!(page["value"]["evidence"][0]["relation"], "alternative");
            assert_eq!(page["value"]["evidence"][0]["value"], 132.0);
            assert_eq!(page["value"]["evidence"][0]["unit"], "W");
            assert!(page["value"]["next"].is_null());
            let script = json!("return kx.context.query({op:'trace',key:'H01.PU001'});");
            assert_eq!(direct, run(&preview, script, 0)["value"]);
            assert_eq!(run(&["native", "query", &file, "--scope", "project", "--revision", "stale"], request, 4)["code"], "draftChanged");
            assert_eq!(run(&query, json!({"op":"overview","file":"elsewhere"}), 2)["code"], "invalidInput");
            let code = r#"
const first=kx.project.info().drawings[0];
if (!first) throw new Error("drawing missing");
kx.project.rename(first.id,"Heizung neu");
kx.project.undo();
kx.project.redo();
const source={document:"Test",version:"1",location:"1",author:"Test"};
kx.plant.propose([{op:"add",id:"L03",kind:"plant",name:"Test",source}]);
return kx.context.query({op:"trace",key:"H01.PU001"});
"#;
            assert_eq!(run(&["native", "run", &file, "--revision", "old", "--preview"], json!(code), 4)["code"], "draftChanged");
            let failed = code.replace("kx.project.undo();", "try { kx.project.rename(9999999,'Bad'); } catch {}");
            assert_eq!(run(&preview, json!(failed), 5)["code"], "previewFailed");
            assert!(!folder.join("Native copy").exists());
            run(&preview, json!("try { kx.project.detach(9999999); } catch {} return kx.project.info();"), 5);
            let staged = run(&preview, json!(code), 0);
            assert_eq!(staged["project"]["undo"], 2);
            assert_eq!(staged["published"], false);
            assert_eq!(staged["value"]["items"][0]["id"], "H01.PU001");
            let save = ["native", "run", &file, "--revision", base, "--copy", "Native copy", "--expect", staged["previewId"].as_str().unwrap()];
            assert_eq!(run(&save, json!(code.replace("Heizung neu", "Heizung anders")), 4)["code"], "previewChanged");
            assert!(!folder.join("Native copy").exists());
            let published = run(&save, json!(code), 0);
            let copied = published["file"].as_str().unwrap();
            let batch_args = ["native", "batch", &file, "--revision", base, "--preview"];
            let batch = json!({"version":1,"operations":[
                {"op":"info"},
                {"op":"rename","drawing":info["drawings"][0]["id"],"name":"Heizung neu"},
                {"op":"undo"},{"op":"redo"},
                {"op":"plan","actions":[{"op":"add","id":"L03","kind":"plant","name":"Test","source":{"document":"Test","version":"1","location":"1","author":"Test"}}]},
                {"op":"query","request":{"op":"trace","key":"H01.PU001"}}
            ]});
            let structured = run(&batch_args, batch.clone(), 0);
            assert_eq!(structured["calls"], json!(["inspect", "rename", "undo", "redo", "plan", "context"]));
            for field in ["project", "value", "calls"] {
                assert_eq!(structured[field], staged[field]);
            }
            let mut invalid = batch.clone();
            invalid["operations"][4] = json!({"op":"detach","drawing":9999999});
            run(&batch_args, invalid, 5);
            let mut save_batch = ["native", "batch", &file, "--revision", base, "--copy", "Structured", "--expect", staged["previewId"].as_str().unwrap()];
            run(&save_batch, batch.clone(), 4);
            assert!(!folder.join("Structured").exists());
            save_batch[8] = structured["previewId"].as_str().unwrap();
            let saved_batch = run(&save_batch, batch, 0);
            assert_eq!(run(&["native", "info", saved_batch["file"].as_str().unwrap()], Value::Null, 0), run(&["native", "info", copied], Value::Null, 0));
            let archive = ["native", "run", &file, "--revision", base, "--archive", "Private archive", "--expect", staged["previewId"].as_str().unwrap()];
            assert_eq!(run(&archive, json!(code), 4)["code"], "previewChanged");
            assert!(!folder.join("Private archive").exists());
            let private = run(&["native", "run", &file, "--revision", base, "--preview-archive"], json!(code), 0);
            assert_eq!(private["archive"]["retained"], json!([]));
            let mut archive = archive;
            archive[8] = private["previewId"].as_str().unwrap();
            let saved = run(&archive, json!(code), 0);
            let archived = saved["file"].as_str().unwrap();
            let revisions = run(&["native", "history", archived], Value::Null, 0);
            assert_eq!(revisions["revisions"].as_array().unwrap().len(), 2);
            let restored = run(&["native", "restore", archived, revisions["revisions"][0].as_str().unwrap(), "--copy", "Restored"], Value::Null, 0);
            assert_eq!(run(&["native", "info", restored["file"].as_str().unwrap()], Value::Null, 0), info);
            let after = run(&["native", "info", copied], Value::Null, 0);
            assert_eq!(after["drawings"][0]["name"], "Heizung neu");
            let read = ["native", "run", copied, "--revision", after["revision"].as_str().unwrap(), "--preview"];
            assert_eq!(run(&read, json!("return kx.context.query({op:'resolve',key:'L03'});"), 0)["value"]["items"][0]["name"], "Test");
            native::edit_published_copy(&folder.join("Native copy"));
            assert_eq!(run(&["native", "info", &file], Value::Null, 0), info);
        }

        let id = original["drawings"][0]["id"].as_u64().unwrap().to_string();
        let target = format!("Kopie Zürich {page}");
        let copy = ["copy", &file, "--job", &target, "--rename", &id, "Heizung Süd"];
        assert_eq!(run(&["copy", &file, "--job", &target, "--rename", "9999999", "Fehler"], Value::Null, 2)["code"], "invalidDrawing");
        assert!(!folder.join(&target).exists());
        let receipt = run(&copy, Value::Null, 0);
        let reopened = run(&["open", receipt["project"].as_str().unwrap()], Value::Null, 0);
        let mut expected = original.clone();
        expected["drawings"][0]["label"] = "Heizung Süd".into();
        assert_eq!(reopened, expected);
        assert_eq!(run(&copy, Value::Null, 4)["code"], "targetExists");
        assert_eq!(run(&["open", &file], Value::Null, 0), original);
        native::training(&folder.join(&name), preset);
        assert_eq!(result["feedback"]["principle"], page);
        assert_eq!(result["feedback"]["verified"], true);
        assert_eq!(result["feedback"]["issued"], false);
        assert_eq!(result["verdict"], "incomplete");
        assert_eq!(run(&args, Value::Null, 4)["code"], "targetExists");
    }
    assert_eq!(run(&["example", "h01-ch", "--job", "other.kxs"], Value::Null, 2)["code"], "invalidTarget");
    assert!(!folder.join("other").exists());
    assert_eq!(available["examples"].as_array().unwrap().len(), 11);
    for (kind, count) in [("l01", 9), ("k01", 3), ("r01", 1), ("combined", 7)] {
        for layout in ["ch", "compact"] {
            let preset = format!("{kind}-{layout}");
            assert!(available["examples"].as_array().unwrap().contains(&json!(preset)));
            let request = ["example", &preset, "--job", &preset];
            let response = run(&request, Value::Null, 0);
            assert_eq!(response["verdict"], "incomplete");
            assert_eq!(response["reopened"], true);
            assert_eq!(response["drawing"]["issued"], false);
            let file = format!("{preset}/Project.kxp");
            let info = run(&["native", "info", &file], Value::Null, 0);
            let preview = ["native", "run", &file, "--revision", info["revision"].as_str().unwrap(), "--preview"];
            let overview = run(&preview, json!("return kx.context.query({op:'overview'});"), 0);
            assert!(!overview["value"]["items"].as_array().unwrap().is_empty());
            if kind == "combined" {
                assert_eq!(run(&preview, json!("return kx.context.query({op:'resolve',key:'T01'});"), 5)["code"], "previewFailed");
                let water = run(&preview, json!("return kx.context.query({op:'trace',key:'H02.T01'});"), 0);
                assert_eq!(water["value"]["items"][0]["parent"], "H02");
            }
            let paths = response["drawing"]["paths"].as_array().unwrap();
            assert_eq!(paths.len(), count);
            assert_eq!(paths.iter().filter(|p| p["assignment"] == "busOpen").count(), if kind == "combined" { 2 } else { 0 });
            native::training(&folder.join(&preset), &preset);
            assert_eq!(run(&request, Value::Null, 4)["code"], "targetExists");
        }
    }
    log.finish("training");
}

#[test]
fn installed_contracts_match_the_reviewed_v1_client() {
    let previous: serde_json::Value = serde_json::from_str(include_str!("../sdk/v1.json")).unwrap();
    let current = serde_json::json!(kxsdk::api::tools::engineering::plant_contracts());
    assert_eq!(previous, current);
    assert_eq!(include_str!("../sdk/engineering.d.ts").replace('\r', ""), kxcore::ai::catalogue::declarations().unwrap().replace('\r', ""));
    let client = include_str!("../sdk/client.ts").replace('\r', "");
    let script = client.split_once("export function author(kx: HeatingApi) {\n").unwrap().1.split_once("\n}\n").unwrap().0;
    assert_eq!(script.lines().map(|line| line.strip_prefix("  ").unwrap()).collect::<Vec<_>>().join("\n"), kxcore::ai::worker::heating::EXAMPLE.replace('\r', "").trim_end());
}

mod approval;
mod drawings;
mod manifest;
mod native;
mod parity;
mod transcript;
