//! Drawing a placed device at another size (`Session::scale_device`): the drawing is a scaled copy, the wires follow.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use kxmodel::scale::{steps, GRID};
use kxmodel::Placement;
use std::sync::Arc;

const PAGE: i64 = 102;

fn open(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("scale-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    s.ensure_loaded(PAGE).unwrap();
    let lib = kxtest::vendor("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl");
    s.symbol_lookup = Some(Arc::new(move |id: &str| Library::open(&lib).find(id).and_then(|f| SymbolFile::load(&f).ok())));
    (s, p)
}

/// The first device of the sheet with at least two pins that the library offers at 150 and 200 %, without contact mirror.
fn scalable(s: &Session) -> Placement {
    let m = s.model(PAGE).unwrap();
    m.devices
        .iter()
        .find(|d| {
            let ends: Vec<[f64; 2]> = s.symbol_lookup.as_ref().and_then(|f| f(&d.symbol_name)).map(|f| f.pins().iter().map(|p| p.1).collect()).unwrap_or_default();
            ends.len() >= 2 && steps(&ends, GRID).contains(&150) && d.scale == 100 && !d.pins.is_empty() && d.pins.iter().all(|p| m.wires.iter().any(|w| w.a == p.at || w.b == p.at))
        })
        .cloned()
        .expect("a scalable device on the sample sheet")
}

fn offsets(d: &Placement) -> Vec<[f64; 2]> {
    d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect()
}

#[test]
fn a_device_drawn_at_150_percent_has_its_pins_further_out_and_its_wires_follow() {
    let (mut s, _p) = open("up");
    let d = scalable(&s);
    let open_before = s.check_connections().unwrap().len();

    s.scale_device(PAGE, d.symbol, 150).expect("scaled");

    let m = s.model(PAGE).unwrap();
    let now = m.device_of(d.symbol).unwrap();
    assert_eq!(now.scale, 150);
    assert_eq!(now.at, d.at, "the insertion point stays");
    assert_eq!(now.symbol_name, d.symbol_name, "the symbol is the same one");
    for (a, b) in offsets(&d).iter().zip(offsets(now)) {
        assert!((a[0] * 1.5 - b[0]).abs() < 0.01 && (a[1] * 1.5 - b[1]).abs() < 0.01, "{a:?} -> {b:?}");
    }
    assert_eq!(s.check_connections().unwrap().len(), open_before, "every wire stays connected");
    assert_eq!(now.pins.iter().map(|p| p.name.clone()).collect::<Vec<_>>(), d.pins.iter().map(|p| p.name.clone()).collect::<Vec<_>>());
}

#[test]
fn a_device_scaled_there_and_back_is_the_sheet_it_was() {
    let (mut s, _p) = open("back");
    let d = scalable(&s);
    let before = s.model(PAGE).unwrap();
    let drawing = kxewf::symio::symbol_definition(s.doc(PAGE).unwrap(), &d).expect("drawing");

    s.scale_device(PAGE, d.symbol, 200).unwrap();
    s.scale_device(PAGE, d.symbol, 100).unwrap();

    let after = s.model(PAGE).unwrap();
    assert_eq!(after.device_of(d.symbol).unwrap().scale, 100);
    assert_eq!(
        after.devices.iter().map(|x| (x.at, x.pins.iter().map(|p| p.at).collect::<Vec<_>>())).collect::<Vec<_>>(),
        before.devices.iter().map(|x| (x.at, x.pins.iter().map(|p| p.at).collect::<Vec<_>>())).collect::<Vec<_>>()
    );
    let now = after.device_of(d.symbol).unwrap();
    assert_eq!(kxewf::symio::symbol_definition(s.doc(PAGE).unwrap(), now).expect("drawing"), drawing, "the same drawing again");
}

#[test]
fn a_step_that_takes_a_pin_off_the_grid_is_refused_without_a_change() {
    let (mut s, _p) = open("refuse");
    let d = scalable(&s);
    let bytes = s.doc(PAGE).unwrap().to_bytes();
    let e = s.scale_device(PAGE, d.symbol, 175).unwrap_err();
    assert!(e.contains("nicht in 175 %"), "{e}");
    assert!(s.doc(PAGE).unwrap().to_bytes() == bytes, "nothing changed");
}
