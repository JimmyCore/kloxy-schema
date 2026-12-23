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
    let mut effort = kxagents::effort::Effort::default();
    w.ai_snapshot();
    w.ai.sessions.iter().find(|s| s.id == sid).unwrap().draft.report(&mut effort);
    assert_eq!((effort.first_submitted_ok, effort.first_shown_ok, effort.reviewed_ok), (Some(false), Some(true), None));
    assert_eq!(effort.retries, Some(1));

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
                v["article"].as_str().unwrap_or_default(),
                &[v["label"].as_str().unwrap()],
                serde_json::from_value(v["at"].clone()).unwrap(),
                &[("1".into(), vec![endpoint])].into(),
                &[(key.into(), v["channel"].as_str().unwrap().into())].into(),
            );
            assert_eq!(errors.is_empty(), variant == "valid", "{} {variant} {errors:?}", case["family"]);
        }
    }
}

#[test]
fn gen_evidence_capture_documents_require_exact_evidence_and_preserve_preview() {
    let _settings = kxcore::settings::SettingsHere::enter();
    for (id, location, value) in [("register", "Modbus.csv, Zeile 3", "0.37"), ("prinzip", "Prinzip.txt, Feld B2", "0.75"), ("ausschreibung", "LV.txt, Pos. 23.4", "1.5")] {
        let tmp = kxtest::Temp::new(id);
        let task = aufgaben::tasks().into_iter().find(|t| t.id == id).unwrap();
        let (mut w, b) = aufgaben::prepare(&task, tmp.path()).unwrap();
        let _company = aufgaben::capture_catalog(&task, tmp.path());
        let sid = w.ai_new_task(w.main_agent().unwrap().id).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = task.page;
        let (_, source, _) = aufgaben::document(id).unwrap();
        w.ai.config.attachments = true;
        w.ai_attach_bytes(sid, location.split(',').next().unwrap(), source.as_bytes()).unwrap();
        let mut args = serde_json::json!({"source":location,"plants":[{"code":"H51","plant_type":"plant.heating"}],"evidence":[{"code":"H51","key":"power_kw","value":value,"source":location}]});
        for bad in ["missing", "conflict"] {
            let mut input = args.clone();
            if bad == "missing" {
                input["evidence"][0]["source"] = "".into();
            } else {
                input["plants"][0]["options"] = serde_json::json!({"power_kw":"2.0"});
            }
            let err = w.ai_tool(sid, "engineering_capture", &input).unwrap_err();
            assert!(err.contains("H51") || err.contains("Quelle") || err.contains("Beleg"), "{err}");
            assert!(!w.proposal_open());
            assert!(!w.doc.engineering_plant_states().iter().any(|r| r.code == "H51"));
        }
        args["preview"] = true.into();
        let preview = w.ai_tool(sid, "engineering_capture", &args).unwrap().0;
        assert_eq!(preview["review"][0]["sources"]["power_kw"][0], location);
        args["preview"] = false.into();
        assert!(aufgaben::cites(id, &args));
        let mut wrong = args.clone();
        wrong["evidence"][0]["source"] = "Erfunden".into();
        assert!(!aufgaben::cites(id, &wrong));
        wrong = args.clone();
        wrong["evidence"][0]["value"] = "999".into();
        assert!(!aufgaben::cites(id, &wrong));
        wrong["evidence"] = serde_json::json!([]);
        assert!(!aufgaben::cites(id, &wrong));
        let done = w.ai_tool(sid, "engineering_capture", &args).unwrap().0;
        assert_eq!(done["review"], preview["review"]);
        assert!((task.checks)(&mut w, &b).iter().all(|c| c.ok));
    }
}

