//! Symbol roles (`kxsdk::symbols::roles`): terminal tool, quick choice, field feeder and the AI tool `place_field_feeder` place
//! the same terminal, the one the company standard chose for the role; `term.standard` redraws the terminals already
//! placed with it. On the sample project Mehrzweckhalle Nord with an own company folder.

use kxagents::agents::Store;
use kxcore::symbols::SymbolBook;
use kxcore::Workspace;
use kxmodel::{Class, Role};
use serde_json::json;
use std::path::{Path, PathBuf};

/// Company library "Firma Probe": the terminals of Firma Elektro with a larger frame (10 instead of 8 pt), so the page
/// shows which family was placed.
fn probe_library(company: &Path) -> PathBuf {
    let mut groups: Vec<_> = kxsdk::library::electrical::groups().into_iter().filter(|g| g.code == "X").collect();
    for g in &mut groups {
        for (_, s) in &mut g.symbols {
            s.id = s.id.replacen("FE", "PR", 1);
            s.frame = [-5.0, -5.0, 10.0, 10.0];
        }
    }
    kxewf::symwrite::write_library(&company.join("Symbole"), "Firma Probe", ("PR", "Firma Probe"), &groups).unwrap()
}

/// Mehrzweckhalle Nord with the libraries Firma Elektro and Firma Probe in the project's own company folder (hold the
/// mark and the copy for the whole test).
fn open(tag: &str) -> (Workspace, kxcore::projdata::CompanyDirHere, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let company = p.firma();
    let firma = kxcore::projdata::CompanyDirHere::enter(&company);
    let elektro = kxsdk::library::electrical::create_electro_library(&company).unwrap();
    let probe = probe_library(&company);
    let w = open_with(p.path(), SymbolBook::load(&[elektro, probe]));
    (w, firma, p)
}

/// The schematic at `path` with the symbol book `book` and no AI store.
fn open_with(path: &Path, book: SymbolBook) -> Workspace {
    let mut w = Workspace::open_ewf(path);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w.ai.agents = Store::default();
    w.ai.store_path = None;
    w.ai.tasks_dir = None;
    w.doc.book = book;
    w
}

/// The company standard chooses the terminals of Firma Probe.
fn choose_probe_terminals(w: &mut Workspace) {
    let mut std = w.doc.std_get().standard;
    for (role, id) in [("klemme.erste", "PRX001"), ("klemme.folgende", "PRX002"), ("klemme.n", "PRX003"), ("klemme.pe", "PRX004")] {
        std.symbol_roles.insert(role.into(), id.into());
    }
    w.doc.std_save(std, "Klemmen Probe").unwrap();
}

/// Frame widths of the terminals placed on the page since object `from`.
fn terminal_widths(w: &Workspace, page: i64, from: usize) -> Vec<f64> {
    let doc = w.doc.session.as_ref().unwrap().doc(page).unwrap();
    doc.objects[from..].iter().filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().ends_with("Kle_X"))).filter_map(|o| o.raw_nums("rect").map(|r| r[2])).collect()
}

/// Library symbol, tag, terminal name and place of every terminal of the project, on either store.
fn terminals(w: &mut Workspace) -> Vec<(String, String, String, [f64; 2])> {
    let pages = w.doc.page_nums();
    if let Some(s) = w.doc.session.as_mut() {
        for page in &pages {
            s.ensure_loaded(*page).unwrap();
        }
    }
    let devs = w.doc.devices();
    let mut out = Vec::new();
    for page in pages {
        let m = w.doc.model(page).unwrap();
        for d in m.devices.iter().filter(|d| d.class == Class::Terminal) {
            let symbol = d.placement.and_then(|p| devs.placement(p).map(|i| i.symbol.clone())).unwrap_or_default();
            let first = if d.role == Role::Main { d.tag() } else { String::new() };
            out.push((symbol, first, d.pins.first().map(|p| p.name.clone()).unwrap_or_default(), d.at));
        }
    }
    out
}

