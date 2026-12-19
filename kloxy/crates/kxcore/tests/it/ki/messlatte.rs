//! Self-test of the benchmark: the model solution of every task, run through the tools of the agents,
//! must pass all checks and pass the check gate. Otherwise the benchmark measures wrongly. Without a model, without cost.
//! The run with a real model: `cargo xtask benchmark`.

#[path = "../../../examples/messlatte/aufgaben.rs"]
mod aufgaben;
#[path = "../../../examples/messlatte/reference.rs"]
mod reference;

/// Every task has a reference outcome, so each run counts as verified, blocked or asking too much.
#[test]
fn every_task_has_a_reference_outcome() {
    let missing: Vec<&str> = aufgaben::tasks().iter().map(|t| t.id).filter(|id| reference::of(id).is_none()).collect();
    assert!(missing.is_empty(), "tasks without a reference outcome: {missing:?}");
    // a run starts with what its reference says: the questions it may ask, and faulty when a correct run is blocked
    for t in aufgaben::tasks() {
        let (r, o) = (reference::of(t.id).unwrap(), reference::outcome(t.id));
        assert_eq!((o.warranted_questions, o.faulty), (r.questions, !r.accepted), "{}", t.id);
    }
}

#[test]
fn every_reference_solution_passes_its_checks_and_the_gate() {
    // no company standard of another test in the default company folder
    let _settings = kxcore::settings::SettingsHere::enter();
    let root = std::env::temp_dir().join(format!("kloxy-messlatte-selbsttest-{}", std::process::id()));
    let mut failed: Vec<String> = Vec::new();
    for t in aufgaben::tasks() {
        let Some(reference) = t.reference else { continue };
        let dir = root.join(t.id);
        let (mut w, b) = aufgaben::prepare(&t, &dir).unwrap_or_else(|e| panic!("{}: Vorbereitung: {e}", t.id));
        // before it the task must not be solved already, else the check checks nothing
        let _company = aufgaben::capture_catalog(&t, &dir);
        let pre: Vec<String> = (t.checks)(&mut w, &b).into_iter().filter(|c| !c.ok).map(|c| c.name).collect();
        if pre.is_empty() {
            failed.push(format!("{}: alle Prüfungen bestehen schon vor dem Auftrag", t.id));
        }
        let main = w.main_agent().expect("Hauptagent").id;
        let sid = w.ai_new_task(main).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = t.page;
        if let Err(e) = reference(&mut w, sid) {
            failed.push(format!("{}: Musterlösung: {e}", t.id));
            continue;
        }
        for c in (t.checks)(&mut w, &b).into_iter().filter(|c| !c.ok) {
            failed.push(format!("{}: {} ({})", t.id, c.name, c.detail));
        }
        if w.doc.proposal.current.is_some() {
            if let Err(e) = w.gate_state() {
                failed.push(format!("{}: Prüf-Tor sperrt: {:?}", t.id, e.into_iter().take(3).collect::<Vec<_>>()));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(failed.is_empty(), "Messlatte misst falsch:\n{}", failed.join("\n"));
}

#[test]
fn engineering_capture_survives_reopening_and_checks_contracts_without_redrawing() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let tmp = kxtest::Projekt::mehrzweckhalle("capture-reopen");
    let dir = tmp.dir().join("capture");
    let t = aufgaben::tasks().into_iter().find(|t| t.id == "anlagenliste").unwrap();
    let (mut w, b) = aufgaben::prepare(&t, &dir).unwrap();
    let _company = aufgaben::capture_catalog(&t, &dir);
    let sid = w.ai_new_task(w.main_agent().unwrap().id).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = t.page;
    let preview = serde_json::json!({"preview":true,"source":"Liste","plants":[{"code":"H41","plant_type":"plant.heating"}]});
    let review = w.ai_tool(sid, "engineering_capture", &preview).unwrap().0;
    assert_eq!(review["review"][0]["unspecified"], serde_json::json!(["power_kw"]));
    assert!(!w.proposal_open());
    t.reference.unwrap()(&mut w, sid).unwrap();
    w.accept_proposal().unwrap();
    w.save().unwrap();
    let path = w.doc.path.clone().unwrap();
    let pages = w.doc.page_nums();
    // The same devices, origins and labels on pre-existing sheets cannot satisfy a generation task.
    let existing = aufgaben::before(&mut w, Default::default());
    let checks = (t.checks)(&mut w, &existing);
    assert_eq!(checks.len(), 4);
    assert!(checks.iter().all(|c| !c.ok));
    drop(w);
    let mut w = aufgaben::open(&path, &dir.join("reopened"));
    assert_eq!(w.doc.page_nums(), pages);
    for c in (t.checks)(&mut w, &b) {
        assert!(c.ok, "{} {}", c.name, c.detail);
    }
    let sid = w.ai_new_task(w.main_agent().unwrap().id).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = t.page;
    let duplicate = w.ai_tool(sid, "engineering_capture", &preview).unwrap_err();
    assert!(duplicate.contains("H41") && duplicate.contains("bereits vorhanden"), "{duplicate}");
    assert!(!w.proposal_open());
    let extra = serde_json::json!({"source":"Zusatz","plants":[{"code":"H44","plant_type":"plant.heating","options":{"power_kw":"0.75"}}]});
    w.ai_tool(sid, "engineering_capture", &extra).unwrap();
    let checks = (t.checks)(&mut w, &b);
    assert!(!checks[0].ok);
    assert!(checks[1..].iter().all(|c| c.ok));
    assert!(w.discard_proposal().is_some());
    let codes = ["H41", "H42", "H43"];
    let conflict = serde_json::json!({"codes":codes,"choices":[{"code":"H41","aggregate":"aggregate:1","part":"feedback","evidence":[
        {"basis":"explicit","source":"A","signal":"DI"},{"basis":"explicit","source":"B","signal":"AI"}]}]});
    let err = w.ai_tool(sid, "engineering_generate", &conflict).unwrap_err();
    assert!(err.contains("DI (A)") && err.contains("AI (B)"), "{err}");
    assert!(!w.proposal_open());
    let result = w.ai_tool(sid, "engineering_generate", &serde_json::json!({"codes":codes})).unwrap().0;
    for item in result["items"].as_array().unwrap() {
        for key in ["drawn", "sheets"] {
            assert_eq!(item["result"][key], serde_json::json!([]));
        }
    }
    assert_eq!(w.doc.page_nums(), pages);
    assert!(w.proposal_open());
    w.gate_state().unwrap();

    // Keep the drawing and counts unchanged. An independent, wrong destination must block the same proposal.
    let m = w.doc.model(104).unwrap();
    let sensor = m.devices.iter().find(|d| aufgaben::is_sensor(d.class) && !d.pins.is_empty() && !d.tag().is_empty()).unwrap();
    let pin = &sensor.pins[0];
    let pin = if pin.name.is_empty() { format!("@{}", pin.id.as_u32()) } else { pin.name.clone() };
    let mut expected = serde_json::json!({"source":"Prüfblatt 104","tag":sensor.tag(),"page":104,"symbol":sensor.symbol_name,
        "links":{(pin):[{"page":104,"tag":"-X99999","pin":"1"}]}});
    expected["forbidden"] = expected["links"].clone();
    assert!(w.ai_tool(sid, "engineering_generate", &serde_json::json!({"codes":codes,"expected":[expected]})).is_err());
    w.gate_state().unwrap();
    expected["forbidden"] = serde_json::json!({});
    w.ai_tool(sid, "engineering_generate", &serde_json::json!({"codes":codes,"expected":[expected]})).unwrap();
    let findings = w.gate_state().unwrap_err();
    assert!(findings.iter().any(|s| s.contains("X99999")), "{findings:?}");
    assert!(w.accept_proposal().is_err());
    w.discard_proposal().unwrap();
    assert_eq!(w.doc.page_nums(), pages);
}

#[test]
fn held_out_contracts_reject_only_seeded_faults() {
    use kxsdk::api::tools::{Endpoint, ExpectedDevice};
    let cases: Vec<serde_json::Value> = serde_json::from_str(include_str!("held_out.json")).unwrap();
    assert_eq!(cases.len(), 3);
    for (case, (page, tag, key)) in cases.iter().zip([(71, "-X7", "H68.M3.FB"), (72, "-X9", "B42.K6.RUN"), (73, "-X2", "G27.R2.T")]) {
        let expected: ExpectedDevice = serde_json::from_value(case["expected"].clone()).unwrap();
        expected.validate().unwrap();
        for variant in ["valid", "fault"] {
            let v = &case[variant];
            let endpoint = Endpoint { page, tag: tag.into(), pin: v["return_pin"].as_str().unwrap().into() };
            let errors = expected.differences(
                v["symbol"].as_str().unwrap(),
                &[v["label"].as_str().unwrap()],
                serde_json::from_value(v["at"].clone()).unwrap(),
                &[("1".into(), vec![endpoint])].into(),
                &[(key.into(), v["channel"].as_str().unwrap().into())].into(),
            );
            assert_eq!(errors.is_empty(), variant == "valid", "{} {variant} {errors:?}", case["family"]);
        }
    }
}
