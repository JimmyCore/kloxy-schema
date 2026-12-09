//! The EWF session as a store of model operations: each operation changes the model as it says, answers with what is
//! new, and refuses what does not fit, on the sample project Mehrzweckhalle Nord.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::Session;
use kxmodel::edit::{Edit, EditError, Rgb, Router, Store, Stroke, Turn, Wires};
use kxmodel::{Class, ElementId, Field, Rect, Sheet, SheetId, What, P};
use std::sync::{Arc, Mutex};

const PAGE: i64 = 102;

fn open(tag: &str) -> (Session, SheetId, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("operations-{tag}"));
    let mut s = Session::open(p.path()).expect("sample project");
    s.ensure_loaded(PAGE).unwrap();
    let lib = kxtest::vendor("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl");
    s.symbol_lookup = Some(Arc::new(move |id: &str| Library::open(&lib).find(id).and_then(|f| SymbolFile::load(&f).ok())));
    let id = s.sheet_id(PAGE).unwrap();
    (s, id, p)
}

fn model(s: &Session) -> Arc<Sheet> {
    s.model(PAGE).unwrap()
}

/// Lower left corner of a 200 × 200 square of the page that nothing touches.
fn free_spot(m: &Sheet) -> P {
    let area = m.header.page_area().expect("page area");
    let boxes: Vec<Rect> = m
        .devices
        .iter()
        .map(|d| d.id)
        .chain(m.wires.iter().map(|w| w.id))
        .chain(m.shapes.iter().map(|x| x.id))
        .chain(m.junctions.iter().map(|j| j.id))
        .chain(m.texts.iter().map(|t| t.id))
        .filter_map(|id| m.extent(id))
        .collect();
    let hits = |x: f64, y: f64| boxes.iter().any(|b| b[0] <= x + 200.0 && b[2] >= x && b[1] <= y + 200.0 && b[3] >= y);
    let (x0, y0) = (((area[0] + 60.0) / 10.0).ceil() * 10.0, ((area[1] + 60.0) / 10.0).ceil() * 10.0);
    (0..40)
        .flat_map(|j| (0..60).map(move |i| [x0 + 20.0 * i as f64, y0 + 20.0 * j as f64]))
        .find(|p| p[0] + 260.0 < area[2] && p[1] + 260.0 < area[3] && !hits(p[0], p[1]))
        .expect("a free spot on the sheet")
}

#[test]
fn a_wire_that_ends_on_another_gets_its_junction() {
    let (mut s, sheet, _p) = open("wire");
    let o = free_spot(&model(&s));
    let first = s.apply(&Edit::AddWire { sheet, from: o, to: [o[0] + 100.0, o[1]], stroke: None }).unwrap();
    assert_eq!(first.new.len(), 1);
    let branch = s.apply(&Edit::AddWire { sheet, from: [o[0] + 50.0, o[1] + 60.0], to: [o[0] + 50.0, o[1]], stroke: None }).unwrap();
    let m = model(&s);
    assert_eq!(branch.new.len(), 2, "the wire and its junction: {:?}", branch.new);
    assert!(branch.new.iter().any(|id| matches!(m.what(*id), What::Wire(_))));
    let dot = branch.new.iter().find_map(|id| match m.what(*id) {
        What::Junction(i) => Some(m.junctions[*i].at),
        _ => None,
    });
    assert_eq!(dot, Some([o[0] + 50.0, o[1]]));
    assert_eq!(m.net_of(first.new[0]), m.net_of(branch.new[0]), "one net");
}

