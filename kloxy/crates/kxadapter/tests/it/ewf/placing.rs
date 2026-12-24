//! Placing symbols gives the same model, register and answer on an EWF project and on its kloxy copy: tags, main
//! symbols, terminal numbers, cut wires, contacts on their coil with the contact mirror and views on their device are
//! decided by the same rules.

use super::parity::{both, compare, spot, step, PAGE};
use kxadapter::ewf::EwfSymbols;
use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use kxkxp::store::SymbolReader;
use kxmodel::edit::{Edit, EditError, History, Splice, Store, Symbol, SymbolDef, Turn, Undo};
use kxmodel::placing::SymbolKind;
use kxmodel::{Class, ElementId, PlacementId, PlacementInfo, Role, SheetId, P};
use std::sync::Arc;

/// The symbols the project keeps, as placing takes them, with what each is.
pub(super) fn symbols(s: &Session, k: &kxkxp::store::Project) -> Vec<(Arc<SymbolDef>, SymbolKind)> {
    let reader = EwfSymbols::of(s);
    k.folder.data.symbols.iter().filter_map(|r| r.definition().map(Arc::new)).filter_map(|d| reader.kind(&d).ok().map(|kind| (d, kind))).collect()
}

/// Lets the EWF session and the kloxy store find the symbols of the vendor library by name.
pub(super) fn with_libraries(s: &mut Session, k: &mut kxkxp::store::Project) {
    let lib = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    s.symbol_lookup = Some(Arc::new(move |id: &str| Library::open(&lib).find(id).and_then(|f| SymbolFile::load(&f).ok())));
    k.set_symbols(Some(Arc::new(EwfSymbols::of(s))));
}

/// The tag a placement shows when its device is at the plant and place of the sheet `PAGE`.
fn tag_here(s: &Session, p: &PlacementInfo) -> Option<String> {
    let page = s.page_settings(PAGE).unwrap_or_default();
    let d = s.devices().device_of(p.id).cloned()?;
    (!d.tag.is_empty() && d.plant == page.anl && d.place == page.ort).then(|| format!("-{}", d.tag))
}

/// A free point on the sheet of `page`.
fn spot_on(s: &Session, page: i64, dx: f64) -> P {
    let f = s.model(page).unwrap().header.frame;
    [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0]
}

/// Places on both and gives the placement of the new device.
pub(super) fn place_one(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId, symbol: &Symbol, at: P, tag: Option<&str>) -> PlacementId {
    let new = place(s, k, sheet, symbol, at, tag);
    Store::sheet(k, sheet).unwrap().devices.iter().find(|d| new.contains(&d.id)).and_then(|d| d.placement).expect("a new device")
}

/// The first symbol that makes a device and fits `want`.
pub(super) fn first(all: &[(Arc<SymbolDef>, SymbolKind)], want: impl Fn(&SymbolKind) -> bool) -> Symbol {
    let (d, _) = all.iter().find(|(_, k)| k.device && want(k)).expect("a symbol of this kind in the project");
    Symbol::Defined(d.clone())
}

pub(super) fn place(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId, symbol: &Symbol, at: P, tag: Option<&str>) -> Vec<ElementId> {
    step(s, k, sheet, &Edit::Place { sheet, symbol: symbol.clone(), at, tag: tag.map(str::to_string), turn: vec![], splice: Splice::default() })
}

