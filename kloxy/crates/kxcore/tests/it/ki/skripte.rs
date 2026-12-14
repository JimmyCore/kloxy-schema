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
    let mut w = Workspace::open_ewf(p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let last = w.doc.session.as_ref().unwrap().page_list().last().unwrap().0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = last;
    (p, w, z, last)
}

fn objects(w: &Workspace, page: i64) -> usize {
    w.doc.session.as_ref().unwrap().model(page).unwrap().order.len()
}

#[test]
fn a_script_reads_all_sheets_in_one_call() {
    let (_p, mut w, z, _) = open("lesen");
    let code = r#"
const pages = kx.list_pages() as { page: number; title: string }[];
const out: Record<string, number> = {};
for (const p of pages) {
  const v = kx.get_page({ page: p.page, overview: true }) as { devices: unknown[] };
  out[p.title] = v.devices.length;
}
console.log(`${pages.length} Blätter`);
return out;
"#;
    let (v, line) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap();
    let n = w.doc.session.as_ref().unwrap().page_list().len();
    assert_eq!(v["calls"], n + 1, "{v}");
    assert!(v["result"]["Einspeisung"].as_u64().unwrap() > 0, "{v}");
    assert_eq!(v["log"], json!([format!("{n} Blätter")]));
    assert_eq!(line, format!("Skript mit {} Aufrufen", n + 1));
    assert!(w.doc.proposal.current.is_none(), "nur gelesen: kein Vorschlag");
}

#[test]
fn a_script_draws_a_circuit_as_one_step_of_the_proposal() {
    let (_p, mut w, z, last) = open("zeichnen");
    let code = r#"
kx.run_command({ id: "insert.net", target: "24 V DC (L+ / M)" });
const s = kx.place_symbol({ symbol_id: "ETS003", x: 300, y: 700 }) as { tag: string };
const k = kx.place_symbol({ symbol_id: "ETK001", x: 300, y: 500 }) as { tag: string };
kx.connect({ links: [
  { from: "L+", to: `${s.tag}:1` },
  { from: `${s.tag}:2`, to: `${k.tag}:A1` },
  { from: `${k.tag}:A2`, to: "M" },
] });
return { schalter: s.tag, relais: k.tag };
"#;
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

    // an error in the script itself
    let e = w.ai_tool(z, "run_script", &json!({ "code": "const a: = 1;" })).unwrap_err();
    assert!(e.contains("Zeile 1: Syntaxfehler"), "{e}");
}

#[test]
fn a_script_walks_several_sheets_with_open_page() {
    let (_p, mut w, z, last) = open("blaetter");
    let pages: Vec<i64> = w.doc.session.as_ref().unwrap().page_list().iter().map(|p| p.0).filter(|p| (102..=104).contains(p)).collect();
    assert_eq!(pages.len(), 3, "Mehrzweckhalle hat die Blätter 102 bis 104");
    let before: Vec<usize> = pages.iter().map(|p| objects(&w, *p)).collect();
    let code = format!(
        "for (const p of {pages:?}) {{\n  const r = kx.open_page({{ page: p }}) as {{ frame: number[] }};\n  kx.add_text({{ text: `Rev. B ${{p}}`, x: r.frame[0] + 20, y: r.frame[3] - 20 }});\n}}\nreturn kx.open_page({{ page: 1 }});"
    );
    let (v, _) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["calls"], 7, "{v}");
    for (p, n) in pages.iter().zip(&before) {
        let m = w.doc.session.as_ref().unwrap().model(*p).unwrap();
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
    let specs = kxcore::ai::prompt::tool_specs(&w.ai.agents.get(1).unwrap().perms, kxcore::ai::prompt::Role::Solo);
    assert!(specs.iter().any(|s| s.name == "run_script"));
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