#[test]
fn a_wire_is_at_least_one_point_wide_and_a_drawn_line_thinner() {
    let (mut s, sheet, _p) = open("thin");
    let o = free_spot(&model(&s));
    let thin = Stroke { width: 0.5, ..Stroke::default() };
    let before = model(&s);
    let e = s.apply(&Edit::AddWire { sheet, from: o, to: [o[0] + 100.0, o[1]], stroke: Some(thin.clone()) }).unwrap_err();
    assert!(e.to_string().contains("mindestens 1 pt"), "{e}");
    let e = s.apply(&Edit::AddLine { sheet, from: o, to: [o[0] + 100.0, o[1]], stroke: Stroke::default() }).unwrap_err();
    assert!(e.to_string().contains("ist in EWF eine Leitung"), "{e}");
    assert_eq!(model(&s).wires, before.wires, "a refused operation changes nothing");

    let red = Stroke { width: 0.5, color: Rgb(200, 30, 30), dash: vec![4.0, 2.0] };
    let line = s.apply(&Edit::AddLine { sheet, from: o, to: [o[0] + 100.0, o[1]], stroke: red.clone() }).unwrap();
    let m = model(&s);
    assert!(matches!(m.what(line.new[0]), What::Line(_)), "a drawn line, no wire: {:?}", m.what(line.new[0]));
    let wide = s.apply(&Edit::AddWire { sheet, from: [o[0], o[1] + 40.0], to: [o[0] + 100.0, o[1] + 40.0], stroke: Some(Stroke { width: 1.4, ..red }) }).unwrap();
    assert!(matches!(model(&s).what(wide.new[0]), What::Wire(_)));
}

#[test]
fn a_placed_device_comes_with_its_parts_and_a_tag() {
    let (mut s, sheet, _p) = open("place");
    let o = free_spot(&model(&s));
    let at = [o[0] + 100.0, o[1] + 100.0];
    let r = s.apply(&Edit::Place { sheet, symbol: "ETR016".into(), at, tag: Some("-102K9".into()) }).unwrap();
    let m = model(&s);
    let d = m.device_of(r.new[0]).expect("a device");
    assert!(r.new.iter().all(|id| d.contains(*id)), "only the parts of the device are new");
    assert_eq!(d.tag(), "-102K9");
    assert_ne!(d.class, Class::Other);

    let e = s.apply(&Edit::Place { sheet, symbol: "GIBTSNICHT".into(), at, tag: None }).unwrap_err();
    assert_eq!(e, EditError::NoSymbol("GIBTSNICHT".into()));
}

/// A router that records what it was asked and lays every wire straight.
struct Straight(Mutex<Vec<(Vec<ElementId>, P)>>);

impl Router for Straight {
    fn follow<'a>(&'a self, _sheet: &Sheet, moved: &[ElementId], by: P, _grid: f64) -> kxmodel::edit::FollowFn<'a> {
        self.0.lock().unwrap().push((moved.to_vec(), by));
        Box::new(|a, c, _| vec![a, c])
    }
}

#[test]
fn moving_takes_the_whole_device_and_its_wires_follow_by_the_router() {
    let (mut s, sheet, _p) = open("move");
    let m = model(&s);
    let dev = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("-102Q2").clone();
    let pin = dev.pins[0].clone();
    let wire = m.wires.iter().find(|w| m.net_of(w.id) == m.net_of(pin.id) && (kxmodel::same(w.a, pin.at) || kxmodel::same(w.b, pin.at))).expect("a wire at the pin").id;
    let router = Arc::new(Straight(Mutex::new(Vec::new())));
    s.router = Some(router.clone());

    // naming the symbol is enough: the whole device moves, the wire follows and keeps its id
    let r = s.apply(&Edit::Move { sheet, ids: vec![dev.symbol], by: [0.0, -20.0], wires: Wires::Follow }).unwrap();
    assert!(r.new.is_empty(), "nothing new: {:?}", r.new);
    let now = model(&s);
    let moved = now.devices.iter().find(|d| d.id == dev.id).unwrap();
    assert_eq!(moved.at, [dev.at[0], dev.at[1] - 20.0]);
    let w = now.wires.iter().find(|w| w.id == wire).expect("the wire keeps its id");
    assert!(kxmodel::same(w.a, [pin.at[0], pin.at[1] - 20.0]) || kxmodel::same(w.b, [pin.at[0], pin.at[1] - 20.0]), "{w:?}");
    let asked = router.0.lock().unwrap().clone();
    assert_eq!(asked.len(), 1);
    assert!(asked[0].0.len() == dev.members.len() && asked[0].1 == [0.0, -20.0], "{asked:?}");

    // wires that stay tear off
    s.apply(&Edit::Move { sheet, ids: vec![dev.id], by: [0.0, -20.0], wires: Wires::Stay }).unwrap();
    let now = model(&s);
    let w = now.wires.iter().find(|w| w.id == wire).unwrap();
    assert!(!kxmodel::same(w.a, [pin.at[0], pin.at[1] - 40.0]) && !kxmodel::same(w.b, [pin.at[0], pin.at[1] - 40.0]), "{w:?}");
}