#[test]
fn a_cable_and_a_device_can_share_the_same_tag_without_sharing_the_owner() {
    let (mut s, mut k, sheet, _p) = both("distinct-owners");
    let all = symbols(&s, &k);
    let cable = first(&all, |x| x.role == Role::Main && x.family.as_str().contains("Kab"));
    let device = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some() && !x.family.as_str().contains("Kab"));
    for (n, (first, second)) in [(&cable, &device), (&device, &cable)].into_iter().enumerate() {
        let tag = format!("-Shared{n}");
        let a = spot(&s, 120.0 * n as f64, 0.0);
        let b = spot(&s, 120.0 * n as f64 + 60.0, 0.0);
        let p = place_one(&mut s, &mut k, sheet, first, a, Some(&tag));
        let q = place_one(&mut s, &mut k, sheet, second, b, Some(&tag));
        let (c, d) = if n == 0 { (p, q) } else { (q, p) };
        let reg = s.devices();
        assert_ne!(reg.cable_of(c).unwrap().id.as_i64(), reg.device_of(d).unwrap().id.as_i64());
    }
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
    let third = place_one(&mut s, &mut k, sheet, &terminal, e, None);
    // by the company rule a terminal between two takes an intermediate number after the left one
    s.terminal_insert = kxmodel::placing::TerminalInsert::Between;
    k.terminal_insert = kxmodel::placing::TerminalInsert::Between;
    let between = place_one(&mut s, &mut k, sheet, &terminal, at(25.0, 60.0), None);
    let pin = |p: PlacementId| s.devices().placement(p).and_then(|i| i.pins.first().cloned()).unwrap_or_default();
    assert_eq!((pin(between), pin(third)), (format!("{}.1", pin(third).parse::<i64>().unwrap() - 1), pin(third)));
    // the same symbol by name: the libraries are not open in tests, so it is unknown on both
    let (m, n) = (
        s.apply(&Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at: a, tag: None, turn: vec![], splice: Splice::default() }),
        k.apply(&Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at: a, tag: None, turn: vec![], splice: Splice::default() }),
    );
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
fn a_turned_device_cuts_at_its_turned_pins_and_a_laid_or_kept_wire_stays_whole_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("place-turned");
    let all = symbols(&s, &k);
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    let a = spot(&s, 0.0, 0.0);
    let turned = |splice: Splice| Edit::Place { sheet, symbol: coil.clone(), at: a, tag: None, turn: Turn::pose(1, true), splice };
    // where the turned pins lie, by placing it once and taking it away again
    let new = step(&mut s, &mut k, sheet, &turned(Splice::default()));
    let m = Store::sheet(&k, sheet).unwrap();
    let dev = m.devices.iter().find(|d| new.contains(&d.id)).expect("the new device");
    let (p, q) = (dev.pins[0].at, dev.pins[1].at);
    let id = dev.id;
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![id] });
    let len = ((q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)).sqrt();
    let u = [(q[0] - p[0]) / len * 20.0, (q[1] - p[1]) / len * 20.0];
    let wire = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: [p[0] - u[0], p[1] - u[1]], to: [q[0] + u[0], q[1] + u[1]], stroke: None });
    let wires = |k: &kxkxp::store::Project| Store::sheet(k, sheet).unwrap().wires.len();
    let before = wires(&k);
    // laid on top or with the wire kept, nothing is cut
    for splice in [Splice::Lay, Splice::Cut { keep: wire.clone() }] {
        let new = step(&mut s, &mut k, sheet, &turned(splice));
        assert_eq!(wires(&k), before, "the wire stays whole");
        let id = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| new.contains(&d.id)).unwrap().id;
        step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![id] });
    }
    step(&mut s, &mut k, sheet, &turned(Splice::default()));
    assert_eq!(wires(&k), before + 1, "the wire is cut at the turned pins");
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

