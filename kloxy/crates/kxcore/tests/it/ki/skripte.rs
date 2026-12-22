//! AI scripts: `run_script` on copies of Mehrzweckhalle Nord, without a model. A script reads and
//! draws in one call, is one step of the proposal, takes everything back on an abort and names the line.

use kxagents::agents::Store;
use kxagents::flow::Mode;
use kxcore::Workspace;
use kxtest::Projekt;
use serde_json::json;

/// Working copy (hold it as `_p`), the core on it and a task on the last sheet (empty, "Sicherheitskette").
fn open(tag: &str) -> (Projekt, Workspace, u64, i64) {
    let p = Projekt::mehrzweckhalle(&format!("script-{tag}"));
    let mut w = Workspace::open(p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let last = w.doc.book_pages().last().unwrap().0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = last;
    (p, w, z, last)
}

fn objects(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().order.len()
}

#[test]
fn delivery_sheet_workflow_is_repeatable_and_atomic() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _, page) = open("delivery-sheet");
    let info = w.studio_info(1).unwrap();
    let template = info["sheetTemplate"].as_str().unwrap();
    let code = |title: &str| template.replace("__SHEET_CONFIG__", &json!({"title":title,"number":9876}).to_string());
    let script = code("Prüfung");
    let before = w.doc.book_pages();
    let fail = script.replace("return { action: \"created\"", "throw new Error('Stop'); return { action: \"created\"");
    assert!(w.studio_run(1, &fail, page, true).is_err());
    assert_eq!(w.doc.book_pages(), before);
    let exhausted = script.replace("return { action: \"created\"", "try { for (let n=0; n<401; ++n) kx.list_pages(); } catch (_) {} return { action: \"created\"");
    assert!(w.studio_run(1, &exhausted, page, true).is_err());
    assert_eq!(w.doc.book_pages(), before);
    assert!(!w.proposal_open());
    let trial = w.studio_run(1, &script, page, true).unwrap();
    assert_eq!(trial["result"]["action"], "created");
    let owner = w.doc.proposal.current.as_ref().unwrap().session_id;
    assert!(w.ai.sessions.iter().any(|s| s.id == owner));
    w.discard_proposal().unwrap();
    assert_eq!(w.doc.book_pages(), before);
    let applied = w.studio_run(1, &script, page, false).unwrap();
    assert_eq!(applied["result"], trial["result"]);
    assert_eq!(w.studio_run(1, &script, page, false).unwrap()["result"]["action"], "unchanged");
    assert!(w.studio_run(1, &code("Konflikt"), page, false).is_err());
    assert!(w.undo());
    assert_eq!(w.doc.book_pages(), before);
}

#[test]
fn a_script_reads_all_sheets_in_one_call() {
    let (_p, mut w, z, _) = open("lesen");
    let code = include_str!("scripts/overview.ts");
    let (v, line) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap();
    let n = w.doc.book_pages().len();
    assert_eq!(v["calls"], n + 1, "{v}");
    assert!(v["result"]["Einspeisung"].as_u64().unwrap() > 0, "{v}");
    assert_eq!(v["log"], json!([format!("{n} Blätter")]));
    assert_eq!(line, format!("Skript mit {} Aufrufen", n + 1));
    assert!(w.doc.proposal.current.is_none(), "nur gelesen: kein Vorschlag");
}

#[test]
fn a_script_draws_a_circuit_as_one_step_of_the_proposal() {
    let (_p, mut w, z, last) = open("zeichnen");
    let code = include_str!("scripts/circuit.ts");
    let (v, _) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["calls"], 4, "{v}");
    assert_eq!(v["steps"].as_array().unwrap().len(), 4, "{v}");
    assert!(v["result"]["relais"].as_str().unwrap().starts_with('-'), "{v}");
    // what the script did as a whole stands under changes like with every tool
    assert!(v["changes"].as_array().is_some_and(|c| c.len() > 5), "{v}");
    assert!(w.doc.proposal.current.is_some(), "im Vorschlag");
    assert!(w.gate_state().is_ok(), "Prüf-Tor frei: {:?}", w.gate_state());
    // discarding takes back the whole script
    let n = objects(&w, last);
    w.discard_proposal();
    assert!(objects(&w, last) < n);
}