#[test]
fn terminal_tool_quick_choice_and_ai_feeder_set_the_terminal_of_the_standard() {
    let (mut w, _firma, _p) = open("rollen-werkzeuge");

    // without a choice: the terminals of Firma Elektro, the same everywhere
    let r = kxcore::exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    assert_eq!(r.ghost.as_deref(), Some("FEX001"), "terminal tool");
    assert!(kxcore::exec(&mut w, "tool.select").ok);
    let quick = w.doc.book.quick(false);
    assert_eq!(quick.iter().find(|h| h.label == "Klemme").map(|h| h.id.as_str()), Some("FEX001"), "quick choice");
    assert_eq!(w.doc.book.role("klemme.pe").unwrap().id, "FEX004");

    // the company standard chooses the terminals of Firma Probe
    let mut std = w.doc.std_get().standard;
    std.symbol_roles.insert("klemme.erste".into(), "prx001".into());
    std.symbol_roles.insert("klemme.folgende".into(), "PRX002".into());
    std.symbol_roles.insert("gibt.es.nicht".into(), "PRX002".into());
    let saved = w.doc.std_save(std, "Klemmen Probe").unwrap();
    assert_eq!(saved.standard.symbol_roles.get("klemme.erste").map(String::as_str), Some("PRX001"), "saved in upper case");
    assert!(!saved.standard.symbol_roles.contains_key("gibt.es.nicht"), "unknown roles are dropped");

    let r = kxcore::exec(&mut w, "tool.terminal");
    assert_eq!(r.ghost.as_deref(), Some("PRX001"), "terminal tool after the standard");
    assert!(kxcore::exec(&mut w, "tool.select").ok);
    let quick = w.doc.book.quick(false);
    assert_eq!(quick.iter().find(|h| h.label == "Klemme").map(|h| h.id.as_str()), Some("PRX001"), "quick choice after the standard");
    // a newly loaded symbol book reads the choice from the company folder
    let paths: Vec<PathBuf> = w.doc.book.libraries().iter().map(|l| l.root.clone()).collect();
    assert_eq!(SymbolBook::load(&paths).role("klemme.folgende").unwrap().id, "PRX002");

    // the AI places a field feeder: terminals of Firma Probe (frame 10 pt)
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 104;
    w.doc.session.as_mut().unwrap().ensure_loaded(104).unwrap();
    let before = w.doc.session.as_ref().unwrap().doc(104).unwrap().objects.len();
    let (v, line) = w.ai_tool(z, "place_field_feeder", &json!({"device": "FÃ¼hler PT100", "x": 1160})).unwrap();
    assert!(line.starts_with("Feldabgang"), "{line}");
    let widths = terminal_widths(&w, 104, before);
    assert_eq!(widths.len(), v["terminals"].as_array().unwrap().len(), "{v}");
    assert!(!widths.is_empty() && widths.iter().all(|x| *x == 10.0), "terminals of Firma Probe: {widths:?}");
    w.discard_proposal();
}

