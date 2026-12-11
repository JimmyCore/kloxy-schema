//! The EWF session as a store of model operations: each operation changes the model as it says, answers with what is
//! new, and refuses what does not fit, on the sample project Mehrzweckhalle Nord.

use kxewf::library::{Library, SymbolFile};
use kxewf::session::store::definition;
use kxewf::session::Session;
use kxewf::style::Attr;
use kxmodel::edit::{Edit, EditError, Figure, Fill, Look, Rgb, Router, Splice, Store, Stroke, Symbol, SymbolBody, SymbolDef, Turn, Wires};
use kxmodel::{Align, Class, ElementId, Field, Rect, ShapeKind, Sheet, SheetId, What, P};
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
fn a_run_of_wires_sets_its_junctions_once_after_the_last_piece_or_none() {
    let (mut s, sheet, _p) = open("run");
    let (mut twin, _, _q) = open("run-twin");
    let o = free_spot(&model(&s));
    let main = (o, [o[0] + 100.0, o[1]]);
    let run = vec![([o[0] + 50.0, o[1] + 60.0], [o[0] + 50.0, o[1] + 30.0]), ([o[0] + 50.0, o[1] + 30.0], [o[0] + 50.0, o[1]])];
    s.apply(&Edit::AddWire { sheet, from: main.0, to: main.1, stroke: None }).unwrap();
    twin.apply(&Edit::AddWire { sheet, from: main.0, to: main.1, stroke: None }).unwrap();

    let r = s.apply(&Edit::AddWires { sheet, pieces: run.clone(), stroke: None, junctions: true }).unwrap();
    let m = model(&s);
    let kinds: Vec<bool> = r.new.iter().map(|id| matches!(m.what(*id), What::Junction(_))).collect();
    assert_eq!(kinds, [false, false, true], "two pieces, then the dot where the run meets the wire");
    // the session's own way gives the same bytes
    let st = kxewf::session::default_line_style();
    let ids: Vec<ElementId> = run.iter().map(|(a, b)| twin.add_line(PAGE, *a, *b, &st).unwrap()).collect();
    twin.auto_junctions(PAGE, &ids);
    assert_eq!(s.doc(PAGE).unwrap().to_bytes(), twin.doc(PAGE).unwrap().to_bytes());

    let bare = s.apply(&Edit::AddWires { sheet, pieces: vec![([o[0] + 80.0, o[1] + 60.0], [o[0] + 80.0, o[1]])], stroke: None, junctions: false }).unwrap();
    assert_eq!(bare.new.len(), 1, "no dot: {:?}", bare.new);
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
    assert!(e.to_string().contains("ist eine Leitung"), "{e}");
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
    let r = s.apply(&Edit::Place { sheet, symbol: Symbol::Named("ETR016".into()), at, tag: Some("-102K9".into()), turn: vec![], splice: Splice::default() }).unwrap();
    let m = model(&s);
    let d = m.device_of(r.new[0]).expect("a device");
    assert!(r.new.iter().all(|id| d.contains(*id)), "only the parts of the device are new");
    assert_eq!(d.tag(), "-102K9");
    assert_ne!(d.class, Class::Other);

    let e = s.apply(&Edit::Place { sheet, symbol: Symbol::Named("GIBTSNICHT".into()), at, tag: None, turn: vec![], splice: Splice::default() }).unwrap_err();
    assert_eq!(e, EditError::NoSymbol("GIBTSNICHT".into()));
}