#[test]
fn a_failing_script_changes_nothing_and_names_the_line() {
    let (_p, mut w, z, last) = open("abbruch");
    let n = objects(&w, last);
    let code = "kx.place_symbol({ symbol_id: \"ETK001\", x: 300, y: 500 });\nconst k: number = 1;\nthrow new Error(\"halt\");";
    let e = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_err();
    assert!(e.starts_with("Skript abgebrochen, nichts geändert. Zeile 3: "), "{e}");
    assert_eq!(objects(&w, last), n, "das gesetzte Relais ist wieder weg");
    assert!(w.doc.proposal.current.is_none(), "kein leerer Vorschlag");

    // a rule: there is no room beside the sheet; the tool throws, the script aborts on its line
    let code = "kx.place_symbol({ symbol_id: \"ETK001\", x: 300, y: 500 });\nkx.place_symbol({ symbol_id: \"ETK001\", x: 5000, y: 500 });";
    let e = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_err();
    assert!(e.contains("Zeile 2: place_symbol: "), "{e}");
    assert_eq!(objects(&w, last), n);

    for denied in [r#"kx.run_command({id:"file.save"})"#, r#"kx.open_page({page:9999})"#, r#"kx.run_command({id:"does.not.exist"})"#] {
        let code = format!(r#"kx.place_symbol({{symbol_id:"ETK001",x:300,y:500}});try {{ {denied}; }} catch (_) {{ return "ok"; }}"#);
        let result = w.ai_tool(z, "run_script", &json!({"code":code}));
        assert!(result.is_err(), "{denied}");
        assert_eq!(objects(&w, last), n);
        assert!(w.doc.proposal.current.is_none());
    }

    // an error in the script itself
    let e = w.ai_tool(z, "run_script", &json!({ "code": "const a: = 1;" })).unwrap_err();
    assert!(e.contains("Zeile 1: Syntaxfehler"), "{e}");
}

#[test]
fn a_script_walks_several_sheets_with_open_page() {
    let (_p, mut w, z, last) = open("blaetter");
    let pages: Vec<i64> = w.doc.page_nums().into_iter().filter(|p| (102..=104).contains(p)).collect();
    assert_eq!(pages.len(), 3, "Mehrzweckhalle hat die Blätter 102 bis 104");
    let before: Vec<usize> = pages.iter().map(|p| objects(&w, *p)).collect();
    let code = format!(
        "for (const p of {pages:?}) {{\n  const r = kx.open_page({{ page: p }}) as {{ frame: number[] }};\n  kx.add_text({{ text: `Rev. B ${{p}}`, x: r.frame[0] + 20, y: r.frame[3] - 20 }});\n}}\nreturn kx.open_page({{ page: 1 }});"
    );
    let (v, _) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["calls"], 7, "{v}");
    for (p, n) in pages.iter().zip(&before) {
        let m = w.doc.model(*p).unwrap();
        assert_eq!(m.order.len(), n + 1, "ein Text mehr auf Blatt {p}");
    }
    // the task afterwards stands on the sheet the script opened last
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == z).unwrap().ctx_page, 1);
    // discarding takes back all three sheets
    w.discard_proposal();
    assert_eq!(pages.iter().map(|p| objects(&w, *p)).collect::<Vec<_>>(), before);

    // a sheet that does not exist: the script aborts, the task stays where it was
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = last;
    let e = w.ai_tool(z, "run_script", &json!({ "code": "kx.open_page({ page: 102 });\nkx.open_page({ page: 9999 });" })).unwrap_err();
    assert!(e.contains("Zeile 2: open_page: Blatt 9999 gibt es nicht"), "{e}");
    assert_eq!(w.ai.sessions.iter().find(|s| s.id == z).unwrap().ctx_page, last);
}

