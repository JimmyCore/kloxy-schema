//! Z1 (docs/ki-agenten-konzept.md 9.5): Befehle des Programms als Werkzeug der KI (`run_command`). Sie laufen im Vorschlag:
//! Übernehmen ist ein Rückgängig-Schritt, Verwerfen stellt alles wieder her. Nur freigegebene Befehle, nur mit Recht.

use kxtest::Projekt;
use mscore::ai::agents::Store;
use mscore::{exec, Workspace};
use serde_json::json;

/// Arbeitskopie (als `_p` halten) und der Kern darauf, mit den mitgelieferten Agenten.
fn open_copy(p: Projekt) -> (Projekt, Workspace) {
    let mut w = Workspace::open(p.path());
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (p, w)
}

/// Elektro-Blatt ohne Netzschienen (ein Paket bringt sie mit).
fn page_without_rails(w: &Workspace) -> i64 {
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect();
    pages.into_iter().find(|p| w.session.as_ref().unwrap().doc(*p).map(|d| msproject::kits::rails_of(d).is_empty()).unwrap_or(false)).expect("ein Blatt ohne Schienen")
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
    nums.into_iter().map(|n| w.page_bytes(n).0).collect()
}

fn count(w: &Workspace, page: i64) -> usize {
    w.session.as_ref().unwrap().doc(page).unwrap().objects.len()
}

#[test]
fn a_command_runs_inside_the_proposal() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("aicmd-prop"));
    let page = page_without_rails(&w);
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    let before = all_bytes(&mut w);
    let n0 = count(&w, page);

    let (v, line) = w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Motorabgang 3~", "x": 400})).unwrap();
    assert_eq!(v["command"], "insert.kit");
    assert!(line.ends_with("gesetzt") && !line.contains("Weiter klicken"), "{line}");
    assert!(count(&w, page) > n0 + 10, "Paket mit Schienen gesetzt");
    let p = w.ai.proposal.as_ref().expect("ein Vorschlag");
    assert_eq!(p.session_id, sid);
    assert!(!w.info().can_undo, "der Schritt des Befehls geht im Vorschlag auf");
    // ein zweiter Befehl im selben Vorschlag, dann verwerfen: alles wie vorher
    // ohne Ziel wäre das ganze Projekt betroffen: das muss die KI ausdrücklich sagen
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "term.number", "start": 1})).unwrap_err().contains("'all'"));
    w.ai_tool(sid, "run_command", &json!({"id": "term.number", "all": true})).unwrap();
    assert!(!w.info().can_undo);
    w.discard_proposal().unwrap();
    assert_eq!(all_bytes(&mut w), before, "Verwerfen nimmt beide Befehle zurück");

    // das Prüf-Tor gilt auch für Befehle: neue Schienen ohne Gegenstück sperren das Übernehmen
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Motorabgang 3~", "x": 400})).unwrap();
    assert!(w.accept_proposal().unwrap_err().contains("gesperrt"));
    w.discard_proposal().unwrap();
    assert_eq!(all_bytes(&mut w), before);
    // der Nutzer entscheidet: trotzdem übernehmen geht, die Meldung nennt die Befunde; Rückgängig ist ein Schritt
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Motorabgang 3~", "x": 400})).unwrap();
    let m = w.accept_proposal_with(true).unwrap();
    assert!(m.contains("Trotz") && m.contains("Befunde"), "{m}");
    assert!(w.ai.proposal.is_none());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before);

    // übernehmen: ein Rückgängig-Schritt für alles
    w.ai_tool(sid, "run_command", &json!({"id": "term.number", "all": true})).unwrap();
    w.ai_tool(sid, "run_command", &json!({"id": "sheet.refresh"})).unwrap();
    w.accept_proposal().unwrap();
    assert!(w.info().can_undo);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before);
    assert!(!w.info().can_undo, "genau ein Schritt");
}

