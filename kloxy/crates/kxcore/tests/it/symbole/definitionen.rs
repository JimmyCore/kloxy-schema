//! Symbol definitions next to the libraries: the editor keeps them current, `sym.convert` writes them, and a definition
//! is placed before the symbol file of the same id.

use kxcore::symbol_edit::{self as se, SaveInput};
use kxcore::symbols::{library_paths, SymbolBook};
use kxcore::{exec_arg, Workspace};
use kxkxp::library::Library as Definitions;
use std::path::{Path, PathBuf};

/// A temporary company folder and its library.
fn company(tag: &str) -> (kxtest::Temp, PathBuf) {
    let company = kxtest::Temp::new(tag);
    let lib = kxsdk::api::library::field::create_company_library(company.path(), kxadapter::ewf::write_library).unwrap();
    (company, lib)
}

fn open(tag: &str, lib: &Path) -> (Workspace, kxtest::Projekt) {
    let proj = kxtest::Projekt::mehrzweckhalle(&format!("symbol-def-{tag}"));
    let mut w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let mut paths = library_paths();
    paths.push(lib.to_path_buf());
    w.doc.book = SymbolBook::load(&paths);
    (w, proj)
}

fn copy_of(lib: &Path, source: &str, name: &str) -> SaveInput {
    SaveInput { name: name.into(), source: source.into(), library: lib.display().to_string(), ..Default::default() }
}

#[test]
fn the_editor_keeps_the_definition_next_to_the_library_current() {
    let (company, lib) = company("editor");
    let _firma = kxcore::projdata::CompanyDirHere::enter(company.path());
    let (mut w, _p) = open("editor", &lib);
    let twin = Definitions::twin_of(&lib);
    assert!(!twin.dir.exists(), "no definitions before the first save");
    let saved = se::save_selection(&mut w, &copy_of(&lib, "FHB002", "Probe")).unwrap();
    let def = twin.get(&saved.id).expect("the saved symbol has a definition").unwrap();
    assert_eq!((def.id.as_str(), def.name.as_str()), (saved.id.as_str(), "Probe"));
    // changing the symbol changes the definition
    se::edit_symbol(&mut w, &se::EditInput { id: saved.id.clone(), library: lib.display().to_string(), name: Some("Umbenannt".into()), ..Default::default() }).unwrap();
    assert_eq!(twin.get(&saved.id).unwrap().unwrap().name, "Umbenannt");
    // the book places the definition
    assert_eq!(w.doc.book.lookup()(&saved.id).unwrap().name(), "Umbenannt");
    // deleting the symbol deletes its definition
    let r = exec_arg(&mut w, "sym.edit", Some(&format!("aktion=loeschen;id={};bibliothek={}", saved.id, lib.display())));
    assert!(r.ok, "{}", r.message);
    assert!(twin.get(&saved.id).is_none());
}

#[test]
fn port_names_follow_a_move_and_failed_writes_keep_the_original() {
    use kxsdk::api::principle::ports::PortTable;
    let (company, lib) = company("port-move");
    let _firma = kxcore::projdata::CompanyDirHere::enter(company.path());
    let (mut w, _p) = open("port-move", &lib);
    let dir = lib.parent().unwrap();
    let source = "FHP001";
    let input = se::EditInput { library: lib.display().to_string(), id: source.into(), group: Some("Z".into()), ..Default::default() };
    let before = PortTable::load_for_edit(dir).unwrap();
    assert!(!before.names(source).is_empty());
    let blocked = dir.join("ports.json.tmp");
    std::fs::create_dir(&blocked).unwrap();
    assert!(se::edit_symbol(&mut w, &input).unwrap_err().contains("ports.json"));
    assert!(se::delete_symbol(&mut w, source, &input.library, true).unwrap_err().contains("ports.json"));
    assert!(w.doc.book.find(source).is_some());
    assert_eq!(PortTable::load_for_edit(dir).unwrap(), before);
    std::fs::remove_dir(&blocked).unwrap();
    let moved = se::edit_symbol(&mut w, &input).unwrap();
    assert_eq!(moved.id, "FHZ101");
    let after = PortTable::load_for_edit(dir).unwrap();
    assert_eq!(after.names(&moved.id), before.names(source));
    assert!(after.names(source).is_empty());
    se::delete_symbol(&mut w, &moved.id, &input.library, true).unwrap();
    assert!(PortTable::load_for_edit(dir).unwrap().names(&moved.id).is_empty());
}

#[test]
fn a_definition_is_placed_before_the_symbol_file_of_the_same_id() {
    let (company, lib) = company("wins");
    let _firma = kxcore::projdata::CompanyDirHere::enter(company.path());
    let (w, _p) = open("wins", &lib);
    let before = w.doc.book.lookup()("FHB002").expect("in the library");
    let mut def = kxadapter::ewf::definition_of(&before).unwrap();
    def.name = "Nur als Definition".into();
    def.stamp = 0;
    Definitions::twin_of(&lib).put(&def).unwrap();
    let after = w.doc.book.lookup()("FHB002").unwrap();
    assert_eq!(after.name(), "Nur als Definition");
    assert_ne!(before.name(), after.name());
}

#[test]
fn sym_convert_writes_definitions_of_the_named_or_every_company_library() {
    let (company, lib) = company("convert");
    let _firma = kxcore::projdata::CompanyDirHere::enter(company.path());
    let (mut w, _p) = open("convert", &lib);
    assert!(kxcore::commands::spec("sym.convert").is_some());
    // a library that does not exist
    let r = exec_arg(&mut w, "sym.convert", Some(&company.join("Gibt es nicht.ewl").display().to_string()));
    assert!(!r.ok && r.message.contains("gibt es nicht"), "{}", r.message);
    // every company library: the symbol files stay, each symbol has a definition
    let r = exec_arg(&mut w, "sym.convert", None);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("Definitionen abgelegt") && r.message.contains("Symboldateien bleiben"), "{}", r.message);
    let ids = Definitions::twin_of(&lib).ids();
    let in_library: Vec<String> =
        kxmodel::library::Library::open(&lib).sectors.iter().flat_map(|s| s.groups.iter().flat_map(move |g| g.items.iter().map(move |i| format!("{}{}{i}", s.code, g.code)))).collect();
    assert!(!ids.is_empty());
    for id in &in_library {
        assert!(ids.contains(id), "{id} has a definition");
        assert!(kxmodel::library::Library::open(&lib).find(id).is_some(), "{id} keeps its symbol file");
    }
    // again by name: the same result
    let r = exec_arg(&mut w, "sym.convert", Some(&lib.display().to_string()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(Definitions::twin_of(&lib).ids(), ids);
}

#[test]
fn sym_convert_without_a_company_library_says_so() {
    let company = kxtest::Temp::new("no-library");
    let _firma = kxcore::projdata::CompanyDirHere::enter(company.path());
    let proj = kxtest::Projekt::mehrzweckhalle("symbol-def-none");
    let mut w = Workspace::open(proj.path());
    let r = exec_arg(&mut w, "sym.convert", None);
    assert!(!r.ok && r.message.contains("Keine Firmenbibliothek"), "{}", r.message);
}
