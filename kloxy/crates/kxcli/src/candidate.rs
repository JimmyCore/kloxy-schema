//! Offline comparison of both clients on public training projects only.
use super::{agent, assertions, json, project, Response, Value, PRESETS};
use sha2::{Digest, Sha256};
use std::{fs, io::Write, path::Path, time::Instant};

fn pins() -> Response {
    let mut binary = fs::File::open(std::env::current_exe().map_err(|_| (3, "hostUnavailable"))?).map_err(|_| (3, "hostUnavailable"))?;
    let mut hash = Sha256::new();
    std::io::copy(&mut binary, &mut hash).map_err(|_| (3, "hostUnavailable"))?;
    let contract = agent::contract();
    Ok(json!({"version":1,"host":format!("{:x}",hash.finalize()),"package":env!("CARGO_PKG_VERSION"),
        "skill":contract["skillDigest"],"types":contract["typesDigest"],"contract":contract["version"],
        "prompts":agent::digest(concat!(include_str!("../../kxcore/src/ai/prompt.rs"),include_str!("../../kxcore/src/ai/intake.rs"),include_str!("../../kxcore/src/ai/intake/request.rs"))),
        "adapters":agent::digest(concat!(include_str!("agent.rs"),include_str!("../../kxcore/src/ai/evidence/training.rs"),include_str!("../../kxcore/src/ai/tools/planning.rs"),include_str!("../../kxcore/src/ai/worker/native.rs"))),
        "profiles":agent::digest(concat!(include_str!("../../kxcore/src/plant/jobs/starter/standard.json"),include_str!("../../kxcore/src/plant/jobs/starter/compact.json"))),
        "fixtures":agent::digest(concat!(include_str!("../../kxcore/src/plant/jobs/starter.rs"),include_str!("../../kxcore/src/plant/jobs/starter/cooling.json"),
            include_str!("../../kxcore/src/plant/jobs/starter/ventilation.json"),include_str!("../../kxcore/src/plant/jobs/starter/rooms.json"),include_str!("../../kxcore/src/plant/jobs/starter/combined.json"))),
        "presets":PRESETS}))
}

fn request(preset: &str) -> (&'static str, &'static [&'static str]) {
    match preset.split_once('-').unwrap().0 {
        "h01" => ("Prüfe Prinzip und Elektro der Heizung H01.", &["H01"]),
        "l01" => ("Prüfe Prinzip und Elektro der Lüftung L01.", &["L01"]),
        "k01" => ("Prüfe Prinzip und Elektro der Kühlung K01.", &["K01"]),
        "r01" => ("Prüfe Prinzip und Elektro der Raumautomation R01.", &["R01"]),
        "combined" => ("Prüfe Prinzip und Elektro für H02 und L02.", &["H02", "L02"]),
        _ => unreachable!(),
    }
}

fn observe(root: &Path, preset: &str, client: &str, base: &str) -> Response {
    let dir = root.join(preset);
    let path = dir.join("Project.kxp");
    let file = path.to_str().ok_or((2, "invalidTarget"))?;
    let (brief, keys) = request(preset);
    let targets = json!(["principle", "electrical"]);
    let requests = keys.iter().map(|key| json!({"key":key,"targets":targets})).collect::<Vec<_>>();
    let (decisions, report) = if client == "builtin" {
        kxcore::ai::evidence::training::replay(&dir.join("Project.kxs"), preset, base, brief, &requests).map_err(|_| (5, "editorReplayFailed"))?
    } else {
        let mut decisions = vec![];
        for request in requests {
            let input = json!({"version":1,"capability":"advice","brief":brief,"request":request});
            decisions.push(agent::plan(file, base, input.to_string().as_bytes())?["decision"].take());
        }
        (decisions, assertions::engineering(file, base, preset)?)
    };
    let checks = report["checks"].as_array().filter(|a| !a.is_empty()).ok_or((5, "missingChecks"))?;
    let skipped = checks.iter().filter(|c| c["status"] == "unverified").map(|c| json!([c["object"], c["field"]])).collect::<Vec<_>>();
    Ok(json!({"brief":brief,"scope":keys,"targets":targets,"decisions":decisions,"checks":checks,"skipped":skipped,
        "verdict":report["verdict"],"engineeringRelease":false}))
}

fn write(path: &Path, value: &Value) -> Result<(), (u8, &'static str)> {
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path).map_err(|_| (4, "outputUnavailable"))?;
    f.write_all(value.to_string().as_bytes()).map_err(|_| (4, "outputUnavailable"))
}

