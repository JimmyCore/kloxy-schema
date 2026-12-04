//! Rollen der Symbole (`msproject::roles`, Plan `docs/symbolbibliothek-plan.md` S2): Klemmen-Werkzeug, Schnellauswahl,
//! Feldabgang und das KI-Werkzeug `place_field_feeder` setzen dieselbe Klemme, und zwar die, die der Firmenstandard
//! für die Rolle gewählt hat. Am Beispielprojekt Mehrzweckhalle Nord, mit eigenem Firmenordner (eigener Prozess: der
//! Firmenordner gilt für das ganze Programm).

use mscore::ai::agents::Store;
use mscore::symbols::SymbolBook;
use mscore::Workspace;
use serde_json::json;
use std::path::{Path, PathBuf};

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap() {
        let e = e.unwrap();
        let to = dst.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to);
        } else {
            std::fs::copy(e.path(), to).unwrap();
        }
    }
}

/// Firmenbibliothek „Firma Probe“: dieselben Klemmen wie Firma Elektro, aber mit grösserem Rahmen (10 statt 8 pt),
/// damit man auf dem Blatt sieht, welche Familie gesetzt wurde.
fn probe_library(company: &Path) -> PathBuf {
    let mut groups: Vec<_> = msproject::elektrosymbols::groups().into_iter().filter(|g| g.code == "X").collect();
    for g in &mut groups {
        for (_, s) in &mut g.symbols {
            s.id = s.id.replacen("FE", "PR", 1);
            s.frame = [-5.0, -5.0, 10.0, 10.0];
        }
    }
    msformat::symwrite::write_library(&company.join("Symbole"), "Firma Probe", ("PR", "Firma Probe"), &groups).unwrap()
}

fn mehrzweckhalle(company: &Path) -> Workspace {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3");
    let dir = company.join("projekt");
    copy_dir(&src.join("Mehrzweckhalle_Nord.ewf"), &dir.join("Mehrzweckhalle_Nord.ewf"));
    std::fs::copy(src.join("Mehrzweckhalle_Nord.schemagpt.json"), dir.join("Mehrzweckhalle_Nord.schemagpt.json")).unwrap();
    let mut w = Workspace::open(&dir.join("Mehrzweckhalle_Nord.ewf"));
    assert!(w.is_open(), "{:?}", w.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w
}

/// Rahmenbreiten der Klemmen, die seit Objekt `from` auf dem Blatt gesetzt wurden.
fn terminal_widths(w: &Workspace, page: i64, from: usize) -> Vec<f64> {
    let doc = w.session.as_ref().unwrap().doc(page).unwrap();
    doc.objects[from..].iter().filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().ends_with("Kle_X"))).filter_map(|o| o.raw_nums("rect").map(|r| r[2])).collect()
}

#[test]
fn terminal_tool_quick_choice_and_ai_feeder_set_the_terminal_of_the_standard() {
    let company = std::env::temp_dir().join(format!("mscore-rollen-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&company);
    mscore::projdata::set_company_dir(Some(company.clone()));
    let elektro = msproject::elektrosymbols::create_electro_library(&company).unwrap();
    let probe = probe_library(&company);
    let mut w = mehrzweckhalle(&company);
    w.book = SymbolBook::load(&[elektro, probe]);

    // ohne Wahl: die Klemmen der Firma Elektro, überall dieselben
    let r = mscore::exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.ghost.as_deref(), Some("FEX001"), "Klemmen-Werkzeug");
    assert!(mscore::exec(&mut w, "tool.select").ok);
    let quick = w.book.quick(false);
    assert_eq!(quick.iter().find(|h| h.label == "Klemme").map(|h| h.id.as_str()), Some("FEX001"), "Schnellauswahl");
    assert_eq!(w.book.role("klemme.pe").unwrap().id, "FEX004");

    // der Firmenstandard wählt die Klemmen der Firma Probe
    let mut std = w.std_get().standard;
    std.symbol_roles.insert("klemme.erste".into(), "prx001".into());
    std.symbol_roles.insert("klemme.folgende".into(), "PRX002".into());
    std.symbol_roles.insert("gibt.es.nicht".into(), "PRX002".into());
    let saved = w.std_save(std, "Klemmen Probe").unwrap();
    assert_eq!(saved.standard.symbol_roles.get("klemme.erste").map(String::as_str), Some("PRX001"), "in Grossschrift gespeichert");
    assert!(!saved.standard.symbol_roles.contains_key("gibt.es.nicht"), "unbekannte Rollen fallen weg");

    let r = mscore::exec(&mut w, "tool.terminal");
    assert_eq!(r.ghost.as_deref(), Some("PRX001"), "Klemmen-Werkzeug nach dem Standard");
    assert!(mscore::exec(&mut w, "tool.select").ok);
    let quick = w.book.quick(false);
    assert_eq!(quick.iter().find(|h| h.label == "Klemme").map(|h| h.id.as_str()), Some("PRX001"), "Schnellauswahl nach dem Standard");
    // ein neu geladenes Symbolbuch liest die Wahl aus dem Firmenordner
    let paths: Vec<PathBuf> = w.book.libraries().iter().map(|l| l.root.clone()).collect();
    assert_eq!(SymbolBook::load(&paths).role("klemme.folgende").unwrap().id, "PRX002");

    // die KI setzt einen Feldabgang: Klemmen der Firma Probe (Rahmen 10 pt)
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 104;
    w.session.as_mut().unwrap().ensure_loaded(104).unwrap();
    let before = w.session.as_ref().unwrap().doc(104).unwrap().objects.len();
    let (v, line) = w.ai_tool(z, "place_field_feeder", &json!({"device": "Fühler PT100", "x": 1160})).unwrap();
    assert!(line.starts_with("Feldabgang"), "{line}");
    let widths = terminal_widths(&w, 104, before);
    assert_eq!(widths.len(), v["terminals"].as_array().unwrap().len(), "{v}");
    assert!(!widths.is_empty() && widths.iter().all(|x| *x == 10.0), "Klemmen der Firma Probe: {widths:?}");
    w.discard_proposal();

    mscore::projdata::set_company_dir(None);
    let _ = std::fs::remove_dir_all(&company);
}