#[test]
fn turning_and_deleting_take_whole_devices() {
    let (mut s, sheet, _p) = open("turn");
    let m = model(&s);
    let dev = m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap().clone();
    let pins = |m: &Sheet| m.devices.iter().find(|d| d.id == dev.id).unwrap().pins.iter().map(|p| p.at).collect::<Vec<P>>();
    s.apply(&Edit::Turn { sheet, ids: dev.members.clone(), turn: Turn::Left }).unwrap();
    assert_ne!(pins(&model(&s)), pins(&m), "turned");
    s.apply(&Edit::Turn { sheet, ids: dev.members.clone(), turn: Turn::Right }).unwrap();
    assert_eq!(pins(&model(&s)), pins(&m), "and back");

    s.apply(&Edit::Delete { sheet, ids: vec![dev.symbol] }).unwrap();
    let now = model(&s);
    assert!(dev.members.iter().all(|id| !now.has(*id)), "the whole device is gone");
    assert_eq!(s.apply(&Edit::Delete { sheet, ids: vec![dev.symbol] }), Err(EditError::NoElement(dev.symbol)));
}

#[test]
fn texts_are_set_by_what_they_are() {
    let (mut s, sheet, _p) = open("texts");
    let m = model(&s);
    let dev = m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap().clone();
    let pin = dev.pins[0].id;

    s.apply(&Edit::SetTag { sheet, device: dev.symbol, tag: "-102Q7".into() }).unwrap();
    s.apply(&Edit::SetArticle { sheet, device: dev.id, article: "S203-C16".into() }).unwrap();
    s.apply(&Edit::SetPinName { sheet, pin, name: "L1".into() }).unwrap();
    let now = model(&s);
    let d = now.devices.iter().find(|d| d.id == dev.id).unwrap();
    assert_eq!(d.tag(), "-102Q7");
    assert_eq!(d.text(&Field::Type).map(|t| t.text.as_str()), Some("S203-C16"));
    assert_eq!(d.pins.iter().find(|p| p.id == pin).map(|p| p.name.as_str()), Some("L1"));
    assert!(s.devices().devices().iter().any(|x| x.tag.trim() == "102Q7"), "the device register follows");

    let o = free_spot(&now);
    let t = s.apply(&Edit::AddText { sheet, at: o, text: "Hinweis".into(), size: 3.5 }).unwrap().new[0];
    s.apply(&Edit::SetFreeText { sheet, text: t, to: "Hinweis\nzweite Zeile".into() }).unwrap();
    assert_eq!(model(&s).texts.iter().find(|x| x.id == t).map(|x| x.text.as_str()), Some("Hinweis\nzweite Zeile"));

    // what does not fit is refused with a reason
    assert!(matches!(s.apply(&Edit::SetPinName { sheet, pin: t, name: "1".into() }), Err(EditError::WrongElement(_, "kein Anschluss"))));
    assert!(matches!(s.apply(&Edit::SetFreeText { sheet, text: pin, to: "x".into() }), Err(EditError::WrongElement(_, "kein freier Text"))));
    assert!(matches!(s.apply(&Edit::SetTag { sheet, device: t, tag: "-K1".into() }), Err(EditError::WrongElement(..))));
    assert!(matches!(s.apply(&Edit::SetDeviceText { sheet, device: dev.id, field: Field::Tag, text: "-K1".into() }), Err(EditError::Refused(_))));
}

#[test]
fn an_unknown_sheet_is_refused() {
    let (mut s, _sheet, _p) = open("nosheet");
    let none = SheetId::from_u32(9999);
    assert_eq!(s.apply(&Edit::AddJunction { sheet: none, at: [0.0, 0.0] }), Err(EditError::NoSheet(none)));
    assert!(Store::sheet(&s, none).is_none());
}