pub(super) fn replay(root: &Path, check: bool) -> Response {
    let pins = pins()?;
    let index = root.join("candidate.json");
    let mut rows = vec![];
    let mut saved = Value::Null;
    // A replay of public examples cannot supply an independent acceptance.
    // Reject relabelling before opening any project in the supplied directory.
    let mut result = json!({"pins":pins,"mode":"publicOffline","acceptance":null,"engineeringRelease":false});
    if check {
        if fs::metadata(&index).map_err(|_| (4, "missingIndex"))?.len() > 1024 * 1024 {
            return Err((4, "invalidIndex"));
        }
        saved = serde_json::from_slice(&fs::read(&index).map_err(|_| (4, "missingIndex"))?).map_err(|_| (4, "invalidIndex"))?;
        if result.as_object().unwrap().iter().any(|(key, value)| saved.get(key) != Some(value)) || saved["results"].as_array().map(Vec::len) != Some(2 * PRESETS.len()) {
            return Err((4, "candidateChanged"));
        }
    } else {
        fs::create_dir(root).map_err(|_| (4, "targetUnavailable"))?;
    }
    for &preset in PRESETS {
        let folder = root.join(preset);
        if !check {
            let _settings = kxcore::settings::SettingsHere::enter();
            kxcore::jobs::open_training_copy(root, preset, preset).map_err(|_| (5, "fixtureFailed"))?;
        }
        let file = folder.join("Project.kxp");
        let path = file.to_str().ok_or((2, "invalidTarget"))?;
        let info = project::native_info(path)?;
        let base = info["revision"].as_str().ok_or((4, "missingRevision"))?;
        let mut first = None;
        for client in ["builtin", "sdk"] {
            let start = Instant::now();
            let link = format!("{preset}-{client}.json");
            let output = root.join(&link);
            let observation = observe(root, preset, client, base)?;
            if first.as_ref().is_some_and(|other| other != &observation) {
                return Err((5, "comparisonMismatch"));
            }
            let bytes = observation.to_string();
            let mut row = json!({"case":preset,"caller":client,"scope":observation["scope"],"targets":observation["targets"],"comparison":link,
                "revision":base,"digest":agent::digest(&bytes),"bytes":bytes.len(),"elapsedMs":start.elapsed().as_millis(),"modelCalls":0,
                "skipped":observation["skipped"],"outcome":observation["verdict"]});
            if check {
                let expected = &saved["results"][rows.len()];
                row["elapsedMs"] = json!(expected["elapsedMs"].as_u64().ok_or((4, "missingDuration"))?);
                if expected != &row || fs::metadata(&output).map_err(|_| (4, "missingResult"))?.len() != bytes.len() as u64 || fs::read(&output).map_err(|_| (4, "missingResult"))? != bytes.as_bytes()
                {
                    return Err((4, "resultChanged"));
                }
            } else {
                write(&output, &observation)?;
            }
            first = Some(observation);
            rows.push(row);
        }
        if project::native_info(path)? != info {
            return Err((4, "fixtureChanged"));
        }
    }
    result["results"] = Value::Array(rows);
    if check {
        if saved != result {
            return Err((4, "candidateChanged"));
        }
    } else {
        write(&index, &result)?;
    }
    Ok(result)
}