#[test]
fn a_contact_goes_to_its_coil_with_the_pins_of_the_slot_and_the_mirror_follows_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("contact");
    with_libraries(&mut s, &mut k);
    let named = |n: &str| Symbol::Named(n.into());
    // the coil on another sheet of the same plant and place, its contacts here: the mirror is written there
    let site = |n: i64| s.page_settings(n).map(|p| (p.anl, p.ort));
    let other = s.page_nums().into_iter().find(|n| *n != PAGE && site(*n) == site(PAGE) && s.model(*n).is_some_and(|m| m.tables.is_empty())).expect("another sheet");
    let there = s.sheet_id(other).unwrap();
    let at = spot_on(&s, other, 0.0);
    let coil = place_one(&mut s, &mut k, there, &named("ETK003"), at, Some("-K20"));
    let (a, b, c) = (spot(&s, 0.0, 0.0), spot(&s, 40.0, 0.0), spot(&s, 80.0, 0.0));
    let no = place_one(&mut s, &mut k, sheet, &named("ET1002"), a, Some("-K20"));
    compare(&s, &k, there, "the mirror after a normally open contact");
    let main = place_one(&mut s, &mut k, sheet, &named("ET1007"), b, Some("-K20"));
    compare(&s, &k, there, "the mirror after a main contact");
    // a contact whose tag has no coil stays alone
    place(&mut s, &mut k, sheet, &named("ET1002"), c, Some("-K99"));

    let reg = s.devices();
    let slots = &reg.placement(coil).unwrap().slots;
    for (contact, wanted) in [(no, 1), (main, 3)] {
        let info = reg.placement(contact).unwrap();
        assert_eq!(info.master, Some(coil), "the contact is on its coil");
        let taken: Vec<usize> = slots.iter().enumerate().filter(|(_, s)| s.1 == Some(contact)).map(|(i, _)| i).collect();
        assert_eq!(taken.len(), wanted, "{slots:?}");
        // the pins of the slots from the library symbol of the coil
        let lib = EwfSymbols::of(&s).slot_pins(&reg.placement(coil).unwrap().symbol);
        let want: Vec<String> = taken.iter().flat_map(|i| lib[*i].clone()).collect();
        assert!(!want.is_empty() && info.pins.iter().zip(&want).all(|(a, b)| a == b.trim()), "{:?} / {want:?}", info.pins);
        // the mirror shows where the contact is
        let m = Store::sheet(&k, there).unwrap();
        let mirror: Vec<String> = m.devices.iter().filter(|d| d.placement == Some(coil)).flat_map(|d| &d.texts).filter(|t| t.field == kxmodel::Field::Source).map(|t| t.text.clone()).collect();
        assert!(taken.iter().all(|i| mirror.get(*i) == Some(&format!("/{}", info.location))), "{mirror:?}");
    }
}

/// Texts, pin names, article and tag of contacts change the same on both stores, and the mirror of their coil follows.
#[test]
fn the_texts_of_contacts_change_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("contact-texts");
    with_libraries(&mut s, &mut k);
    let named = |n: &str| Symbol::Named(n.into());
    let site = |n: i64| s.page_settings(n).map(|p| (p.anl, p.ort));
    let other = s.page_nums().into_iter().find(|n| *n != PAGE && site(*n) == site(PAGE) && s.model(*n).is_some_and(|m| m.tables.is_empty())).expect("another sheet");
    let there = s.sheet_id(other).unwrap();
    let (x, a, b) = (spot_on(&s, other, 0.0), spot(&s, 0.0, 0.0), spot(&s, 40.0, 0.0));
    place_one(&mut s, &mut k, there, &named("ETK003"), x, Some("-K20"));
    let contacts = [place_one(&mut s, &mut k, sheet, &named("ET1002"), a, Some("-K20")), place_one(&mut s, &mut k, sheet, &named("ET1007"), b, Some("-K20"))];
    for (n, c) in contacts.into_iter().enumerate() {
        let d = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| d.placement == Some(c)).cloned().unwrap();
        step(&mut s, &mut k, sheet, &Edit::SetArticle { sheet, device: d.id, article: format!("Hilfsschalter {n}") });
        for (i, pin) in d.pins.iter().enumerate() {
            step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin: pin.id, name: ["13", "14/lang", ""][i % 3].into() });
        }
        for t in d.texts.iter().filter(|t| !matches!(t.field, kxmodel::Field::Tag | kxmodel::Field::Type | kxmodel::Field::Pin)) {
            step(&mut s, &mut k, sheet, &Edit::SetDeviceText { sheet, device: d.id, field: t.field.clone(), text: format!("Text {n}") });
            step(&mut s, &mut k, sheet, &Edit::SetText { sheet, text: t.id, to: "k".into() });
        }
        compare(&s, &k, there, "the mirror after the texts of a contact");
    }
    let d = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| d.placement == Some(contacts[0])).cloned().unwrap();
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: d.id, tag: "-K22".into() });
    compare(&s, &k, there, "the mirror after a contact took another tag");
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: d.id, tag: "-K20".into() });
    compare(&s, &k, there, "the mirror after a contact came back");
    assert!(s.devices().placement(contacts[0]).is_some_and(|p| p.master.is_some()), "back on its coil");
}

