//! Skripte der KI (Etappe E4): `run_script` an Kopien von Mehrzweckhalle Nord, ohne Modell. Ein Skript liest und
//! zeichnet in einem Aufruf, ist ein Schritt des Vorschlags, nimmt bei einem Abbruch alles zurück und nennt die Zeile.

use kxtest::Projekt;
use mscore::ai::agents::Store;
use mscore::ai::flow::Mode;
use mscore::Workspace;
use serde_json::json;

/// Arbeitskopie (als `_p` halten), der Kern darauf und ein Auftrag auf dem letzten Blatt (leer, «Sicherheitskette»).
fn open(tag: &str) -> (Projekt, Workspace, u64, i64) {
    let p = Projekt::mehrzweckhalle(&format!("script-{tag}"));
    let mut w = Workspace::open(p.path());
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = Some(p.dir().join("auftraege"));
    let last = w.session.as_ref().unwrap().page_list().last().unwrap().0;
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = last;
    (p, w, z, last)
}

fn objects(w: &Workspace, page: i64) -> usize {
    w.session.as_ref().unwrap().model(page).unwrap().order.len()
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
    let n = w.session.as_ref().unwrap().page_list().len();
    assert_eq!(v["calls"], n + 1, "{v}");
    assert!(v["result"]["Einspeisung"].as_u64().unwrap() > 0, "{v}");
    assert_eq!(v["log"], json!([format!("{n} Blätter")]));
    assert_eq!(line, format!("Skript mit {} Aufrufen", n + 1));
    assert!(w.ai.proposal.is_none(), "nur gelesen: kein Vorschlag");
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
    // was das Skript als Ganzes tat, steht unter changes wie bei jedem Werkzeug
    assert!(v["changes"].as_array().is_some_and(|c| c.len() > 5), "{v}");
    assert!(w.ai.proposal.is_some(), "im Vorschlag");
    assert!(w.gate_state().is_ok(), "Prüf-Tor frei: {:?}", w.gate_state());
    // Verwerfen nimmt das ganze Skript zurück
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
    assert!(w.ai.proposal.is_none(), "kein leerer Vorschlag");

    // eine Regel: neben dem Blatt gibt es keinen Platz; das Werkzeug wirft, das Skript bricht auf seiner Zeile ab
    let code = "kx.place_symbol({ symbol_id: \"ETK001\", x: 300, y: 500 });\nkx.place_symbol({ symbol_id: \"ETK001\", x: 5000, y: 500 });";
    let e = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap_err();
    assert!(e.contains("Zeile 2: place_symbol: "), "{e}");
    assert_eq!(objects(&w, last), n);

    // ein Fehler im Skript selbst
    let e = w.ai_tool(z, "run_script", &json!({ "code": "const a: = 1;" })).unwrap_err();
    assert!(e.contains("Zeile 1: Syntaxfehler"), "{e}");
}

#[test]
fn a_script_only_has_tools_that_stay_in_the_proposal() {
    let (_p, mut w, z, _) = open("werkzeuge");
    let code = "return [typeof kx.connect, typeof kx.run_command, typeof kx.import_symbols, typeof kx.export_lists, typeof kx.ask_user, typeof kx.run_script];";
    let (v, _) = w.ai_tool(z, "run_script", &json!({ "code": code })).unwrap();
    assert_eq!(v["result"], json!(["function", "function", "undefined", "undefined", "undefined", "undefined"]));
    // im Modus Fragen wird nichts gezeichnet, auch nicht über ein Skript
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().mode = Mode::Ask;
    assert!(w.ai_tool(z, "run_script", &json!({ "code": "return 1;" })).unwrap_err().contains("wird nichts gezeichnet"));
    let specs = mscore::ai::prompt::tool_specs(&w.ai.agents.get(1).unwrap().perms, mscore::ai::prompt::Role::Solo);
    assert!(specs.iter().any(|s| s.name == "run_script"));
}

/// Die Typdatei der Skripte steht in `docs/kloxy.d.ts` und folgt den Registern. Neu schreiben:
/// `KX_TYPEN_SCHREIBEN=1 cargo test -p mscore --test ai_script`.
#[test]
fn the_type_file_follows_the_registers() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../docs/kloxy.d.ts");
    let now = mscore::ai::script::script_types();
    assert!(now.contains("  connect(args: {\n") && now.contains("  run_command(args: {\n"), "{now}");
    assert!(!now.contains("import_symbols(") && !now.contains("run_script(") && !now.contains("ask_user("));
    if std::env::var_os("KX_TYPEN_SCHREIBEN").is_some() {
        std::fs::write(&path, &now).unwrap();
    }
    let file = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
    assert!(file == now, "docs/kloxy.d.ts ist veraltet: KX_TYPEN_SCHREIBEN=1 cargo test -p mscore --test ai_script");
}