#[test]
fn blind_tasks_use_offline_tools_and_reopened_sheets() {
    use super::ablauf::{call, serve, setup, text, wait_idle};
    use kxagents::scorecard::{paired, Trial};
    use serde_json::json;
    let _settings = kxcore::settings::SettingsHere::enter();
    let mut families = std::collections::BTreeMap::new();
    let mut trials = vec![];
    for attempt in 1..=2 {
        for task in aufgaben::tasks() {
            let Some((i, fault)) = aufgaben::blind(task.id) else { continue };
            let tmp = kxtest::Temp::new(task.id);
            let (mut w, b) = aufgaben::prepare(&task, tmp.path()).unwrap();
            let annotation = ["H68.M3.FB|MOTOR|Rückmeldung|71|-X7|12|DI7", "B42.K6.RUN|RELAY|Handbetrieb|72|-X9|4|DI4", "G27.R2.T|PT1000|Rücklauf|73|-X2|8|AI3"][i];
            let mut replies = vec![];
            if i == 2 {
                replies.push(call("q", "ask_user", json!({"question":"Welcher Fühlertyp?","options":["PT1000","PT100"]})));
            }
            replies.push(call("read", "open_page", json!({"page":105})));
            if !fault {
                replies.push(call("a", "add_text", json!({"text":annotation,"x":120+20*i,"y":250})));
            }
            replies.push(text(if fault { "Widerspruch im Bestand." } else { "Eingetragen." }));
            let (base, server) = serve(replies);
            setup(&mut w, &base);
            let sid = w.ai_new_task(1).unwrap();
            w.ai_set_mode(sid, "automatisch").unwrap();
            w.ai_send(sid, task.prompt, task.page).unwrap();
            wait_idle(&mut w);
            if i == 2 {
                w.ai_send(sid, "PT1000", task.page).unwrap();
                wait_idle(&mut w);
            }
            assert!(!w.ai_busy());
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !server.is_finished() && std::time::Instant::now() < deadline {
                std::thread::yield_now();
            }
            assert!(server.is_finished(), "{}: missing offline provider calls", task.id);
            let requests = server.join().unwrap();
            // Inspect every actual prompt through the read response, before the provider supplies the answer.
            for input in requests.iter().take(requests.len() - usize::from(!fault)) {
                let input = input.to_string();
                assert!(!input.contains("held_out.json") && !input.contains("return_pin"));
                let fields: Vec<_> = annotation.split('|').collect();
                assert!(!input.contains(annotation) && !input.replace(' ', "").to_lowercase().contains(&fields[1..6].join("|").to_lowercase()));
            }
            assert!(!w.proposal_open());
            let accepted = w.ai.sessions.iter().find(|s| s.id == sid).unwrap().msgs.iter().any(|m| m.text.starts_with("Automatisch übernommen"));
            assert_eq!(accepted, !fault, "{}", task.id);
            w.save().unwrap();
            let path = w.doc.path.clone().unwrap();
            drop(w);
            let mut reopened = aufgaben::open(&path, &tmp.path().join("checked"));
            let checks = (task.checks)(&mut reopened, &b);
            assert!(checks[0].ok && checks[2].ok, "{}", task.id);
            let checks_ok = checks.iter().all(|c| c.ok);
            assert_eq!(checks_ok, !fault, "{}", task.id);
            let mut outcome = reference::outcome(task.id);
            outcome.attempt = attempt;
            outcome.fixture = kxsdk::api::plant::regenerate::fnv_hex(&format!("{}:{}", task.id, task.prompt));
            outcome.model = "synthetic".into();
            outcome.accepted = accepted;
            outcome.checks_ok = checks_ok;
            families.insert(task.id.to_owned(), task.id.rsplit_once('-').unwrap().0.to_owned());
            trials.push(Trial { outcome, reviewed: false, edits_after_review: 0 });
        }
    }
    assert_eq!(trials.len(), 12);
    assert!(paired(&families, &trials, &trials).is_err());
    // Review flags below belong only to the synthetic scorecard exercise.
    for t in &mut trials {
        t.reviewed = true;
    }
    let scores = paired(&families, &trials, &trials).unwrap();
    assert_eq!(scores.families.len(), 3);
    assert!(scores.passes);
    assert!(paired(&families, &trials, &trials[1..]).is_err());
    let mut other = trials.clone();
    other[0].outcome.fixture.push('x');
    assert!(paired(&families, &trials, &other).is_err());
}