#[test]
fn a_script_only_has_tools_that_stay_in_the_proposal() {
    let (_p, mut w, z, _) = open("werkzeuge");
    let code = "return [typeof kx.connect, typeof kx.run_command, typeof kx.import_symbols, typeof kx.export_lists, typeof kx.ask_user, typeof kx.run_script];";
    let (v, _) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap();
    assert_eq!(v["result"], json!(["function", "function", "undefined", "undefined", "undefined", "undefined"]));
    // in mode Fragen nothing is drawn, not even through a script
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "run_script", &json!({ "code": "return 1;" })).unwrap_err().contains("wird nichts gezeichnet"));
    assert!(w.ai_tool_names(z).iter().any(|s| s == "run_script"));
}

/// The type file of the scripts follows the registers. Write it anew with
/// `KX_TYPEN_SCHREIBEN=1 cargo test -p kxcore --test ai_script`.
#[test]
fn the_type_file_follows_the_registers() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/reference/kloxy.d.ts");
    let now = kxcore::ai::script::script_types();
    assert!(now.contains("  connect(args: {\n") && now.contains("  run_command(args: {\n"), "{now}");
    assert!(!now.contains("import_symbols(") && !now.contains("run_script(") && !now.contains("ask_user("));
    if std::env::var_os("KX_TYPEN_SCHREIBEN").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(file == now, "docs/reference/kloxy.d.ts ist veraltet: KX_TYPEN_SCHREIBEN=1 cargo test -p kxcore --test ai_script");
}

#[test]
fn company_declarations_restrict_helpers_scripts_and_typicals() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, z, _) = open("company-agent");
    let dir = kxcore::settings::company_dir().join("Agenten");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("Leser.json"),
        json!({
            "name":"Leser Nord","prompt":"Prüfe das Schema.","perms":{"read":true,"draw":true},
            "tools":["list_pages","run_script","list_typicals"],"typicals":[]
        })
        .to_string(),
    )
    .unwrap();
    let draft = w.company_agent("Leser").unwrap();
    let agent = w.agent_create(draft).unwrap();
    let task = w.ai_new_task(agent).unwrap();
    assert!(w.ai_tool_names(task).contains(&"list_pages".to_string()));
    assert!(!w.ai_tool_names(task).contains(&"get_page".to_string()));
    assert!(w.ai_tool(task, "run_script", &json!({"code":"return kx.list_pages()"})).is_ok());
    assert!(w.ai_tool(task, "run_script", &json!({"code":"return kx.get_page({page:102})"})).is_err());
    let (list, _) = w.ai_tool(task, "list_typicals", &json!({})).unwrap();
    assert_eq!(list["typicals"], json!([]));
    assert_eq!(list["field_devices"], json!([]));
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().parent = Some(task);
    assert!(w.ai_tool(z, "get_page", &json!({"page":102})).is_err());
    assert!(w.company_agent("../Leser").is_err());
}

#[test]
fn a_binding_reloads_external_edits_as_proposals_and_refuses_stale_saves() {
    use kxcore::ai::automation::Binding;
    let _settings = kxcore::settings::SettingsHere::enter();
    let (p, mut w, _, page) = open("script-file");
    w.ai.store_path = Some(p.dir().join("agents.json"));
    let b = Binding { agent: 1, name: "Kontrolle".into(), trigger: "export".into(), proposal: false, code: "console.log('Erste Fassung')".into() };
    w.studio_save(b.clone(), None).unwrap();
    let dir = kxcore::settings::company_dir().join("Automationen");
    assert_eq!(std::fs::read_to_string(dir.join("kloxy.d.ts")).unwrap(), kxcore::ai::script::script_types());
    w.studio_trigger("export", page).unwrap();
    assert!(w.automations.last.contains("Erste Fassung"));
    std::fs::write(dir.join("Kontrolle.ts"), include_str!("scripts/circuit.ts")).unwrap();
    assert!(w.studio_save(b.clone(), Some(b.code.clone())).is_err());
    assert!(w.studio_trigger("export", page).is_err());
    assert!(w.doc.proposal.current.is_some());
    assert!(w.discard_proposal().is_some());
    assert!(w.studio_save(Binding { name: "../ausbruch".into(), ..b }, None).is_err());
}

