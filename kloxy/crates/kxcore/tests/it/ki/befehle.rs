//! Commands of the program as an AI tool (`run_command`). They run in the proposal:
//! accepting is one undo step, discarding restores everything. Only released commands, only with the right.

use kxagents::agents::Store;
use kxcore::{exec, Workspace};
use kxtest::Projekt;
use serde_json::json;

/// Working copy (hold it as `_p`) and the core on it, with the delivered agents.
fn open_copy(p: Projekt) -> (Projekt, Workspace) {
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    (p, w)
}

/// Electrical sheet without net rails (a package brings them).
fn page_without_rails(w: &Workspace) -> i64 {
    let pages: Vec<i64> = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).collect();
    pages.into_iter().find(|p| w.doc.model(*p).map(|m| kxsdk::api::wiring::kits::rails_of(&m).is_empty()).unwrap_or(false)).expect("ein Blatt ohne Schienen")
}

fn all_bytes(w: &mut Workspace) -> Vec<Vec<u8>> {
    let nums: Vec<i64> = w.doc.page_nums().into_iter().collect();
    nums.into_iter().map(|n| w.doc.page_bytes(n).0).collect()
}

fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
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
    let p = w.doc.proposal.current.as_ref().expect("ein Vorschlag");
    assert_eq!(p.session_id, sid);
    assert!(!w.info().can_undo, "der Schritt des Befehls geht im Vorschlag auf");
    // a second command in the same proposal, then discard: everything as before
    // without a target the whole project would be affected: the AI must say so explicitly
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "term.number", "start": 1})).unwrap_err().contains("'all'"));
    w.ai_tool(sid, "run_command", &json!({"id": "term.number", "all": true})).unwrap();
    assert!(!w.info().can_undo);
    w.discard_proposal().unwrap();
    assert_eq!(all_bytes(&mut w), before, "Verwerfen nimmt beide Befehle zurück");

    // the check gate applies to commands too: new rails without a counterpart block accepting
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Motorabgang 3~", "x": 400})).unwrap();
    assert!(w.accept_proposal().unwrap_err().contains("gesperrt"));
    w.discard_proposal().unwrap();
    assert_eq!(all_bytes(&mut w), before);
    // the user decides: accepting anyway works, the message names the findings; undo is one step
    w.ai_tool(sid, "run_command", &json!({"id": "insert.kit", "target": "Motorabgang 3~", "x": 400})).unwrap();
    let m = w.accept_proposal_with(true).unwrap();
    assert!(m.contains("Trotz") && m.contains("Befunde"), "{m}");
    assert!(w.doc.proposal.current.is_none());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(all_bytes(&mut w), before);

    // accept: one undo step for everything (a start number the terminals do not have yet, so the command changes something)
    w.ai_tool(sid, "run_command", &json!({"id": "term.number", "all": true, "start": 500})).unwrap();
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
    // in mode Fragen nothing
    w.ai_set_mode(sid, "fragen").unwrap();
    assert!(w.ai_tool(sid, "run_command", &json!({"id": "term.number"})).unwrap_err().contains("Modus"));
    // the tagger (may change tags, not draw): numbers yes, packages no
    let k = w.ai_new_task(3).unwrap();
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == k).unwrap().mode, kxagents::flow::Mode::Approve, "Kennzeichen ändern zählt als Ändern");
    w.ai.sessions.iter_mut().find(|s| s.id == k).unwrap().ctx_page = page;
    assert!(w.ai_tool(k, "run_command", &json!({"id": "insert.kit", "target": "Abgang 1~", "x": 300})).unwrap_err().contains("nur Nummern"));
    w.ai_tool(k, "run_command", &json!({"id": "sheet.refresh"})).unwrap();
    // a proposal of the tagger is open: another task may not run a command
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
    assert!(w.doc.proposal.current.is_none(), "ein leerer Vorschlag würde den Nutzer sperren");
    assert_eq!(all_bytes(&mut w), before);
    // the AI's selection does not remain as the user's selection
    assert!(w.view.selection().is_empty());
}

#[test]
fn the_tools_offer_commands_by_permission() {
    let all = kxcore::ai::commands::allowed_for(true);
    let tag = kxcore::ai::commands::allowed_for(false);
    assert!(all.len() > tag.len() && tag.iter().all(|(k, _)| kxcore::commands::spec(k).and_then(|c| c.ai).is_some_and(|a| a.numbering)));
    assert!(kxcore::ai::commands::tool_description(false).contains("term.number") && !kxcore::ai::commands::tool_description(false).contains("insert.kit"));
    // the tool list names only the allowed commands per right, with typed arguments instead of a text argument
    let perms = |draw| kxagents::agents::Perms { read: true, draw, tag: true, ..Default::default() };
    for (draw, n) in [(true, all.len()), (false, tag.len())] {
        let specs = kxcore::ai::prompt::tool_specs(&kxagents::rights::Rights::of(perms(draw), kxagents::agents::Work::All), kxcore::ai::prompt::Role::Solo);
        let t = specs.iter().find(|t| t.name == "run_command").expect("run_command");
        assert_eq!(t.parameters["properties"]["id"]["enum"].as_array().map(|a| a.len()), Some(n));
        assert!(t.parameters["properties"]["target"].is_object() && t.parameters["properties"].get("arg").is_none(), "{}", t.parameters);
    }
}

