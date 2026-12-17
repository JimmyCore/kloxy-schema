//! The company libraries the program builds: written as EWF library folders, every symbol reads back as the definition
//! it was built from.

use kxewf::library::SymbolFile;
use kxmodel::library::{Library, LibraryContent};
use kxmodel::symbol::SymbolDefinition;
use std::cell::RefCell;
use std::path::{Path, PathBuf};

thread_local! {
    static WRITTEN: RefCell<Vec<(PathBuf, LibraryContent)>> = const { RefCell::new(Vec::new()) };
}

/// Writes like the program and keeps what was handed over, to compare with the files.
fn keep(dir: &Path, lib: &LibraryContent) -> std::io::Result<PathBuf> {
    let root = kxadapter::ewf::write_library(dir, lib)?;
    WRITTEN.with(|w| w.borrow_mut().push((root.clone(), lib.clone())));
    Ok(root)
}

/// The definition read from the file of every symbol of `lib`, next to the one it was built from (stamps aside).
fn read_back(root: &Path, lib: &LibraryContent) -> Vec<(SymbolDefinition, SymbolDefinition)> {
    lib.symbols()
        .map(|(group, item, def)| {
            let path = root.join(&lib.sector.0).join(group).join(format!("{item}.ews"));
            let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let read = kxadapter::ewf::read_symbol(&bytes).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let built = SymbolDefinition { id: lib.id_of(group, item), ..def.clone() };
            (SymbolDefinition { stamp: 0, ..built }, SymbolDefinition { stamp: 0, ..read })
        })
        .collect()
}

#[test]
fn every_built_symbol_keeps_its_model() {
    let t = kxtest::Temp::new("kxadapter-company-libs");
    let dir = t.path();
    WRITTEN.with(|w| w.borrow_mut().clear());
    kxsdk::api::library::electrical::create_electro_library(dir, keep).unwrap();
    kxsdk::api::library::field::create_company_library(dir, keep).unwrap();
    kxsdk::api::library::plc::ensure_library(dir, kxplc::Catalog::bundled(), keep).unwrap();
    let written = WRITTEN.with(|w| w.take());
    assert_eq!(written.iter().map(|(_, l)| l.name.as_str()).collect::<Vec<_>>(), ["Firma Elektro", "Firma HLK", "Firma SPS"]);
    let mut total = 0;
    for (root, lib) in &written {
        for (built, read) in read_back(root, lib) {
            assert_eq!(read, built, "{}", built.id);
            total += 1;
        }
    }
    assert!(total >= 190, "{total} symbols");
}

#[test]
fn the_box_library_keeps_every_pin_of_the_old_symbols() {
    let old = Library::open(&kxtest::vendor("MacSchema_Data/Symbols.ewl"));
    let t = kxtest::Temp::new("kxadapter-boxes");
    WRITTEN.with(|w| w.borrow_mut().clear());
    let rep = kxsdk::api::library::boxes::build(t.path(), &old, kxadapter::ewf::read_library_symbol, keep).unwrap();
    assert!(rep.pairs.len() >= 10, "{:?}", rep.pairs.len());
    assert_eq!((rep.new_devices, rep.terminals, rep.cables), (8, 12, 7));
    assert!(rep.pairs.iter().all(|p| !p.from.starts_with("ETX") && !p.from.starts_with("ETW")), "terminals and cables are not swapped automatically");
    // special motor, star-delta and resistor to motor (pins at the sides) stay in the old style
    for id in ["ETM006", "ETM017", "ETM018"] {
        assert!(rep.skipped.iter().any(|s| s.0 == id), "{id} should be skipped: {:?}", rep.skipped);
    }
    let new = Library::open(&rep.root);
    let load = |l: &Library, id: &str| SymbolFile::load(&l.find(id).unwrap_or_else(|| panic!("{id} missing"))).unwrap();
    for m in &rep.pairs {
        let (o, n) = (load(&old, &m.from), load(&new, &m.to));
        assert_eq!(o.pins(), n.pins(), "pins {} → {}", m.from, m.to);
        assert_eq!(o.kind().trim(), n.kind().trim(), "kind {} → {}", m.from, m.to);
        assert_eq!(o.name(), n.name());
    }
    // cable cores: drawing and pin like the original
    for (old_id, new_id) in [("ETW001", "FKW001"), ("ETW002", "FKW002"), ("ETW005", "FKW005")] {
        let (o, n) = (load(&old, old_id), load(&new, new_id));
        assert_eq!((o.pins(), o.kind().trim(), o.frame()), (n.pins(), n.kind().trim(), n.frame()), "{new_id}");
    }
    let written = WRITTEN.with(|w| w.take());
    for (root, lib) in &written {
        for (built, read) in read_back(root, lib) {
            assert_eq!(read, built, "{}", built.id);
        }
    }
}

/// Coils and contacts of Firma Elektro link like those of EWF: every contact with the tag of the coil takes the matching
/// place in the contact mirror, also after saving.
#[test]
fn coils_and_contacts_of_the_company_library_link() {
    use kxewf::session::xref::{library_slots, master_of, que_slots};
    let p = kxtest::Projekt::mehrzweckhalle("company-coil");
    let lib = Library::open(&kxsdk::api::library::electrical::create_electro_library(&p.dir().join("firma"), kxadapter::ewf::write_library).unwrap());
    let load = |id: &str| SymbolFile::load(&lib.find(id).unwrap()).unwrap();
    assert_eq!(library_slots(&load("FEK004")), vec![("NS_0".to_string(), vec!["11".to_string(), "12".into(), "14".into()]), ("NS_0".to_string(), vec!["21".to_string(), "22".into(), "24".into()])]);
    let mut s = kxewf::session::Session::open(p.path()).unwrap();
    let page = 104;
    s.ensure_loaded(page).unwrap();
    let sym_of = |s: &kxewf::session::Session, ids: Vec<kxmodel::ElementId>| s.model(page).unwrap().placement_of(ids).unwrap().as_i64();
    let mut place = |id: &str, x: f64, tag: &str| {
        let r = s.place_symbol(page, &load(id), [x, 600.0], Some(tag)).unwrap_or_else(|| panic!("{id} not placed"));
        sym_of(&s, r)
    };
    let coil = place("FEK002", 1300.0, "-K90");
    let contacts = [place("FE1004", 1400.0, "-K90"), place("FE1001", 1500.0, "-K90"), place("FE1002", 1560.0, "-K90")];
    let relay = place("FEK004", 1300.0, "-K91");
    let change = place("FE1003", 1620.0, "-K91");
    let check = |p: &kxewf::project::Project| {
        for c in contacts {
            assert_eq!(master_of(p.sym(c).unwrap()), Some(coil), "contact {c} on the coil");
        }
        let slots = que_slots(p.sym(coil).unwrap());
        assert_eq!(slots.len(), 5, "{slots:?}");
        assert!(slots.iter().all(|(_, c)| c.is_some()), "every place taken: {slots:?}");
        assert_eq!(master_of(p.sym(change).unwrap()), Some(relay));
        assert_eq!(que_slots(p.sym(relay).unwrap()).iter().filter(|(_, c)| *c == Some(change)).count(), 1);
    };
    check(s.project().unwrap());
    s.save().unwrap();
    let again = kxewf::session::Session::open(p.path()).unwrap();
    check(again.project().unwrap());
}
