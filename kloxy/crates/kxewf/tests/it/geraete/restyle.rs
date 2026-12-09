//! Redrawing a placed device with another symbol in place (`Session::restyle_symbol`): the project entry stays.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use kxewf::symwrite::{spec_from_file, symbol_bytes};
use kxmodel::{Class, Placement, Role};

/// The first symbol of `kind` in the base library.
fn library_symbol(kind: &str) -> SymbolFile {
    let lib = Library::open(&kxtest::vendor("MacSchema_Data/Symbols.ewl"));
    lib.sectors
        .iter()
        .flat_map(|sec| sec.groups.iter().flat_map(move |g| g.items.iter().map(move |it| (sec, g, it))))
        .filter_map(|(sec, g, it)| SymbolFile::load(&lib.path_of(&sec.code, &g.code, it)).ok())
        .find(|s| s.kind().trim() == kind)
        .unwrap_or_else(|| panic!("no symbol of kind {kind} in the base library"))
}

/// A symbol drawn like a small square, with the pins of the placed device `d` (moved by `shift` if given).
fn square_for(d: &Placement, kind: &str, id: &str, shift: Option<f64>) -> SymbolFile {
    let mut spec = spec_from_file(&library_symbol(kind));
    spec.id = id.into();
    spec.name = "Klemme Quadrat".into();
    spec.raw_stream.clear();
    spec.shapes = None;
    spec.stream = vec!["Rect -4 -4 8 8".into()];
    assert!(spec.pins.len() >= d.pins.len(), "library terminal has fewer pins than the placed one");
    spec.pins.truncate(d.pins.len());
    for (p, have) in spec.pins.iter_mut().zip(&d.pins) {
        p.pt = [have.at[0] - d.at[0], have.at[1] - d.at[1]];
    }
    if let Some(dx) = shift {
        spec.pins[0].pt[0] += dx;
    }
    SymbolFile::parse(&symbol_bytes(&spec)).unwrap()
}

/// The first terminal of strip `-104X2` on sheet 104.
fn first_terminal(s: &Session) -> Placement {
    let m = kxewf::model::sheet(s.doc(104).unwrap());
    m.devices.iter().find(|d| d.class == Class::Terminal && d.role == Role::Main && d.tag().trim_start_matches('-') == "104X2").cloned().expect("first terminal of -104X2")
}

/// The lines `sign`, `ken`, `ans`, `kle` of a device's project entry.
fn entry(s: &Session, d: &Placement) -> Vec<(String, String)> {
    let r = s.project().unwrap().sym(d.placement.expect("placed in the project").as_i64()).cloned().expect("project entry");
    ["sign", "ken", "ans", "kle"].iter().map(|k| (k.to_string(), r.get_str(k).unwrap_or_default().trim().to_string())).collect()
}

#[test]
fn the_first_terminal_of_a_strip_is_redrawn_and_keeps_strip_number_and_wires() {
    let p = kxtest::Projekt::mehrzweckhalle("restyle-first");
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(104).unwrap();
    let old = first_terminal(&s);
    let before = entry(&s, &old);
    let open_before = s.check_connections().unwrap().len();
    let new = square_for(&old, "MKle_X", "TSX001", None);

    let ids = s.restyle_symbol(104, old.symbol, &new).expect("restyled");

    let now = first_terminal(&s);
    assert!(ids.contains(&now.symbol), "the returned ids are those of the redrawn terminal");
    assert_eq!(now.at, old.at, "same place");
    assert_eq!(now.tag(), old.tag(), "same tag");
    assert_eq!(now.pins.iter().map(|p| (p.name.clone(), p.at)).collect::<Vec<_>>(), old.pins.iter().map(|p| (p.name.clone(), p.at)).collect::<Vec<_>>(), "same terminal number and pins");
    let after = entry(&s, &now);
    assert_eq!(after[0].1, "TSX001", "the project knows the new symbol");
    assert_eq!(&after[1..], &before[1..], "strip, terminal name and terminal entry stay");
    assert_eq!(s.check_connections().unwrap().len(), open_before, "every wire stays connected");
    // the strip's following terminals still belong to it
    let m = kxewf::model::sheet(s.doc(104).unwrap());
    let first = now.placement.unwrap().as_i64().to_string();
    let following = m.devices.iter().filter(|d| d.class == Class::Terminal && d.role == Role::Part && d.at[1] == now.at[1] && d.at[0] > now.at[0] && d.at[0] - now.at[0] <= 40.0);
    let masters: Vec<String> = following.map(|d| s.project().unwrap().sym(d.placement.unwrap().as_i64()).and_then(|r| r.get_str("sym")).unwrap_or_default().trim().to_string()).collect();
    assert!(!masters.is_empty() && masters.iter().all(|m| *m == first), "following terminals keep their first one ({first}): {masters:?}");

    s.save().unwrap();
    let mut s2 = Session::open(p.path()).unwrap();
    s2.ensure_loaded(104).unwrap();
    assert_eq!(entry(&s2, &first_terminal(&s2))[0].1, "TSX001", "saved");
}

#[test]
fn another_kind_or_other_pins_are_refused_without_a_change() {
    let p = kxtest::Projekt::mehrzweckhalle("restyle-refuse");
    let mut s = Session::open(p.path()).unwrap();
    s.ensure_loaded(104).unwrap();
    let old = first_terminal(&s);
    let bytes = s.doc(104).unwrap().to_bytes();
    let motor = library_symbol("MGer_M");
    let e = s.restyle_symbol(104, old.symbol, &motor).unwrap_err();
    assert!(e.contains("andere Art"), "{e}");
    let moved = square_for(&old, "MKle_X", "TSX002", Some(10.0));
    let e = s.restyle_symbol(104, old.symbol, &moved).unwrap_err();
    assert!(e.contains("Anschlüsse"), "{e}");
    assert!(s.doc(104).unwrap().to_bytes() == bytes, "nothing changed");
}