/// The arguments are typed: what a command does not know is an error that says what it takes (Mehrzweckhalle Nord).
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
    assert!(w.doc.proposal.current.is_none(), "Ablehnungen lassen keinen Vorschlag zurück");
}

/// `arr.scale` as an AI command: the size goes in 'percent', a size the symbol does not offer is refused (Mehrzweckhalle Nord).
#[test]
fn the_ai_draws_a_device_at_another_size_with_percent() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("aicmd-scale"));
    let grid = kxmodel::scale::GRID;
    let on = |w: &Workspace, page: i64| -> Vec<kxmodel::ElementId> {
        let m = w.doc.model(page).unwrap();
        m.devices
            .iter()
            .filter(|d| {
                let ends: Vec<[f64; 2]> = d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect();
                d.scale == 100 && kxmodel::scale::steps_placed(&ends, 100, grid).contains(&150)
            })
            .map(|d| d.symbol)
            .collect()
    };
    let page = w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).find(|p| !on(&w, *p).is_empty()).expect("ein Blatt mit passendem Gerät");
    let ids = on(&w, page);
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    let first = kxmodel::handle(ids[0]);

    let e = w.ai_tool(sid, "run_command", &json!({"id": "arr.scale", "handles": [first]})).unwrap_err();
    assert!(e.contains("percent"), "{e}");
    let e = w.ai_tool(sid, "run_command", &json!({"id": "arr.scale", "handles": [first], "percent": 175})).unwrap_err();
    assert!(e.contains("keine Grösse"), "{e}");
    assert!(w.doc.proposal.current.is_none(), "Ablehnungen lassen keinen Vorschlag zurück");

    // a device with a contact mirror refuses: the first that takes it
    let id = ids.into_iter().find(|id| w.ai_tool(sid, "run_command", &json!({"id": "arr.scale", "handles": [kxmodel::handle(*id)], "percent": 150})).is_ok()).expect("a device that takes 150 %");
    assert_eq!(w.doc.model(page).unwrap().device_of(id).unwrap().scale, 150);
    w.discard_proposal().unwrap();
    assert_eq!(w.doc.model(page).unwrap().device_of(id).unwrap().scale, 100, "Verwerfen nimmt die Grösse zurück");
}

#[test]
fn drawing_commands_require_current_authority_even_on_forced_acceptance() {
    let (_p, mut w) = open_copy(Projekt::mehrzweckhalle("cmd-rights"));
    let page = page_without_rails(&w);
    let sid = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
    let before = all_bytes(&mut w);
    let cmd = json!({"id":"insert.kit", "target":"Motorabgang 3~","x":400});
    for (tool, args) in [("run_command", cmd.clone()), ("run_script", json!({"code":format!("kx.run_command({cmd});")}))] {
        w.ai_tool(sid, tool, &args).unwrap();
        let agent = w.ai.agents.agents.iter_mut().find(|a| a.id == 1).unwrap();
        agent.perms.draw = false;
        agent.perms.tag = true;
        for force in [false, true] {
            assert!(w.accept_proposal_with(force).unwrap_err().contains("nur Nummern"));
        }
        w.discard_proposal().unwrap();
        assert_eq!(all_bytes(&mut w), before);
        w.ai.agents.agents.iter_mut().find(|a| a.id == 1).unwrap().perms.draw = true;
    }
    let lead = w.ai_new_task(3).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().parent = Some(lead);
    assert!(w.ai_tool(sid, "run_command", &cmd).unwrap_err().contains("nur Nummern"));
    assert!(w.doc.proposal.current.is_none());
    assert_eq!(all_bytes(&mut w), before);
}

#[test]
fn approved_command_pair_matches_script_and_survives_reopen() {
    let _settings = kxcore::settings::SettingsHere::enter();
    for linked in [false, true] {
        let p = Projekt::mehrzweckhalle("command-pair");
        let path = if linked {
            p.path().to_path_buf()
        } else {
            let native = p.dir().join("copy.kxs");
            kxadapter::ewf::convert_project(p.path(), &native).unwrap();
            native
        };
        let mut w = Workspace::open(&path);
        let page = page_without_rails(&w);
        let sid = w.ai_new_task(1).unwrap();
        w.ai.sessions.iter_mut().find(|s| s.id == sid).unwrap().ctx_page = page;
        let before = all_bytes(&mut w);
        let first = json!({"id":"term.number","all":true,"start":500});
        let second = json!({"id":"sheet.refresh"});
        w.ai_tool(sid, "run_command", &first).unwrap();
        w.ai_tool(sid, "run_command", &second).unwrap();
        w.accept_proposal().unwrap();
        let expected = all_bytes(&mut w);
        assert!(before != expected);
        assert!(w.undo());
        assert_eq!(before, all_bytes(&mut w));
        let input = json!({"code":format!("kx.run_command({first});kx.run_command({second});")});
        w.ai_tool(sid, "run_script", &input).unwrap();
        assert!(w.proposal_open());
        w.accept_proposal().unwrap();
        assert!(all_bytes(&mut w) == expected);
        assert!(w.undo());
        assert_eq!(all_bytes(&mut w), before);
        assert!(w.redo());
        assert!(all_bytes(&mut w) == expected);
        w.save().unwrap();
        drop(w);
        assert!(all_bytes(&mut Workspace::open(&path)) == expected);
    }
}
