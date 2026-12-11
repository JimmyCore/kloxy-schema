//! Cables of a kloxy schematic: a cable entered before it is drawn takes its symbol when it is drawn, a core goes to the
//! cable it is linked to on both stores, and writing to EWF says what EWF cannot keep of it.

use super::open;
use super::parity::{both_on, step};
use kxadapter::ewf as convert;
use kxkxp::file::{CableEnd, CableRec, Known, Origin};
use kxmodel::edit::{Book, Edit, Splice, Store, Symbol};
use kxmodel::{Class, Role, TagId};
use std::sync::Arc;

const PAGE: i64 = 104;

/// The sample in kloxy with cable W9 entered, 42 m long, to the roof, not drawn.
fn entered(tag: &str) -> (kxewf::session::Session, kxadapter::Converted, kxtest::Projekt) {
    let (mut s, p) = open(tag);
    let mut c = convert::to_kloxy(&mut s);
    // the plant and place of the cables on the sheet, so the new one belongs there
    let drawn = c.data.cables.iter().find(|x| x.tag.contains("W")).expect("a cable in the sample").clone();
    let id = c.data.project.next_device;
    c.data.project.next_device += 1;
    c.data.cables.push(CableRec {
        id,
        tag: "W9".into(),
        plant: drawn.plant.clone(),
        place: drawn.place.clone(),
        length_m: Some(Known { value: 42.0, origin: Origin::Set }),
        to: Some(Known { value: CableEnd::Place("Dach".into()), origin: Origin::Set }),
        ..CableRec::default()
    });
    (s, c, p)
}

#[test]
fn drawing_a_cable_entered_without_a_drawing_gives_it_its_symbol_and_no_second_cable() {
    let (s, c, p) = entered("cable-entered");
    let symbol = c.data.symbols.iter().find(|x| x.name == "ETW001").and_then(|x| x.definition()).map(Arc::new).expect("the cable symbol of the sample");
    let mut folder = kxkxp::Folder::create(&p.dir().join("cable.kxs"), c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let mut k = kxkxp::store::Project::new(folder);
    k.set_symbols(Some(Arc::new(convert::EwfSymbols::of(&s))));
    let cables = |k: &kxkxp::store::Project| k.devices().cables().iter().filter(|x| x.tag == "W9").map(|x| (x.id, x.placements.len())).collect::<Vec<_>>();
    let before = cables(&k);
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].1, 0, "entered, not drawn");

    let sheet = k.open_sheet(PAGE).expect("sheet");
    let f = Store::sheet(&k, sheet).unwrap().header.frame;
    let at = [(f[0] + f[2] * 0.6 / 10.0).round() * 10.0, (f[1] + f[3] * 0.8 / 10.0).round() * 10.0];
    let new = k.apply(&Edit::Place { sheet, symbol: Symbol::Defined(symbol), at, tag: Some("-W9".into()), turn: vec![], splice: Splice::default() }).expect("placed").new;
    let placed = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| new.contains(&d.id)).cloned().expect("the new symbol");
    assert_eq!((placed.class, placed.role), (Class::Cable, Role::Main));
    let after = cables(&k);
    assert_eq!(after.len(), 1, "drawing it gives no second cable: {after:?}");
    assert_eq!((after[0].0, after[0].1), (before[0].0, 1), "the symbol shows the cable entered before");
    let devs = k.devices();
    assert_eq!(devs.cable_of(placed.placement.unwrap()).map(|x| x.attrs.length_m.map(|l| l.value)), Some(Some(42.0)));
    assert!(devs.device_of(placed.placement.unwrap()).is_none(), "a cable is no device");
}

#[test]
fn writing_to_ewf_names_the_cable_without_a_drawing_and_its_run() {
    let (_s, c, p) = entered("cable-to-ewf");
    let form = kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let (_back, report) = convert::to_ewf(&c.data, &c.sheets, p.path(), &form, &p.dir().join("Cable.ewf")).expect("written");
    let notes = report.notes.join(
        "
",
    );
    for what in ["Kabel ohne Symbol", "Von, Nach, Länge"] {
        assert!(
            notes.contains(what),
            "{what} is named in:
{notes}"
        );
    }
}

#[test]
fn a_core_goes_to_another_cable_and_never_to_a_device_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both_on("cable-link", PAGE);
    let core = k.folder.data.symbols.iter().find(|x| x.name == "ETW002").and_then(|x| x.definition()).map(Arc::new).expect("the core symbol of the sample");
    // low on the sheet, where no cable symbol stands to its left
    let f = Store::sheet(&k, sheet).unwrap().header.frame;
    let at = [(f[0] + f[2] * 0.5 / 10.0).round() * 10.0, (f[1] + f[3] * 0.9 / 10.0).round() * 10.0];
    let new = step(&mut s, &mut k, sheet, &Edit::Place { sheet, symbol: Symbol::Defined(core), at, tag: None, turn: vec![], splice: Splice::default() });
    let m = Store::sheet(&k, sheet).unwrap();
    let view = m.devices.iter().find(|d| new.contains(&d.id)).expect("the new core");
    let placement = view.placement.expect("a placement");
    let devs = s.devices();
    // as in EWF a core without a cable symbol to its left takes the tag of the last cable on the sheet
    let own = devs.cable_of(placement).map(|c| c.id).expect("the last cable of the sheet");
    let offered = kxsdk::devices::link_candidates(&devs, placement);
    let Some(&TagId::Cable(cable)) = offered.first() else { panic!("a cable is offered first: {offered:?}") };
    assert!(offered.iter().all(|c| matches!(c, TagId::Cable(x) if *x != own)), "only other cables: {offered:?}");
    let device = devs.devices().iter().find(|d| !d.placements.is_empty()).expect("a device").id;

    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view: view.symbol, to: TagId::Device(device) });
    assert_eq!(s.devices().tagged_of(placement).map(|t| t.id()), Some(TagId::Cable(own)), "a core is never a view of a device");
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view: view.symbol, to: TagId::Cable(cable) });
    assert_eq!(s.devices().cable_of(placement).map(|c| c.id), Some(cable));
}
