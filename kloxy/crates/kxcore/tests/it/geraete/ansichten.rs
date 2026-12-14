//! Views of a device: the `?` at symbols that belong to no device, and the inspector section that shows where the
//! connections of a device are drawn and which devices a loose symbol can join.

use kxcore::inspector::{inspect_full, ViewsDetail};
use kxcore::{exec_arg, Workspace};
use kxmodel::ElementId;

/// The views section of the symbol `sym` on `page`, as the inspector shows it.
fn views(w: &mut Workspace, page: i64, sym: ElementId) -> ViewsDetail {
    w.select_ids(page, [sym]);
    inspect_full(w).detail.and_then(|d| d.device).and_then(|d| d.views).expect("a device section with views")
}

#[test]
fn loose_symbols_are_marked_and_the_inspector_shows_where_connections_are() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("views");
    let mut w = Workspace::open_ewf(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);

    // the four loose terminals of 101X1 carry a `?`; sheet 102 has none
    let marks = w.doc.loose_marks(101);
    assert_eq!(marks.len(), 4, "{marks:?}");
    assert!(w.doc.loose_marks(102).is_empty());
    let m = w.doc.session.as_ref().unwrap().model(101).unwrap();
    let loose = m.devices.iter().find(|d| m.extent(d.symbol) == Some(marks[0])).unwrap().symbol;

    // a loose terminal belongs to no device; the strip on its sheet is offered first
    let v = views(&mut w, 101, loose);
    assert!(v.tag.is_empty() && v.part, "{v:?}");
    assert_eq!(v.offer.first().map(String::as_str), Some("-101X1"), "{:?}", v.offer);
    assert_eq!(v.terminal, kxsdk::library::electrical::DEVICE_TERMINAL);

    // linked (what the tag field does with an offered tag), it shows the strip's connections, itself among them
    assert!(exec_arg(&mut w, "dev.link", Some("geraet=-101X1")).ok);
    assert_eq!(w.doc.loose_marks(101).len(), 3);
    let v = views(&mut w, 101, loose);
    assert_eq!(v.tag, "-101X1");
    assert!(v.conns.iter().any(|c| c.at.iter().any(|a| a.here && a.page == 101 && a.label.starts_with("/101"))), "{:?}", v.conns);

    // a contactor: a main symbol, nothing offered, its connections with their location
    let m = w.doc.session.as_ref().unwrap().model(102).unwrap();
    let q4 = m.devices.iter().find(|d| d.tag() == "-102Q4").unwrap().symbol;
    let v = views(&mut w, 102, q4);
    assert!(!v.part && v.offer.is_empty(), "{v:?}");
    assert!(!v.conns.is_empty() && v.conns.iter().all(|c| c.at.iter().all(|a| a.label.starts_with('/'))), "{:?}", v.conns);
}
