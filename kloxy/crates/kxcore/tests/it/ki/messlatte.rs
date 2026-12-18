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