/// A contact linked to another device leaves the slots of its coil and takes those of the other one; a device view
/// linked to another device shows it. Both mirrors follow the same on both stores.
#[test]
fn linking_a_contact_and_a_view_to_another_device_gives_the_same_register_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("relink");
    with_libraries(&mut s, &mut k);
    let named = |n: &str| Symbol::Named(n.into());
    let site = |n: i64| s.page_settings(n).map(|p| (p.anl, p.ort));
    let other = s.page_nums().into_iter().find(|n| *n != PAGE && site(*n) == site(PAGE) && s.model(*n).is_some_and(|m| m.tables.is_empty())).expect("another sheet");
    let there = s.sheet_id(other).unwrap();
    let (x, y, a, b) = (spot_on(&s, other, 0.0), spot_on(&s, other, 100.0), spot(&s, 0.0, 0.0), spot(&s, 40.0, 0.0));
    let first_coil = place_one(&mut s, &mut k, there, &named("ETK003"), x, Some("-K20"));
    let second_coil = place_one(&mut s, &mut k, there, &named("ETK003"), y, Some("-K21"));
    let contact = place_one(&mut s, &mut k, sheet, &named("ET1002"), a, Some("-K20"));
    let device = |p: PlacementId| s.devices().placement(p).and_then(|x| x.device).expect("a device");
    let (k20, k21) = (device(first_coil), device(second_coil));
    let view = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| d.placement == Some(contact)).unwrap().symbol;
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view, to: kxmodel::TagId::Device(k21) });
    compare(&s, &k, there, "the mirrors after linking a contact");
    let info = s.devices().placement(contact).cloned().unwrap();
    assert_eq!((info.device, info.master), (Some(k21), Some(second_coil)), "the contact is on the other coil");
    assert!(s.devices().placement(first_coil).unwrap().slots.iter().all(|x| x.1 != Some(contact)), "it left the first coil");

    let all = symbols(&s, &k);
    let ger = first(&all, |x| x.role == Role::Linked && x.family.as_str().contains("Ger"));
    let placed = place(&mut s, &mut k, sheet, &ger, b, Some("-K20"));
    let view = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| placed.contains(&d.id)).unwrap().symbol;
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view, to: kxmodel::TagId::Device(k20) });
}

#[test]
fn a_view_goes_to_the_device_of_its_tag_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("view");
    let all = symbols(&s, &k);
    let view = first(&all, |x| x.role == Role::Linked && x.family.as_str().contains("Ger"));
    let reg = s.devices();
    let (main, tag) = reg.placements().iter().filter(|p| p.role == Role::Main).find_map(|p| Some((p.clone(), tag_here(&s, p)?))).expect("a device with a tag");
    let (a, b) = (spot(&s, 0.0, 0.0), spot(&s, 40.0, 0.0));
    let new = place(&mut s, &mut k, sheet, &view, a, Some(&tag));
    let m = Store::sheet(&k, sheet).unwrap();
    let placed = m.devices.iter().find(|d| new.contains(&d.id)).expect("the new view");
    assert_eq!(placed.master, Some(main.id), "the view shows the device");
    // without a device of its tag it stays alone, alike
    place(&mut s, &mut k, sheet, &view, b, Some("-ZZ99"));
}

#[test]
fn undo_of_a_contact_takes_it_off_its_coil_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("contact-undo");
    with_libraries(&mut s, &mut k);
    let named = |n: &str| Symbol::Named(n.into());
    let (a, b) = (spot(&s, 0.0, 0.0), spot(&s, 60.0, 0.0));
    let coil = place_one(&mut s, &mut k, sheet, &named("ETK003"), a, Some("-K20"));
    let free = s.devices().placement(coil).unwrap().slots.clone();
    let (ms, mk) = (s.mark(), k.mark());
    let contact = place_one(&mut s, &mut k, sheet, &named("ET1002"), b, Some("-K20"));
    assert_ne!(s.devices().placement(coil).unwrap().slots, free, "the contact is in a slot");
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of the contact");
    assert_eq!(s.devices().placement(coil).unwrap().slots, free, "the slot is free again");
    assert_eq!((ds.apply(&mut s), dk.apply(&mut k)), (0, 0));
    compare(&s, &k, sheet, "redo of the contact");
    assert_eq!(s.devices().placement(contact).and_then(|c| c.master), Some(coil));
}

