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
    let run = |args: &[&str], input: Value, exit: i32| {
        let mut child = Command::new(&exe).current_dir(&folder).env("PATH", "").args(args).arg("--json").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        if !input.is_null() {
            child.stdin.take().unwrap().write_all(input.to_string().as_bytes()).unwrap();
        }
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(exit), "{args:?} {out:?}");
        serde_json::from_slice::<Value>(&out.stdout).unwrap()
    };
    let available = run(&["capabilities"], Value::Null, 0);
    assert_eq!(available["execution"], false);
    assert_eq!(available["operations"], json!([]));
    let types = run(&["types"], Value::Null, 0);
    assert!(types["declarations"].as_str().unwrap().contains("EnsurePumpInput"));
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
    let request = ["example", "heating", "--job", "Primarschule Zürich"];
    let result = run(&request, data.clone(), 0);
    assert_eq!(result["calls"], 2);
    assert_eq!(result["reopened"], true);
    assert_eq!(result["verdict"], "incomplete");
    assert_eq!(result["pump"]["pump"], "H01.PU001");
    assert_ne!(result["base"], result["revision"]);
    let project = folder.join(request[3]).join("Project.kxp");
    let saved = std::fs::read(&project).unwrap();
    assert_eq!(run(&request, data, 4)["code"], "targetExists");
    assert_eq!(std::fs::read(project).unwrap(), saved);

    for (preset, page) in [("h01-ch", 101), ("h01-compact", 501)] {
        let name = format!("Übung {page}");
        let args = ["example", preset, "--job", &name];
        let result = run(&args, Value::Null, 0);
        assert_eq!(result["feedback"]["principle"], page);
        assert_eq!(result["feedback"]["verified"], true);
        assert_eq!(result["feedback"]["issued"], false);
        assert_eq!(result["verdict"], "incomplete");
        assert_eq!(run(&args, Value::Null, 4)["code"], "targetExists");
    }
    assert_eq!(run(&["example", "h01-ch", "--job", "other.kxs"], Value::Null, 2)["code"], "invalidTarget");
    assert!(!folder.join("other").exists());
}