#[test]
fn placed_terminals_are_redrawn_with_the_standard_in_one_undo_step() {
    let (mut w, _firma, _p) = open("rollen-umstellen");
    let before = terminals(&mut w);
    assert!(before.iter().any(|t| !t.0.starts_with("PRX")), "the sample has terminals of another family: {before:?}");
    let bytes: Vec<Vec<u8>> = {
        let s = w.doc.session.as_ref().unwrap();
        s.page_list().iter().map(|p| s.doc(p.0).map(|d| d.to_bytes()).unwrap_or_default()).collect()
    };
    let open_before = w.doc.session.as_mut().unwrap().check_connections().unwrap().len();
    choose_probe_terminals(&mut w);

    let r = kxcore::exec(&mut w, "term.standard");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains(&format!("{} Klemmen", before.len())), "every terminal redrawn: {}", r.message);

    let after = terminals(&mut w);
    assert_eq!(after.len(), before.len());
    for (b, a) in before.iter().zip(&after) {
        assert_eq!((&b.1, &b.2, b.3), (&a.1, &a.2, a.3), "tag, terminal name and place stay");
        // a known terminal (Firma Elektro, base library) becomes its counterpart in Firma Probe: a PE symbol stays PE,
        // whatever its number
        let known = ["FEX001", "FEX002", "FEX003", "FEX004", "ETX001", "ETX002", "ETX004"];
        let want = match (b.1.is_empty(), a.2.as_str()) {
            _ if known.contains(&b.0.as_str()) => format!("PRX{}", &b.0[3..]),
            (false, _) => "PRX001".into(),
            (true, "PE") => "PRX004".into(),
            (true, "N") => "PRX003".into(),
            _ => "PRX002".into(),
        };
        assert_eq!(a.0, want, "terminal {} {} ({}) gets the symbol of its role", b.1, b.2, b.0);
    }
    assert_eq!(w.doc.session.as_mut().unwrap().check_connections().unwrap().len(), open_before, "every wire stays connected");

    let again = kxcore::exec(&mut w, "term.standard");
    assert!(again.ok && again.message.contains("schon"), "{}", again.message);

    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    let s = w.doc.session.as_ref().unwrap();
    let undone: Vec<Vec<u8>> = s.page_list().iter().map(|p| s.doc(p.0).map(|d| d.to_bytes()).unwrap_or_default()).collect();
    assert!(undone == bytes, "one undo step brings every page back");
    assert_eq!(terminals(&mut w), before, "and the project entries");
}

#[test]
fn the_ai_redraws_the_terminals_through_run_command() {
    let (mut w, _firma, _p) = open("rollen-ki");
    choose_probe_terminals(&mut w);
    let z = w.ai_new_task(1).unwrap();
    w.ai.sessions.iter_mut().find(|s| s.id == z).unwrap().ctx_page = 104;
    let (_, line) = w.ai_tool(z, "run_command", &json!({"id": "term.standard"})).unwrap_or_else(|e| panic!("{e}"));
    assert!(line.contains("Klemmen"), "{line}");
    assert!(terminals(&mut w).iter().all(|t| t.0.starts_with("PRX")), "every terminal in the standard");
    w.discard_proposal();
    assert!(terminals(&mut w).iter().any(|t| !t.0.starts_with("PRX")), "discarding takes it back");
}

/// The terminals of a kloxy schematic are redrawn as those of its original: the same symbols, tags, names and places, the
/// same answer, one undo step back to the start.
#[test]
fn placed_terminals_are_redrawn_with_the_standard_on_a_kloxy_schematic_as_on_its_original() {
    let (mut ewf, _firma, p) = open("rollen-kloxy");
    assert!(kxcore::exec(&mut ewf, "file.tokloxy").ok);
    let libraries: Vec<PathBuf> = ewf.doc.book.libraries().iter().map(|l| l.root.clone()).collect();
    let mut k = open_with(&p.path().with_extension("kxs"), SymbolBook::load(&libraries));
    let start = terminals(&mut k);
    assert_eq!(start, terminals(&mut ewf));
    choose_probe_terminals(&mut ewf);
    choose_probe_terminals(&mut k);

    let (a, b) = (kxcore::exec(&mut ewf, "term.standard"), kxcore::exec(&mut k, "term.standard"));
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
    assert_eq!(b.message, a.message);
    assert_eq!(terminals(&mut k), terminals(&mut ewf), "the same symbols, tags, names and places");
    assert!(terminals(&mut k).iter().all(|t| t.0.starts_with("PRX")), "every terminal in the standard");
    let again = kxcore::exec(&mut k, "term.standard");
    assert!(again.ok && again.message.contains("schon"), "{}", again.message);

    assert!(kxcore::exec(&mut k, "edit.undo").ok);
    assert_eq!(terminals(&mut k), start, "one undo step brings every terminal back");
    assert!(!k.flags().can_undo);
}