#[test]
fn a_device_redrawn_with_another_symbol_of_its_kind_gives_the_same_model_and_undo_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("redraw");
    let all = symbols(&s, &k);
    let strip = first(&all, |x| x.role == Role::Main && x.numbered);
    let terminal = first(&all, |x| x.role == Role::Part && x.numbered);
    let (a, b) = (spot(&s, 0.0, 0.0), spot(&s, 20.0, 0.0));
    place(&mut s, &mut k, sheet, &strip, a, None);
    let following = place(&mut s, &mut k, sheet, &terminal, b, None);
    let (ms, mk) = (s.mark(), k.mark());
    let mut redrawn = 0;
    for (def, kind) in all.iter().filter(|(_, kind)| kind.device && kind.numbered) {
        for device in [following[0], Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| d.role == Role::Main && d.class == Class::Terminal).unwrap().id] {
            let edit = Edit::Redraw { sheet, device, symbol: Symbol::Defined(def.clone()) };
            let (x, y) = (s.apply(&edit), k.apply(&edit));
            assert_eq!(x.is_ok(), y.is_ok(), "{} on {device}: {x:?} / {y:?}", def.name);
            compare(&s, &k, sheet, &format!("redrawing {device} as {} ({})", def.name, kind.family.as_str()));
            redrawn += usize::from(y.is_ok());
        }
    }
    assert!(redrawn > 0, "at least one terminal symbol of the project fits");
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of redrawing");
    // a device of another kind is refused with the same answer
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    let other = Edit::Redraw { sheet, device: following[0], symbol: coil };
    assert!(matches!(s.apply(&other), Err(EditError::Refused(_))));
    assert!(matches!(k.apply(&other), Err(EditError::Refused(_))));
}

#[test]
fn moving_a_single_pin_does_not_resize_the_symbol() {
    let (mut s, mut k, sheet, _p) = both("pin-scale");
    with_libraries(&mut s, &mut k);
    let at = spot(&s, 0.0, 0.0);
    let id = place_one(&mut s, &mut k, sheet, &Symbol::Named("ETF008".into()), at, None);
    let m = Store::sheet(&k, sheet).unwrap();
    let d = m.placement(id).unwrap();
    let pin = d.pins.iter().min_by(|a, b| a.at[1].total_cmp(&b.at[1])).unwrap();
    step(&mut s, &mut k, sheet, &Edit::MoveParts { sheet, ids: vec![pin.id], by: [0.0, -20.0], wires: kxmodel::edit::Wires::Stay });
    let moved = Store::sheet(&s, sheet).unwrap();
    let after = moved.placement(id).unwrap();
    assert_eq!(after.scale, d.scale);
    assert_ne!(after.pins, d.pins);
}

#[test]
fn a_device_drawn_at_another_size_gives_the_same_model_and_undo_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("scale");
    with_libraries(&mut s, &mut k);
    let all = symbols(&s, &k);
    let at = spot(&s, 0.0, 0.0);
    let (ms, mk) = (s.mark(), k.mark());
    let mut scaled = 0;
    for (def, _) in all.iter().filter(|(_, kind)| kind.device && !kind.numbered && kind.role == Role::Main) {
        let new = place(&mut s, &mut k, sheet, &Symbol::Defined(def.clone()), at, None);
        let Some(device) = new.first().copied() else { continue };
        let before = Store::sheet(&k, sheet).unwrap().device_of(device).cloned().unwrap();
        // the device as it stands now: its parts get new ids when it is drawn again
        let stands = |k: &kxkxp::store::Project| Store::sheet(k, sheet).unwrap().devices.iter().find(|d| d.at == before.at && d.symbol_name == before.symbol_name).cloned().unwrap();
        let up = Edit::Scale { sheet, device, percent: 150 };
        let (x, y) = (s.apply(&up), k.apply(&up));
        assert_eq!(x.is_ok(), y.is_ok(), "{} at 150 %: {x:?} / {y:?}", def.name);
        compare(&s, &k, sheet, &format!("{} at 150 %", def.name));
        if y.is_ok() {
            scaled += 1;
            let now = stands(&k);
            assert_eq!(now.scale, 150, "{}", def.name);
            step(&mut s, &mut k, sheet, &Edit::Scale { sheet, device: now.symbol, percent: 100 });
            assert_eq!(stands(&k).scale, 100, "{}", def.name);
        }
        let gone = stands(&k).id;
        step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![gone] });
    }
    assert!(scaled > 0, "at least one symbol of the project offers 150 %");
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of scaling");
}