#[test]
fn a_device_brought_with_its_definition_is_placed_like_the_session_places_the_file() {
    let (mut s, sheet, _p) = open("defined");
    let (mut twin, _, _q) = open("defined-twin");
    let o = free_spot(&model(&s));
    let lib = kxtest::vendor("MacSchema_Data/Bibliotheken/Elektrotechnik.ewl");
    let file = SymbolFile::load(&Library::open(&lib).find("ETR016").expect("ETR016")).unwrap();
    // no lookup needed: the definition comes along
    s.symbol_lookup = None;
    let def = Arc::new(definition(&file, Some("Elektrotechnik")));
    assert_eq!((def.name.as_str(), def.library.as_deref()), ("ETR016", Some("Elektrotechnik")));
    let r = s.apply(&Edit::Place { sheet, symbol: Symbol::Defined(def), at: o, tag: Some("-102K8".into()), turn: vec![], splice: Splice::default() }).unwrap();
    twin.place_symbol(PAGE, &file, o, Some("-102K8")).unwrap();
    assert_eq!(s.doc(PAGE).unwrap().to_bytes(), twin.doc(PAGE).unwrap().to_bytes(), "same bytes as placing the file");
    assert_eq!(model(&s).device_of(r.new[0]).map(|d| d.tag()), Some("-102K8".to_string()));

    let broken = Arc::new(SymbolDef { name: "KAPUTT".into(), library: None, body: SymbolBody::Ewf(b"kein Symbol".to_vec()) });
    assert!(matches!(s.apply(&Edit::Place { sheet, symbol: Symbol::Defined(broken), at: o, tag: None, turn: vec![], splice: Splice::default() }), Err(EditError::Refused(_))));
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

/// Renaming a device renames all of its views on every sheet and keeps the device; setting the tag of a view assigns
/// that view only.
#[test]
fn renaming_a_device_renames_all_its_views() {
    let (mut s, sheet, _p) = open("rename");
    let devs = s.devices();
    // a device of sheet 102 that is shown on more than one place (coil and contacts, a strip)
    let dev = devs.devices().iter().find(|d| d.placements.len() > 1 && d.placements.iter().any(|p| devs.placement(*p).is_some_and(|x| x.page == PAGE))).expect("a device with several views").clone();
    let pages: Vec<i64> = dev.placements.iter().filter_map(|p| devs.placement(*p)).map(|x| x.page).collect();
    for p in &pages {
        s.ensure_loaded(*p).unwrap();
    }
    let view = model(&s).devices.iter().find(|d| d.placement.is_some_and(|p| dev.placements.contains(&p))).unwrap().id;
    let other = devs.devices().iter().find(|d| d.id != dev.id && !d.tag.is_empty() && d.plant == dev.plant && d.place == dev.place).unwrap().tag.clone();

    s.apply(&Edit::RenameDevice { sheet, device: view, tag: "-Q99".into() }).unwrap();
    let after = s.devices();
    let renamed = after.device(dev.id).expect("the device stays");
    assert_eq!(renamed.tag.trim(), "Q99");
    assert_eq!(renamed.placements, dev.placements, "every view stays with it");
    for p in &pages {
        let m = s.model(*p).unwrap();
        for d in m.devices.iter().filter(|d| d.placement.is_some_and(|x| dev.placements.contains(&x))) {
            if let Some(t) = d.text(&Field::Tag).filter(|t| !t.text.trim().is_empty()) {
                assert!(t.text.ends_with("Q99"), "view on sheet {p} shows {}", t.text);
            }
        }
    }

    assert!(matches!(s.apply(&Edit::RenameDevice { sheet, device: view, tag: format!("-{other}") }), Err(EditError::Refused(m)) if m.contains("gibt es schon")));
    assert!(matches!(s.apply(&Edit::RenameDevice { sheet, device: view, tag: "=A1-Q98".into() }), Err(EditError::Refused(_))));
    assert!(matches!(s.apply(&Edit::RenameDevice { sheet, device: view, tag: " ".into() }), Err(EditError::Refused(_))));
}

/// A further terminal without its strip is linked to a strip; a main symbol and a free text are refused.
#[test]
fn a_terminal_is_linked_to_a_strip() {
    let (mut s, _, _p) = open("link");
    s.ensure_loaded(101).unwrap();
    let sheet = s.sheet_id(101).unwrap();
    let devs = s.devices();
    let strip = devs.by_tag("101X1").expect("strip 101X1").id;
    let loose = devs.placements().iter().find(|p| p.page == 101 && p.role == kxmodel::Role::Part && devs.device_of(p.id).is_none()).expect("a loose terminal").id;
    let m = s.model(101).unwrap();
    let view = m.devices.iter().find(|d| d.placement == Some(loose)).unwrap().symbol;
    s.apply(&Edit::Link { sheet, view, to: kxmodel::TagId::Device(strip) }).unwrap();
    assert_eq!(s.devices().device_of(loose).map(|d| d.id), Some(strip));
    let main = m.devices.iter().find(|d| d.placement.is_some_and(|p| devs.placement(p).is_some_and(|x| x.role == kxmodel::Role::Main && x.device == Some(strip)))).unwrap().symbol;
    assert!(matches!(s.apply(&Edit::Link { sheet, view: main, to: kxmodel::TagId::Device(strip) }), Err(EditError::Refused(_))));
    if let Some(t) = m.texts.first() {
        assert!(matches!(s.apply(&Edit::Link { sheet, view: t.id, to: kxmodel::TagId::Device(strip) }), Err(EditError::WrongElement(..))));
    }
}

fn style(s: &Session, id: ElementId) -> kxewf::style::Style {
    s.doc(PAGE).unwrap().obj(id).unwrap().style.clone()
}

#[test]
fn figures_are_drawn_with_their_stroke_and_fill() {
    let (mut s, sheet, _p) = open("figures");
    let o = free_spot(&model(&s));
    let blue = Stroke { width: 1.0, color: Rgb(0, 0x66, 0xCC), dash: vec![] };
    let tri = vec![o, [o[0] + 40.0, o[1]], [o[0] + 20.0, o[1] + 30.0], o];
    let poly = s.apply(&Edit::AddShape { sheet, figure: Figure::Polygon(tri), stroke: blue.clone(), fill: Fill::Color(Rgb(0, 0x66, 0xCC)) }).unwrap().new[0];
    let oval = s
        .apply(&Edit::AddShape { sheet, figure: Figure::Oval { a: [o[0], o[1] + 60.0], b: [o[0] + 30.0, o[1] + 75.0] }, stroke: Stroke { width: 0.5, ..Stroke::default() }, fill: Fill::Paper })
        .unwrap()
        .new[0];
    let arrow = s.apply(&Edit::AddShape { sheet, figure: Figure::Arrow { from: [o[0], o[1] + 100.0], to: [o[0] + 80.0, o[1] + 100.0] }, stroke: Stroke::default(), fill: Fill::None }).unwrap().new[0];
    let m = model(&s);
    let kind = |id| m.shapes.iter().find(|x| x.id == id).map(|x| (x.kind.clone(), x.filled));
    assert_eq!(kind(poly), Some((ShapeKind::Poly, true)));
    assert_eq!(kind(oval).map(|k| k.0), Some(ShapeKind::Oval));
    assert_eq!(kind(arrow).map(|k| k.0), Some(ShapeKind::Arrow));
    assert!(m.wires.iter().all(|w| w.id != arrow), "an arrow is no wire");
    let st = style(&s, poly);
    assert_eq!((st.get(Attr::Lcolor), st.get(Attr::Fkind), st.get(Attr::Fcolor)), (Some("&000066CC"), Some("1"), Some("&000066CC")));
    assert_eq!(style(&s, oval).get(Attr::Fkind), Some("8"), "paper fill");
    assert!(matches!(s.apply(&Edit::AddShape { sheet, figure: Figure::Polygon(vec![o]), stroke: Stroke::default(), fill: Fill::None }), Err(EditError::Refused(_))));
}

#[test]
fn the_appearance_reads_back_what_the_operations_drew() {
    let (mut s, sheet, _p) = open("appearance");
    let o = free_spot(&model(&s));
    let red = Stroke { width: 0.5, color: Rgb(0xC0, 0, 0), dash: vec![13.0, 3.0] };
    let mut figures: Vec<(Figure, Fill)> = vec![
        (Figure::Rect { a: o, b: [o[0] + 40.0, o[1] + 20.0] }, Fill::Paper),
        (Figure::RoundRect { a: [o[0], o[1] + 30.0], b: [o[0] + 40.0, o[1] + 50.0] }, Fill::None),
        (Figure::Oval { a: [o[0], o[1] + 60.0], b: [o[0] + 30.0, o[1] + 75.0] }, Fill::Color(Rgb(0, 0x66, 0xCC))),
        (Figure::Polygon(vec![o, [o[0] + 40.0, o[1]], [o[0] + 20.0, o[1] + 30.0], o]), Fill::None),
        (Figure::Arrow { from: [o[0], o[1] + 100.0], to: [o[0] + 80.0, o[1] + 100.0] }, Fill::None),
    ];
    // the four quarter circles
    for (dx, dy) in [(20.0, 20.0), (20.0, -20.0), (-20.0, -20.0), (-20.0, 20.0)] {
        let c = [o[0] + 120.0, o[1] + 120.0];
        figures.push((Figure::Arc { from: [c[0], c[1] + dy], to: [c[0] + dx, c[1]] }, Fill::None));
    }
    for (figure, fill) in figures {
        let id = s.apply(&Edit::AddShape { sheet, figure: figure.clone(), stroke: red.clone(), fill }).unwrap().new[0];
        let a = s.appearance(PAGE, id).expect("drawn");
        assert_eq!((a.figure.as_ref(), a.fill), (Some(&figure), fill));
        assert_eq!(a.stroke.as_ref(), Some(&red), "{figure:?}");
    }
    let t = s.apply(&Edit::AddText { sheet, at: [o[0], o[1] + 160.0], text: "Titel".into(), size: 3.5 }).unwrap().new[0];
    s.apply(&Edit::Restyle { sheet, ids: vec![t], look: Look::Italic(true) }).unwrap();
    s.apply(&Edit::Restyle { sheet, ids: vec![t], look: Look::TextColor(Rgb(0, 0x80, 0)) }).unwrap();
    s.apply(&Edit::Restyle { sheet, ids: vec![t], look: Look::Align(Align::Right) }).unwrap();
    let look = s.appearance(PAGE, t).and_then(|a| a.text).expect("a text look");
    assert_eq!((look.size, look.bold, look.italic, look.color, look.align), (3.5, false, true, Rgb(0, 0x80, 0), Some(Align::Right)));
    let wire = s.apply(&Edit::AddWire { sheet, from: [o[0], o[1] + 180.0], to: [o[0] + 60.0, o[1] + 180.0], stroke: None }).unwrap().new[0];
    let a = s.appearance(PAGE, wire).unwrap();
    assert_eq!((a.figure, a.text, a.stroke.map(|st| st.width)), (None, None, Some(1.0)));
    assert!(s.appearance(PAGE, ElementId::from_u32(u32::MAX)).is_none());
    // all at once gives the same, for every element
    let all = s.appearances(PAGE);
    assert_eq!(all.len(), model(&s).order.len());
    for id in [t, wire] {
        assert_eq!(all.get(&id), s.appearance(PAGE, id).as_ref());
    }
}

#[test]
fn a_look_changes_what_an_element_takes_and_keeps_the_rest() {
    let (mut s, sheet, _p) = open("look");
    let o = free_spot(&model(&s));
    let t = s.apply(&Edit::AddText { sheet, at: o, text: "Titel".into(), size: 3.5 }).unwrap().new[0];
    let l = s.apply(&Edit::AddLine { sheet, from: [o[0], o[1] + 40.0], to: [o[0] + 80.0, o[1] + 40.0], stroke: Stroke { width: 0.5, ..Stroke::default() } }).unwrap().new[0];
    let both = vec![t, l];
    s.apply(&Edit::Restyle { sheet, ids: both.clone(), look: Look::Italic(true) }).unwrap();
    s.apply(&Edit::Restyle { sheet, ids: both.clone(), look: Look::Bold(true) }).unwrap();
    assert_eq!(style(&s, t).tface(), 3, "bold keeps italic");
    s.apply(&Edit::Restyle { sheet, ids: both.clone(), look: Look::Italic(false) }).unwrap();
    assert_eq!(style(&s, t).tface(), 1);
    s.apply(&Edit::Restyle { sheet, ids: both.clone(), look: Look::Align(Align::Center) }).unwrap();
    s.apply(&Edit::Restyle { sheet, ids: both.clone(), look: Look::Dash(vec![13.0, 3.0]) }).unwrap();
    s.apply(&Edit::Restyle { sheet, ids: both, look: Look::LineColor(Rgb(0xC0, 0, 0)) }).unwrap();
    let (ts, ls) = (style(&s, t), style(&s, l));
    assert_eq!(ts.tjust(), 1);
    assert_eq!((ls.lkind(), ls.get(Attr::Lcolor)), ("13_3", Some("&00C00000")));
    assert_eq!((ls.tface(), ls.tjust()), (0, 0), "a line takes no text face");
    assert_eq!(ts.get(Attr::Lcolor), Some("0"), "a text keeps its line colour");
    assert!(matches!(model(&s).what(l), What::Line(_)), "still a drawn line");
}

#[test]
fn drawn_elements_turn_about_their_middle_and_order_changes_the_drawing_order() {
    let (mut s, sheet, _p) = open("graphics");
    let o = free_spot(&model(&s));
    let a = s.apply(&Edit::AddLine { sheet, from: o, to: [o[0] + 100.0, o[1]], stroke: Stroke { width: 0.5, ..Stroke::default() } }).unwrap().new[0];
    s.apply(&Edit::Turn { sheet, ids: vec![a], turn: Turn::Left }).unwrap();
    let m = model(&s);
    let ends = m.shapes.iter().find(|x| x.id == a).and_then(|x| x.ends).expect("the line");
    let (xs, ys) = ([ends.0[0], ends.1[0]], [ends.0[1], ends.1[1]]);
    assert!((xs[0] - xs[1]).abs() < 0.01 && (xs[0] - (o[0] + 50.0)).abs() < 0.01, "upright through the middle: {ends:?}");
    assert!(((ys[0] - ys[1]).abs() - 100.0).abs() < 0.01, "{ends:?}");

    let b = s.apply(&Edit::AddText { sheet, at: [o[0], o[1] + 120.0], text: "B".into(), size: 3.5 }).unwrap().new[0];
    assert!(m.pos_of(a) < model(&s).pos_of(b));
    s.apply(&Edit::Order { sheet, ids: vec![b], front: false }).unwrap();
    let now = model(&s);
    assert!(now.pos_of(b) < now.pos_of(a), "the text went to the back");
    assert!(now.has(a) && now.has(b), "ids stay");
}

#[test]
fn an_unknown_sheet_is_refused() {
    let (mut s, _sheet, _p) = open("nosheet");
    let none = SheetId::from_u32(9999);
    assert_eq!(s.apply(&Edit::AddJunction { sheet: none, at: [0.0, 0.0] }), Err(EditError::NoSheet(none)));
    assert!(Store::sheet(&s, none).is_none());
}

fn bytes(s: &Session) -> Vec<u8> {
    s.doc(PAGE).unwrap().to_bytes()
}

#[test]
fn moving_a_part_alone_leaves_the_device_where_it_is_and_moving_by_a_part_takes_the_device() {
    let (mut s, sheet, _p) = open("parts");
    let (mut old, _, _po) = open("parts-old");
    let dev = model(&s).devices.iter().find(|d| d.tag() == "-102Q2").expect("-102Q2").clone();
    let tag = dev.text(&Field::Tag).expect("the tag text").clone();

    s.apply(&Edit::MoveParts { sheet, ids: vec![tag.id], by: [7.0, 0.0], wires: Wires::Stay }).unwrap();
    old.move_objects(PAGE, &[tag.id], 7.0, 0.0);
    assert_eq!(bytes(&s), bytes(&old), "the bytes of the session's own path");
    let now = model(&s);
    let d = now.devices.iter().find(|d| d.id == dev.id).unwrap();
    assert_eq!(d.at, dev.at, "the device stays");
    assert_eq!(d.pins.iter().map(|p| p.at).collect::<Vec<P>>(), dev.pins.iter().map(|p| p.at).collect::<Vec<P>>());
    assert_ne!(d.text(&Field::Tag).unwrap().at, tag.at, "the text moved");

    s.apply(&Edit::Move { sheet, ids: vec![tag.id], by: [0.0, -30.0], wires: Wires::Stay }).unwrap();
    let d = model(&s).devices.iter().find(|d| d.id == dev.id).unwrap().clone();
    assert_eq!(d.at, [dev.at[0], dev.at[1] - 30.0], "a part named in a move takes the device along");
}

#[test]
fn any_text_is_set_like_the_session_does_and_a_wire_is_no_text() {
    let (mut s, sheet, _p) = open("settext");
    let (mut old, _, _po) = open("settext-old");
    let m = model(&s);
    let tag = m.devices.iter().find_map(|d| d.text(&Field::Tag).map(|t| t.id)).expect("a tag");
    s.apply(&Edit::SetText { sheet, text: tag, to: "-102K9".into() }).unwrap();
    old.set_object_text(PAGE, tag, "-102K9");
    assert_eq!(bytes(&s), bytes(&old));

    let wire = m.wires.first().expect("a wire").id;
    assert_eq!(s.apply(&Edit::SetText { sheet, text: wire, to: "x".into() }), Err(EditError::WrongElement(wire, "kein Text")));
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    assert_eq!(s.apply(&Edit::SetText { sheet, text: gone, to: "x".into() }), Err(EditError::NoElement(gone)));
}

/// A PLC card shows its article and, as a second type text, its maker: the second is set alone.
#[test]
fn a_further_type_text_is_set_alone_and_the_first_stays_the_article() {
    let (mut s, _, _p) = open("types");
    s.ensure_loaded(103).unwrap();
    let sheet = s.sheet_id(103).unwrap();
    let card_types = |s: &Session| -> (Vec<(ElementId, String)>, String) {
        let m = s.model(103).unwrap();
        let card = m.devices.iter().find(|d| d.tag() == "-103A2").expect("PLC card -103A2");
        (card.texts.iter().filter(|t| t.field == Field::Type).map(|t| (t.id, t.text.clone())).collect(), card.article.clone())
    };
    let (types, article) = card_types(&s);
    assert!(types.len() >= 2, "the card has two type texts: {types:?}");
    s.apply(&Edit::SetText { sheet, text: types[1].0, to: "Maker".into() }).unwrap();
    let (now, same) = card_types(&s);
    assert_eq!(now[1].1, "Maker");
    assert_eq!(now[0].1, types[0].1, "the first type text is left alone");
    assert_eq!(same, article, "the article stays");
    s.apply(&Edit::SetText { sheet, text: types[0].0, to: "PCD2.M5540".into() }).unwrap();
    assert_eq!(card_types(&s).1, "PCD2.M5540", "the first type text is the article");
}

/// The numbered texts of a device are kept in the project file for the lists; the field on the symbol shows them.
#[test]
fn a_numbered_text_goes_to_the_project_record_and_to_the_field_that_shows_it() {
    let (mut s, _, _p) = open("numbered");
    s.ensure_loaded(104).unwrap();
    let sheet = s.sheet_id(104).unwrap();
    let m = s.model(104).unwrap();
    let dev = m.devices.iter().find(|d| d.text(&Field::Text(1)).is_some() && d.placement.is_some()).expect("a device with a first text field").clone();
    let place = dev.placement.unwrap();
    s.apply(&Edit::SetNumberedText { sheet, device: dev.symbol, number: 1, text: "Halle Süd".into() }).unwrap();
    let kept = s.devices().placement(place).map(|p| p.texts.clone()).unwrap_or_default();
    assert!(kept.contains(&(1, "Halle Süd".to_string())), "{kept:?}");
    let shown = s.model(104).unwrap().devices.iter().find(|d| d.id == dev.id).and_then(|d| d.text(&Field::Text(1)).map(|t| t.text.clone()));
    assert_eq!(shown.as_deref(), Some("Halle Süd"), "the field shows it");
    s.apply(&Edit::SetNumberedText { sheet, device: dev.symbol, number: 1, text: String::new() }).unwrap();
    assert!(s.devices().placement(place).is_some_and(|p| p.texts.iter().all(|t| t.0 != 1)), "an empty text removes it");
    assert!(matches!(s.apply(&Edit::SetNumberedText { sheet, device: dev.symbol, number: 0, text: "x".into() }), Err(EditError::Refused(_))));
    assert!(matches!(s.apply(&Edit::SetNumberedText { sheet, device: dev.symbol, number: 10, text: "x".into() }), Err(EditError::Refused(_))));
    let gone = ElementId::from_u32(m.next_id.as_u32() + 50);
    assert!(matches!(s.apply(&Edit::SetNumberedText { sheet, device: gone, number: 1, text: "x".into() }), Err(EditError::WrongElement(..))));
}

#[test]
fn wires_like_another_wire_take_every_trait_of_its_line() {
    let (mut s, sheet, _p) = open("like");
    let (mut old, _, _po) = open("like-old");
    let o = free_spot(&model(&s));
    let mut st = kxewf::session::default_line_style();
    st.set(Attr::Lcaps, "0");
    st.set(Attr::Lcolor, "&00C00000");
    let first = [o, [o[0] + 100.0, o[1]]];
    let like = s.add_line(PAGE, first[0], first[1], &st).unwrap();
    assert_eq!(old.add_line(PAGE, first[0], first[1], &st), Some(like));
    // the second piece ends on the middle of the first: a junction
    let pieces = [([o[0] + 50.0, o[1] + 60.0], [o[0] + 50.0, o[1] + 30.0]), ([o[0] + 50.0, o[1] + 30.0], [o[0] + 50.0, o[1]])];

    let done = s.apply(&Edit::AddWiresLike { sheet, pieces: pieces.to_vec(), like, junctions: true }).unwrap();
    let lines: Vec<ElementId> = pieces.iter().filter_map(|(a, b)| old.add_line(PAGE, *a, *b, &st)).collect();
    old.auto_junctions(PAGE, &lines);
    assert_eq!(bytes(&s), bytes(&old));
    assert_eq!(done.new.len(), 3, "two pieces and a dot: {:?}", done.new);
    assert_eq!(s.doc(PAGE).unwrap().obj(done.new[0]).unwrap().style.get(Attr::Lcaps), Some("0"));

    let dev = model(&s).devices.first().unwrap().id;
    assert_eq!(s.apply(&Edit::AddWiresLike { sheet, pieces: pieces.to_vec(), like: dev, junctions: false }), Err(EditError::WrongElement(dev, "keine Leitung")));
}

#[test]
fn the_fill_colour_is_set_alone_and_the_fill_turns_on_with_the_colour_it_has() {
    let (mut s, sheet, _p) = open("fillcolor");
    let o = free_spot(&model(&s));
    let a = s.apply(&Edit::AddShape { sheet, figure: Figure::Rect { a: o, b: [o[0] + 20.0, o[1] + 10.0] }, stroke: Stroke { width: 0.5, ..Stroke::default() }, fill: Fill::None }).unwrap().new[0];
    let get = |s: &Session, attr: Attr| s.doc(PAGE).unwrap().obj(a).unwrap().style.get(attr).map(str::to_string);
    s.apply(&Edit::Restyle { sheet, ids: vec![a], look: Look::FillColor(Rgb(0xC0, 0, 0)) }).unwrap();
    assert_eq!((get(&s, Attr::Fcolor).as_deref(), get(&s, Attr::Fkind).as_deref()), (Some("&00C00000"), Some("0")), "the colour alone");
    s.apply(&Edit::Restyle { sheet, ids: vec![a], look: Look::FillOwnColor }).unwrap();
    assert_eq!((get(&s, Attr::Fcolor).as_deref(), get(&s, Attr::Fkind).as_deref()), (Some("&00C00000"), Some("1")), "filled with it");
}