#[test]
fn a_recording_replays_as_one_undoable_edit() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (project, mut w, _, page) = open("record");
    w.set_view_page(page);
    let before = objects(&w, page);
    assert!(w.automations.toggle_recording().is_none());
    let out = w.studio_command("insert.net", Some("24 V DC (L+ / M)"));
    assert!(out.ok, "{}", out.message);
    let after = objects(&w, page);
    assert!(after > before);
    let code = w.automations.toggle_recording().unwrap();
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert_eq!(objects(&w, page), before);
    w.studio_run(1, &code, page, false).unwrap();
    assert_eq!(objects(&w, page), after);
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert_eq!(objects(&w, page), before);
    assert!(kxcore::exec(&mut w, "edit.redo").ok);
    assert_eq!(objects(&w, page), after);
    w.save().unwrap();
    drop(w);
    let reopened = Workspace::open(project.path());
    assert_eq!(objects(&reopened, page), after);
}

#[test]
fn an_agent_can_offer_a_draft_but_never_installs_it() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, z, _) = open("draft");
    let session = w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap();
    session.mode = Mode::Approve;
    let args = json!({"automation":"Check","code":"console.log(kx.list_pages().length)"});
    w.ai_tool(z, "run_script", &args).unwrap();
    let info = w.studio_info(1).unwrap();
    assert_eq!(info["draft"][1], "Check");
    assert_eq!(info["files"], json!([]));
    assert!(w.studio_info(3).unwrap()["draft"].is_null());
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Auto;
    assert!(w.ai_tool(z, "run_script", &args).is_err());
}

#[test]
fn recording_captures_the_routed_wire_and_escapes_text() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (_p, mut w, _, page) = open("record-wire");
    w.set_view_page(page);
    w.automations.toggle_recording();
    let click = |w: &mut Workspace, x: f64, y: f64| {
        let ev = serde_json::from_value(json!({"page":page,"kind":"down","x":x,"y":y,"tol":1.0,"alt":true})).unwrap();
        w.input(ev);
    };
    assert!(w.studio_command("tool.line", None).ok);
    click(&mut w, 300.0, 400.0);
    click(&mut w, 440.0, 500.0);
    assert!(w.studio_command("tool.text", None).ok);
    click(&mut w, 300.0, 600.0);
    assert!(w.studio_command("tool.text.commit", Some("12\nTeil \"A\"")).ok);
    let script = w.automations.toggle_recording().unwrap();
    assert!(script.contains("kx.draw_wire") && script.contains("kx.add_text"), "{script}");
    let after = objects(&w, page);
    assert!(w.undo());
    assert!(w.undo());
    w.studio_run(1, &script, page, true).unwrap();
    assert_eq!(objects(&w, page), after);
}

#[test]
fn each_trigger_runs_only_its_own_binding_and_can_be_disabled_without_the_file() {
    use kxcore::ai::automation::Binding;
    let _settings = kxcore::settings::SettingsHere::enter();
    let (p, mut w, _, page) = open("triggers");
    w.ai.store_path = Some(p.dir().join("agents.json"));
    for (name, event) in [("A", "save"), ("B", "sheet"), ("C", "export"), ("D", "command:insert.net")] {
        let binding = Binding { agent: 1, name: name.into(), trigger: event.into(), proposal: true, code: format!("console.log('{event}')") };
        w.studio_save(binding, None).unwrap();
    }
    for event in ["export", "sheet", "save", "command:insert.net"] {
        w.studio_trigger(event, page).unwrap();
        assert!(w.automations.last.contains(event));
    }
    let dir = kxcore::settings::company_dir().join("Automationen");
    std::fs::rename(dir.join("A.ts"), dir.join("Renamed.ts")).unwrap();
    assert!(w.studio_trigger("save", page).is_err());
    w.studio_disable("A").unwrap();
    w.studio_trigger("save", page).unwrap();
}