#[test]
fn a_step_a_symbol_does_not_offer_is_refused_with_the_same_answer_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("scale-refuse");
    with_libraries(&mut s, &mut k);
    let all = symbols(&s, &k);
    let coil = first(&all, |x| x.role == Role::Main && !x.numbered && x.letters.is_some());
    let at = spot(&s, 0.0, 0.0);
    let new = place(&mut s, &mut k, sheet, &coil, at, None);
    let edit = Edit::Scale { sheet, device: new[0], percent: 175 };
    let (a, b) = (s.apply(&edit), k.apply(&edit));
    assert!(matches!(&a, Err(EditError::Refused(t)) if t.contains("nicht in 175 %")), "{a:?}");
    assert_eq!(a, b, "the answers are the same");
    compare(&s, &k, sheet, "the refused scale");
}

#[test]
fn a_coil_with_a_contact_mirror_is_not_redrawn_in_place_with_the_same_answer_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("redraw-mirror");
    with_libraries(&mut s, &mut k);
    let named = |n: &str| Symbol::Named(n.into());
    let at = spot(&s, 0.0, 0.0);
    let coil = place_one(&mut s, &mut k, sheet, &named("ETK003"), at, Some("-K20"));
    let view = Store::sheet(&k, sheet).unwrap().devices.iter().find(|d| d.placement == Some(coil)).unwrap().symbol;
    let edit = Edit::Redraw { sheet, device: view, symbol: named("ETK003") };
    let (a, b) = (s.apply(&edit), k.apply(&edit));
    assert!(matches!(&a, Err(EditError::Refused(t)) if t.contains("Kontaktspiegel")), "{a:?}");
    assert_eq!(a, b, "the answers are the same");
    compare(&s, &k, sheet, "the refused redraw");
}

#[test]
fn a_linked_view_swapped_for_another_symbol_is_linked_again_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("swap-view");
    let all = symbols(&s, &k);
    let views: Vec<Symbol> = all.iter().filter(|(_, x)| x.device && x.role == Role::Linked && x.family.as_str().contains("Ger")).map(|(d, _)| Symbol::Defined(d.clone())).collect();
    let reg = s.devices();
    let (main, tag) = reg.placements().iter().filter(|p| p.role == Role::Main).find_map(|p| Some((p.clone(), tag_here(&s, p)?))).expect("a device with a tag");
    let at = spot(&s, 0.0, 0.0);
    place(&mut s, &mut k, sheet, &views[0], at, Some(&tag));
    let the_view =
        |k: &kxkxp::store::Project| Store::sheet(k, sheet).unwrap().devices.iter().find(|d| d.master == Some(main.id) && d.role == Role::Linked).map(|d| d.id).expect("the view of the device");
    for symbol in views.iter().cycle().take(views.len().max(2)) {
        let device = the_view(&k);
        step(&mut s, &mut k, sheet, &Edit::Swap { sheet, device, symbol: symbol.clone() });
        the_view(&k);
    }
    // undone, the first view stands again
    let (ms, mk) = (s.mark(), k.mark());
    let device = the_view(&k);
    step(&mut s, &mut k, sheet, &Edit::Swap { sheet, device, symbol: views[0].clone() });
    let (ds, dk) = (s.since(&ms), k.since(&mk));
    assert_eq!((ds.revert(&mut s), dk.revert(&mut k)), (0, 0));
    compare(&s, &k, sheet, "undo of swapping a view");
}