#[test]
fn only_allowed_commands_with_the_right_permission() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("aicmd-allow"));
    let page = page_without_rails(&w);
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    for id in ["file.save", "mod.delete", "out.pdf", "app.settings", "gibtsnicht"] {
        let e = w.ai_tool(sid, "run_command", &json!({"id": id})).unwrap_err();
        assert!(e.contains("nicht freigegeben"), "{id}: {e}");
    }
    assert!(w.ai_tool(sid, "run_command", &json!({})).unwrap_err().contains("'id'"));
    // im Modus Fragen nichts
    w.ai_set_mode(sid, "fragen").unwrap();
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "term.number"})).unwrap_err().contains("Modus"));
    // der Kennzeichner (darf Kennzeichen ändern, nicht zeichnen): Nummern ja, Pakete nein
    let k = w.ai_new_task(3).unwrap();
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == k).unwrap().mode, mscore::ai::flow::Mode::Approve, "Kennzeichen ändern zählt als Ändern");
    w.ai.sessions.iter_mut().find(|s| s.id == k).unwrap().ctx_page = page;
    assert!(w.ai_tool(k, "run_command", &json!({"id": "insert.kit", "target": "Abgang 1~", "x": 300})).unwrap_err().contains("nur Nummern"));
    w.ai_tool(k, "run_command", &json!({"id": "sheet.refresh"})).unwrap();
    // ein Vorschlag des Kennzeichners ist offen: ein anderer Auftrag darf keinen Befehl ausführen
    w.ai_set_mode(sid, "freigabe").unwrap();
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "term.number"})).unwrap_err().contains("anderer Vorschlag"));
}

#[test]
fn a_failing_command_leaves_no_proposal_behind() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("aicmd-fail"));
    let page = page_without_rails(&w);
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    let before = all_bytes(&mut w);
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Gibtsnicht", "x": 400})).is_err());
    assert!(w.ai.proposal.is_none(), "ein leerer Vorschlag würde den Nutzer sperren");
    assert_eq!(all_bytes(&mut w), before);
    // die Auswahl der KI bleibt nicht als Auswahl des Nutzers stehen
    assert!(w.selection.is_empty());
}

#[test]
fn the_tools_offer_commands_by_permission() {
    let all = mscore::ai::commands::allowed_for(true);
    let tag = mscore::ai::commands::allowed_for(false);
    assert!(all.len() > tag.len() && tag.iter().all(|(k, _)| mscore::commands::spec(k).and_then(|c| c.ai).is_some_and(|a| a.numbering)));
    assert!(mscore::ai::commands::tool_description(false).contains("term.number") && !mscore::ai::commands::tool_description(false).contains("insert.kit"));
    // die Werkzeugliste nennt je Recht nur die erlaubten Befehle, mit getippten Angaben statt eines Textarguments
    let perms = |draw| mscore::ai::agents::Perms { read: true, draw, tag: true, ..Default::default() };
    for (draw, n) in [(true, all.len()), (false, tag.len())] {
        let specs = mscore::ai::prompt::tool_specs(&perms(draw), mscore::ai::prompt::Role::Solo);
        let t = specs.iter().find(|t| t.name == "run_command").expect("run_command");
        assert_eq!(t.parameters["properties"]["id"]["enum"].as_array().map(|a| a.len()), Some(n));
        assert!(t.parameters["properties"]["target"].is_object() && t.parameters["properties"].get("arg").is_none(), "{}", t.parameters);
    }
}

/// Die Angaben sind getippt: was ein Befehl nicht kennt, ist ein Fehler, der sagt, was er nimmt (Mehrzweckhalle Nord).
#[test]
fn command_arguments_are_typed() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("aicmd-typed"));
    let page = w.info().pages.iter().find(|p| p.kind == "elektro").map(|p| p.num).expect("ein Stromlaufblatt");
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    let mut e = |v: serde_json::Value| w.ai_tool(sid, "run_command", &v).unwrap_err();
    assert!(e(json!({"id": "term.number", "arg": "leiste=-X1"})).contains("arg"), "das alte Textargument gibt es nicht mehr");
    assert_eq!(e(json!({"id": "sheet.refresh", "x": 10})), "„sheet.refresh“ nimmt nur 'handles', nicht 'x'.");
    assert_eq!(e(json!({"id": "insert.kit", "start": 1, "target": "Abgang 1~"})), "„insert.kit“ nimmt 'target', 'x', nicht 'start'.");
    assert!(e(json!({"id": "term.number", "target": "-X1", "all": true})).contains("nicht beides"));
    assert!(e(json!({"id": "insert.kit"})).contains("'target'"));
    let m = e(json!({"id": "term.number", "target": "-X999"}));
    assert!(m.contains("gibt es nicht"), "{m}");
    assert!(w.ai.proposal.is_none(), "Ablehnungen lassen keinen Vorschlag zurück");
}
