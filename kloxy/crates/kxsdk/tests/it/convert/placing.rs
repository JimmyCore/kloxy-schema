//! Placing symbols gives the same model, register and answer on an EWF project and on its kloxy copy: tags, main
//! symbols, terminal numbers and cut wires are decided by the same rules.

use super::parity::{both, compare, spot, step};
use kxewf::session::Session;
use kxkxp::store::SymbolReader;
use kxmodel::edit::{Edit, EditError, History, Store, Symbol, SymbolBody, SymbolDef, Undo};
use kxmodel::placing::SymbolKind;
use kxmodel::{Class, ElementId, Role, SheetId, P};
use kxsdk::convert::EwfSymbols;
use std::sync::Arc;

/// The symbols the project keeps, as placing takes them, with what each is.
pub(super) fn symbols(s: &Session, k: &kxkxp::store::Project) -> Vec<(Arc<SymbolDef>, SymbolKind)> {
    let reader = EwfSymbols::of(s);
    k.folder
        .data
        .symbols
        .iter()
        .map(|r| Arc::new(SymbolDef { name: r.name.clone(), library: r.library.clone(), body: SymbolBody::Ewf(r.body.chars().map(|c| c as u32 as u8).collect()) }))
        .filter_map(|d| reader.kind(&d).ok().map(|kind| (d, kind)))
        .collect()
}

/// The first symbol that makes a device and fits `want`.
fn first(all: &[(Arc<SymbolDef>, SymbolKind)], want: impl Fn(&SymbolKind) -> bool) -> Symbol {
    let (d, _) = all.iter().find(|(_, k)| k.device && want(k)).expect("a symbol of this kind in the project");
    Symbol::Defined(d.clone())
}

fn place(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId, symbol: &Symbol, at: P, tag: Option<&str>) -> Vec<ElementId> {
    step(s, k, sheet, &Edit::Place { sheet, symbol: symbol.clone(), at, tag: tag.map(str::to_string) })
}

#[test]
fn placing_devices_and_terminals_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("place");
    let all = symbols(&s, &k);
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    let strip = first(&all, |x| x.role == Role::Main && x.numbered);
    let terminal = first(&all, |x| x.role == Role::Part && x.numbered);
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    // a main device with the next tag of its letters, one with its own tag
    let (a, b) = (at(0.0, 0.0), at(40.0, 0.0));
    let new = place(&mut s, &mut k, sheet, &coil, a, None);
    assert!(!new.is_empty(), "the parts of the device are new");
    place(&mut s, &mut k, sheet, &coil, b, Some("-9K7"));
    // a strip, then terminals that go to it and number on
    let (c, d, e) = (at(0.0, 60.0), at(20.0, 60.0), at(30.0, 60.0));
    place(&mut s, &mut k, sheet, &strip, c, None);
    place(&mut s, &mut k, sheet, &terminal, d, None);
    place(&mut s, &mut k, sheet, &terminal, e, None);
    // the same symbol by name: the libraries are not open in tests, so it is unknown on both
    let (m, n) =
        (s.apply(&Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at: a, tag: None }), k.apply(&Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at: a, tag: None }));
    assert!(matches!(m, Err(EditError::NoSymbol(_))));
    assert_eq!(m, n);
    let model = Store::sheet(&k, sheet).unwrap();
    assert!(model.devices.iter().filter(|x| x.class == Class::Terminal).count() >= 3, "the terminals are devices");
}

#[test]
fn a_device_placed_on_a_wire_cuts_it_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("place-cut");
    let all = symbols(&s, &k);
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    // where the pins of the device lie, by placing it once and taking it away again
    let a = spot(&s, 0.0, 0.0);
    let new = place(&mut s, &mut k, sheet, &coil, a, None);
    let m = Store::sheet(&k, sheet).unwrap();
    let dev = m.devices.iter().find(|d| new.contains(&d.id)).expect("the new device");
    assert!(dev.pins.len() >= 2, "a device with two pins");
    let (p, q) = (dev.pins[0].at, dev.pins[1].at);
    let id = dev.id;
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![id] });
    // a wire through both pins and beyond them
    let len = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
    let u = [(q[0] - p[0]) / len * 20.0, (q[1] - p[1]) / len * 20.0];
    step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: [p[0] - u[0], p[1] - u[1]], to: [q[0] + u[0], q[1] + u[1]], stroke: None });
    let wires = Store::sheet(&k, sheet).unwrap().wires.len();
    let new = place(&mut s, &mut k, sheet, &coil, a, None);
    let m = Store::sheet(&k, sheet).unwrap();
    assert_eq!(m.wires.len(), wires + 1, "the wire is cut in two");
    assert!(m.wires.iter().any(|w| new.contains(&w.id)), "the second piece is new");
}

#[test]
fn undo_of_placing_gives_the_same_model_and_register_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("place-undo");
    let all = symbols(&s, &k);
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    let terminal = first(&all, |x| x.role == Role::Part && x.numbered);
    let (a, b, c) = (spot(&s, 0.0, 0.0), spot(&s, 0.0, 60.0), spot(&s, 40.0, 0.0));
    let (ms, mk) = (s.mark(), k.mark());
    place(&mut s, &mut k, sheet, &coil, a, None);
    place(&mut s, &mut k, sheet, &terminal, b, None);
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of placing");
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    compare(&s, &k, sheet, "redo of placing");
    // the next device takes the next tag again on both
    place(&mut s, &mut k, sheet, &coil, c, None);
}
