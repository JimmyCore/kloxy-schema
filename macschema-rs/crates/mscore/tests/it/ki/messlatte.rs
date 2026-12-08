//! Selbsttest der Messlatte (Etappe E0): Die Musterlösung jedes Auftrags, über die Werkzeuge der Agenten ausgeführt,
//! muss alle Prüfungen bestehen und das Prüf-Tor passieren. Sonst misst die Messlatte falsch. Ohne Modell, ohne Kosten.
//! Der Lauf mit echtem Modell: `tools/messlatte.ps1`.

#[path = "../../../examples/messlatte/aufgaben.rs"]
mod aufgaben;

#[test]
fn every_reference_solution_passes_its_checks_and_the_gate() {
    let root = std::env::temp_dir().join(format!("kloxy-messlatte-selbsttest-{}", std::process::id()));
    let mut failed: Vec<String> = Vec::new();
    for t in aufgaben::tasks() {
        let Some(reference) = t.reference else { continue };
        let dir = root.join(t.id);
        let (mut w, b) = aufgaben::prepare(&t, &dir).unwrap_or_else(|e| panic!("{}: Vorbereitung: {e}", t.id));
        // vorher darf die Aufgabe nicht schon gelöst sein, sonst prüft die Prüfung nichts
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
        if w.ai.proposal.is_some() {
            if let Err(e) = w.gate_state() {
                failed.push(format!("{}: Prüf-Tor sperrt: {:?}", t.id, e.into_iter().take(3).collect::<Vec<_>>()));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(failed.is_empty(), "Messlatte misst falsch:\n{}", failed.join("\n"));
}
