//! The same operations on an EWF project and on its kloxy copy give the same model after every step, the same look of
//! every element (what the draw list is made of), and the same answer (the ids of what is new, or a refusal).

use super::{differences, open};
use kxadapter::ewf as convert;
use kxewf::session::Session;
use kxkxp::file::Item;
use kxmodel::edit::{Appearance, Edit, Figure, Fill, Look, Rgb, Store, Stroke, TextLook, Turn, Wires};
use kxmodel::{ElementId, Field, SheetId, P};
use std::collections::{BTreeMap, HashSet};

pub(super) const PAGE: i64 = 102;

/// The EWF session and a kloxy store of the same project.
pub(super) fn both(tag: &str) -> (Session, kxkxp::store::Project, SheetId, kxtest::Projekt) {
    both_on(tag, PAGE)
}

/// Like [`both`], with the sheet of page `page`.
pub(super) fn both_on(tag: &str, page: i64) -> (Session, kxkxp::store::Project, SheetId, kxtest::Projekt) {
    let (mut s, p) = open(&format!("parity-{tag}"));
    let k = kloxy_copy(&mut s, &p.dir().join("copy.kxs"));
    let sheet = s.sheet_id(page).expect("sheet");
    (s, k, sheet, p)
}

/// A kloxy store of the project of `s` as it is now, with the symbol libraries of `s` and the EWF form reader; nothing
/// is written to `dir`.
pub(super) fn kloxy_copy(s: &mut Session, dir: &std::path::Path) -> kxkxp::store::Project {
    let c = convert::to_kloxy(s);
    let mut folder = kxkxp::Folder::create(dir, c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let mut k = kxkxp::store::Project::new(folder);
    k.set_symbols(Some(std::sync::Arc::new(convert::EwfSymbols::of(s))));
    k.set_forms(Some(std::sync::Arc::new(convert::EwfForms)));
    k
}

/// Runs `edit` on both and compares answer, sheet model and device register.
pub(super) fn step(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId, edit: &Edit) -> Vec<ElementId> {
    let a = s.apply(edit);
    let b = k.apply(edit);
    assert_eq!(a, b, "answer to {edit:?}");
    compare(s, k, sheet, &format!("{edit:?}"));
    a.map(|x| x.new).unwrap_or_default()
}

/// Compares the sheet model and the device register of both after `what`.
pub(super) fn compare(s: &Session, k: &kxkxp::store::Project, sheet: SheetId, what: &str) {
    let (ma, mb) = (Store::sheet(s, sheet).unwrap(), Store::sheet(k, sheet).unwrap());
    let d = differences(&ma, &mb);
    assert!(d.is_empty(), "after {what}:\n{}", d.join("\n"));
    let (ra, rb) = (s.devices(), kxkxp::model::devices(&k.folder.data));
    let (pa, pb) = (ra.placements(), rb.placements());
    if let Some(i) = (0..pa.len().max(pb.len())).find(|i| pa.get(*i) != pb.get(*i)) {
        panic!(
            "register after {what} ({} / {} placements), first at {i}:
  ewf    {:?}
  kloxy  {:?}",
            pa.len(),
            pb.len(),
            pa.get(i),
            pb.get(i)
        );
    }
    assert_eq!(ra.devices(), rb.devices(), "devices after {what}");
    assert_eq!(ra.cables(), rb.cables(), "cables after {what}");
    let (la, lb) = looks(s, k, sheet);
    if let Some(id) = lb.keys().find(|id| la.get(*id) != lb.get(*id)) {
        panic!(
            "look of element {id} after {what}:
  ewf    {:?}
  kloxy  {:?}",
            la.get(id),
            lb.get(id)
        );
    }
}

/// What decides how an element is drawn, besides its place in the model: the stroke of wires and lines, stroke, fill
/// and figure of shapes, the look of texts and the box a device text is set in.
#[derive(Debug, PartialEq)]
struct Drawn {
    stroke: Option<Stroke>,
    fill: Option<Fill>,
    figure: Option<Figure>,
    text: Option<TextLook>,
    text_box: Option<[i64; 4]>,
}

/// A box in hundredths of a point, so the two stores compare without float noise.
fn hundredths(r: kxmodel::Rect) -> [i64; 4] {
    r.map(|v| (v * 100.0).round() as i64)
}

/// A text look with the alignment EWF assumes where none is stated.
fn text_look(mut t: TextLook) -> TextLook {
    t.align = t.align.or(Some(kxmodel::Align::Left));
    t
}

/// The look of every drawn element of the sheet on both stores, by id; the EWF side takes the same properties the
/// kloxy item has.
fn looks(s: &Session, k: &kxkxp::store::Project, sheet: SheetId) -> (BTreeMap<u32, Drawn>, BTreeMap<u32, Drawn>) {
    let num = s.sheet_num(sheet).expect("sheet");
    let f = k.folder.loaded(sheet.as_u32()).expect("sheet loaded");
    let ewf = s.appearances(num);
    // the parts of locked devices are kept as they are, not compared
    let locked: HashSet<ElementId> =
        f.items.iter().filter_map(|i| if let Item::Device(d) = i { d.locked.then_some(d) } else { None }).flat_map(|d| d.parts.iter().map(|p| ElementId::from_u32(p.id()))).collect();
    let kloxy: BTreeMap<u32, Drawn> = k
        .appearances(sheet)
        .into_iter()
        .filter(|(id, _)| !locked.contains(id))
        .map(|(id, a)| {
            let fill = a.figure.as_ref().map(|_| a.fill);
            (id.as_u32(), Drawn { stroke: a.stroke, fill, figure: a.figure, text: a.text.map(text_look), text_box: a.text_box.map(hundredths) })
        })
        .collect();
    let ewf = kloxy
        .iter()
        .map(|(id, want)| {
            let a: Appearance = ewf.get(&ElementId::from_u32(*id)).cloned().unwrap_or_default();
            let drawn_by_ewf = a.stroke.is_some();
            let drawn = Drawn {
                stroke: want.stroke.as_ref().and(a.stroke),
                fill: want.fill.as_ref().map(|_| a.fill),
                // EWF names only the figures the operations draw
                figure: want.figure.as_ref().and(a.figure).or_else(|| want.figure.clone().filter(|_| drawn_by_ewf)),
                text: want.text.as_ref().and(a.text).map(text_look),
                text_box: want.text_box.and(a.text_box).map(hundredths),
            };
            (*id, drawn)
        })
        .collect();
    (ewf, kloxy)
}

/// A point in the free right part of the frame.
pub(super) fn spot(s: &Session, dx: f64, dy: f64) -> P {
    let f = s.model(PAGE).unwrap().header.frame;
    [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0 + dy]
}

#[test]
fn the_look_of_every_element_is_compared_and_a_change_on_one_side_shows() {
    let (s, mut k, sheet, _p) = both("looks");
    let (la, lb) = looks(&s, &k, sheet);
    assert_eq!(la, lb, "the converted sheet looks the same");
    let count = |f: &dyn Fn(&Drawn) -> bool| lb.values().filter(|d| f(d)).count();
    assert!(count(&|d| d.stroke.is_some()) > 20, "wires and lines");
    assert!(count(&|d| d.text.is_some()) > 20, "texts");
    assert!(count(&|d| d.text_box.is_some()) > 20, "boxes of device texts");
    // a look changed only on the kloxy side is seen
    let m = Store::sheet(&k, sheet).unwrap();
    let (wire, text) = (m.wires[0].id, m.devices[0].texts[0].id);
    k.apply(&Edit::Restyle { sheet, ids: vec![wire], look: Look::LineColor(Rgb(1, 2, 3)) }).unwrap();
    k.apply(&Edit::Restyle { sheet, ids: vec![text], look: Look::Italic(true) }).unwrap();
    let (la, lb) = looks(&s, &k, sheet);
    let differ: Vec<u32> = lb.keys().filter(|id| la.get(*id) != lb.get(*id)).copied().collect();
    assert_eq!(differ, [wire.as_u32().min(text.as_u32()), wire.as_u32().max(text.as_u32())]);
}

#[test]
fn drawing_editing_and_deleting_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("draw");
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    // wires: a run with a branch onto its middle, so the store sets a junction
    step(&mut s, &mut k, sheet, &Edit::AddWires { sheet, pieces: vec![(at(0.0, 0.0), at(60.0, 0.0)), (at(60.0, 0.0), at(60.0, -40.0))], stroke: None, junctions: true });
    let branch = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: at(30.0, 0.0), to: at(30.0, -40.0), stroke: None });
    assert_eq!(branch.len(), 2, "the piece and its junction");
    let line = step(&mut s, &mut k, sheet, &Edit::AddLine { sheet, from: at(0.0, 20.0), to: at(80.0, 20.0), stroke: Stroke { width: 0.25, color: Rgb(0x80, 0x80, 0x80), dash: vec![2.0, 2.0] } })[0];
    step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: at(60.0, -40.0) });
    let text = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: at(0.0, 40.0), text: "Parität".into(), size: 3.5 })[0];
    // every figure
    let red = Stroke { width: 0.5, color: Rgb(0xC0, 0, 0), dash: vec![] };
    let mut shapes = Vec::new();
    for (figure, fill) in [
        (Figure::Rect { a: at(100.0, 0.0), b: at(140.0, 20.0) }, Fill::Paper),
        (Figure::RoundRect { a: at(100.0, 30.0), b: at(140.0, 50.0) }, Fill::None),
        (Figure::Oval { a: at(100.0, 60.0), b: at(130.0, 75.0) }, Fill::Color(Rgb(0, 0x66, 0xCC))),
        (Figure::Polygon(vec![at(150.0, 0.0), at(190.0, 0.0), at(170.0, 30.0), at(150.0, 0.0)]), Fill::None),
        (Figure::Arrow { from: at(150.0, 40.0), to: at(190.0, 40.0) }, Fill::None),
        (Figure::Arc { from: at(170.0, 70.0), to: at(190.0, 50.0) }, Fill::None),
    ] {
        shapes.extend(step(&mut s, &mut k, sheet, &Edit::AddShape { sheet, figure, stroke: red.clone(), fill }));
    }
    // change, order, move
    step(&mut s, &mut k, sheet, &Edit::SetFreeText { sheet, text, to: "Parität geprüft".into() });
    step(&mut s, &mut k, sheet, &Edit::Restyle { sheet, ids: vec![text], look: Look::Bold(true) });
    step(&mut s, &mut k, sheet, &Edit::Restyle { sheet, ids: vec![text], look: Look::TextSize(5.0) });
    step(&mut s, &mut k, sheet, &Edit::Restyle { sheet, ids: shapes.clone(), look: Look::Fill(Fill::None) });
    step(&mut s, &mut k, sheet, &Edit::Order { sheet, ids: vec![shapes[0]], front: false });
    step(&mut s, &mut k, sheet, &Edit::Order { sheet, ids: vec![text], front: true });
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![text, shapes[2], line], by: [10.0, -10.0], wires: Wires::Stay });
    // delete, and what is refused on both
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![line, branch[0]] });
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![line] });
    step(&mut s, &mut k, sheet, &Edit::SetFreeText { sheet, text: shapes[0], to: "x".into() });
}

#[test]
fn a_device_moved_and_deleted_takes_its_place_in_the_register_along_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("device");
    let m = s.model(PAGE).unwrap();
    let dev = m.devices.iter().find(|d| d.placement.is_some()).expect("a device").id;
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![dev], by: [100.0, 0.0], wires: Wires::Stay });
    step(&mut s, &mut k, sheet, &Edit::Order { sheet, ids: vec![dev], front: true });
    step(&mut s, &mut k, sheet, &Edit::Order { sheet, ids: vec![dev], front: false });
    step(&mut s, &mut k, sheet, &Edit::Restyle { sheet, ids: vec![dev], look: Look::TextColor(Rgb(0, 0, 0xFF)) });
    step(&mut s, &mut k, sheet, &Edit::Delete { sheet, ids: vec![dev] });
}

/// The first device of the sheet of that class that has a placement.
fn device_of(s: &Session, class: kxmodel::Class) -> kxmodel::Placement {
    s.model(PAGE).unwrap().devices.iter().find(|d| d.class == class && d.placement.is_some()).expect("a device of that class").clone()
}

#[test]
fn the_texts_of_a_device_change_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("texts");
    let q = device_of(&s, kxmodel::Class::Protection);
    let motor = device_of(&s, kxmodel::Class::Field(kxmodel::FieldKind::Motor));
    // article: the device and the register follow, every type text of the group shows it
    step(&mut s, &mut k, sheet, &Edit::SetArticle { sheet, device: q.id, article: " 3RV2011-1AA10 ".into() });
    step(&mut s, &mut k, sheet, &Edit::SetArticle { sheet, device: q.id, article: String::new() });
    // pin names, also with a longer name than the box was made for
    let pin = q.pins[0].id;
    step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin, name: "13".into() });
    step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin: q.pins[3].id, name: "A2/long".into() });
    // other text fields
    step(&mut s, &mut k, sheet, &Edit::SetDeviceText { sheet, device: motor.id, field: Field::Place, text: "Dach".into() });
    step(&mut s, &mut k, sheet, &Edit::SetDeviceText { sheet, device: q.id, field: Field::Text(1), text: "Gerät A".into() });
    let label = q.text(&Field::Text(1)).unwrap().id;
    step(
        &mut s,
        &mut k,
        sheet,
        &Edit::SetText {
            sheet,
            text: label,
            to: "Gerät B
zweite Zeile"
                .into(),
        },
    );
    // the tag: a new tag, a tag of another device, one with its own plant and place, none at all
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: q.id, tag: "-102q9".into() });
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: motor.id, tag: " -102Q9 ".into() });
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: q.id, tag: "=L02+SCHR-Q1".into() });
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: motor.id, tag: "+TZ05".into() });
    step(&mut s, &mut k, sheet, &Edit::SetText { sheet, text: q.text(&Field::Tag).unwrap().id, to: "K7".into() });
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: q.id, tag: String::new() });
    // refused the same way on both
    let wire = s.model(PAGE).unwrap().wires[0].id;
    step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: wire, tag: "K1".into() });
    step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin: q.text(&Field::Tag).unwrap().id, name: "1".into() });
    step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin: ElementId::from_u32(99_999), name: "1".into() });
    step(&mut s, &mut k, sheet, &Edit::SetText { sheet, text: wire, to: "x".into() });
    step(&mut s, &mut k, sheet, &Edit::SetDeviceText { sheet, device: q.id, field: Field::Tag, text: "x".into() });
    step(&mut s, &mut k, sheet, &Edit::SetDeviceText { sheet, device: q.id, field: Field::Note, text: "x".into() });
}

/// Splitting a wire and laying wires again by a plan of the grips give the same sheet on both stores; a split at an end
/// or of something that is no wire is refused the same way.
#[test]
fn splitting_and_rewiring_give_the_same_sheet_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("rewire");
    let m = s.model(PAGE).unwrap();
    let w = m.wires.iter().find(|w| (w.a[0] - w.b[0]).abs() < 0.01 && (w.a[1] - w.b[1]).abs() > 60.0).expect("a long vertical wire").clone();
    // on the grid, as the grips give it
    let third = [w.a[0], ((w.a[1] + (w.b[1] - w.a[1]) / 3.0) / 10.0).round() * 10.0];
    let new = step(&mut s, &mut k, sheet, &Edit::SplitWire { sheet, wire: w.id, at: third });
    assert_eq!(new.len(), 1, "the second piece is new");
    step(&mut s, &mut k, sheet, &Edit::SplitWire { sheet, wire: w.id, at: w.a });
    step(&mut s, &mut k, sheet, &Edit::SplitWire { sheet, wire: m.devices[0].id, at: third });
    // the bend just made is dragged aside, then a piece is shifted
    let fabric = kxmodel::follow::Fabric::of(&s.model(PAGE).unwrap());
    let straight = |a: P, b: P| vec![a, b];
    let plan = fabric.plan_end(w.id, 1, [third[0] + 30.0, third[1]], &straight).expect("a plan for the bend");
    step(&mut s, &mut k, sheet, &Edit::Rewire { sheet, plan, junctions: true });
    let now = s.model(PAGE).unwrap();
    let piece = now.wires.iter().find(|w| (w.a[1] - w.b[1]).abs() < 0.01 && (w.a[0] - w.b[0]).abs() > 60.0).expect("a long horizontal wire").id;
    let plan = kxmodel::follow::Fabric::of(&now).plan_mid(piece, [0.0, 20.0]).expect("a plan for the piece");
    step(&mut s, &mut k, sheet, &Edit::Rewire { sheet, plan, junctions: true });
}

/// Renaming a device renames every view of it on every sheet the same on both stores; a tag another device has, a plant
/// or place and an empty tag are refused the same way.
#[test]
fn renaming_a_device_renames_its_views_on_every_sheet_on_both_stores() {
    let (mut s, mut k, _, _p) = both("rename");
    for p in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(p).unwrap();
    }
    let devs = s.devices();
    let pages_of = |d: &kxmodel::Device| d.placements.iter().filter_map(|p| devs.placement(*p)).map(|x| x.page).collect::<std::collections::BTreeSet<i64>>();
    let dev = devs.devices().iter().find(|d| pages_of(d).len() > 1 && !d.tag.is_empty()).expect("a device with views on two sheets").clone();
    let pages = pages_of(&dev);
    let page = *pages.first().unwrap();
    let sheet = s.sheet_id(page).unwrap();
    let view = s.model(page).unwrap().devices.iter().find(|d| d.placement.is_some_and(|p| dev.placements.contains(&p))).unwrap().id;
    let other = devs.devices().iter().find(|d| d.id != dev.id && !d.tag.is_empty() && d.plant == dev.plant && d.place == dev.place).unwrap().tag.clone();
    step(&mut s, &mut k, sheet, &Edit::RenameDevice { sheet, device: view, tag: "-q99".into() });
    assert_eq!(s.devices().device(dev.id).unwrap().tag, "Q99");
    for p in &pages {
        compare(&s, &k, s.sheet_id(*p).unwrap(), &format!("renaming, sheet {p}"));
    }
    step(&mut s, &mut k, sheet, &Edit::RenameDevice { sheet, device: view, tag: format!("-{other}") });
    step(&mut s, &mut k, sheet, &Edit::RenameDevice { sheet, device: view, tag: "=A1-Q98".into() });
    step(&mut s, &mut k, sheet, &Edit::RenameDevice { sheet, device: view, tag: " ".into() });
    let wire = s.model(page).unwrap().wires[0].id;
    step(&mut s, &mut k, sheet, &Edit::RenameDevice { sheet, device: wire, tag: "K1".into() });
}

#[test]
fn numbered_texts_of_a_device_change_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("numbered");
    let q = device_of(&s, kxmodel::Class::Protection);
    let set = |number: u8, text: &str| Edit::SetNumberedText { sheet, device: q.id, number, text: text.into() };
    step(&mut s, &mut k, sheet, &set(1, " Gerät A "));
    step(&mut s, &mut k, sheet, &set(4, "Schrank 2"));
    step(&mut s, &mut k, sheet, &set(2, "Mitte"));
    step(&mut s, &mut k, sheet, &set(1, "Gerät A"));
    step(&mut s, &mut k, sheet, &set(4, ""));
    let rec = s.devices().placement(q.placement.unwrap()).cloned().expect("in the register");
    assert_eq!(rec.texts, [(1, "Gerät A".to_string()), (2, "Mitte".to_string())]);
    // refused the same way on both
    step(&mut s, &mut k, sheet, &set(0, "x"));
    step(&mut s, &mut k, sheet, &set(10, "x"));
    let wire = s.model(PAGE).unwrap().wires[0].id;
    step(&mut s, &mut k, sheet, &Edit::SetNumberedText { sheet, device: wire, number: 1, text: "x".into() });
}

/// Linking a loose terminal to a strip gives the same sheet and register on both stores; a main symbol and a free text
/// are refused the same way.
#[test]
fn linking_a_terminal_to_a_strip_gives_the_same_register_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both_on("link", 101);
    let devs = s.devices();
    let m = s.model(101).unwrap();
    let symbol_of = |p: kxmodel::PlacementId| m.devices.iter().find(|d| d.placement == Some(p)).map(|d| d.symbol);
    let strip = devs.by_tag("101X1").expect("strip 101X1").id;
    let loose = devs.placements().iter().find(|p| p.page == 101 && p.role == kxmodel::Role::Part && devs.device_of(p.id).is_none()).expect("a loose terminal").id;
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view: symbol_of(loose).unwrap(), to: kxmodel::TagId::Device(strip) });
    assert_eq!(s.devices().device_of(loose).map(|d| d.id), Some(strip));
    let main = devs.placements().iter().find(|p| p.page == 101 && p.role == kxmodel::Role::Main && p.device == Some(strip)).unwrap().id;
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view: symbol_of(main).unwrap(), to: kxmodel::TagId::Device(strip) });
    let text = m.texts.first().expect("a free text").id;
    step(&mut s, &mut k, sheet, &Edit::Link { sheet, view: text, to: kxmodel::TagId::Device(strip) });
}

/// A channel of a PLC card, whose texts the kloxy store does not keep on its partner yet.
fn left_to_ewf(d: &kxmodel::Placement) -> bool {
    d.class == kxmodel::Class::PlcChannel
}

#[test]
fn every_device_of_some_sheets_changes_its_texts_the_same_on_both_stores() {
    for page in [102, 103, 104] {
        let (mut s, mut k, sheet, _p) = both_on(&format!("sweep{page}"), page);
        let devices: Vec<kxmodel::Placement> = s.model(page).unwrap().devices.iter().filter(|d| !left_to_ewf(d)).cloned().collect();
        assert!(!devices.is_empty());
        for (n, d) in devices.iter().enumerate() {
            // EWF reads the kind of a terminal, the cores of a cable and the potential of a net from names; the kloxy schematic
            // keeps what it stored
            let reads_names = matches!(d.class, kxmodel::Class::Terminal | kxmodel::Class::Cable | kxmodel::Class::Break);
            if !reads_names {
                step(&mut s, &mut k, sheet, &Edit::SetArticle { sheet, device: d.id, article: format!("Typ {n} lang") });
                for (i, pin) in d.pins.iter().enumerate() {
                    step(&mut s, &mut k, sheet, &Edit::SetPinName { sheet, pin: pin.id, name: ["1", "PE", "A1/lang", ""][i % 4].into() });
                }
            }
            for t in d.texts.iter().filter(|t| !matches!(t.field, Field::Tag | Field::Type | Field::Pin)) {
                step(
                    &mut s,
                    &mut k,
                    sheet,
                    &Edit::SetDeviceText {
                        sheet,
                        device: d.id,
                        field: t.field.clone(),
                        text: format!(
                            "Text {n}
zweite Zeile {}",
                            t.id
                        ),
                    },
                );
                step(&mut s, &mut k, sheet, &Edit::SetText { sheet, text: t.id, to: "k".into() });
            }
            if d.text(&Field::Tag).is_some() && !reads_names {
                step(&mut s, &mut k, sheet, &Edit::SetTag { sheet, device: d.id, tag: format!("-Z{n}") });
            }
        }
    }
}

const TURNS: [Turn; 5] = [Turn::Left, Turn::Right, Turn::MirrorX, Turn::MirrorY, Turn::Half];
/// A few turns that reach every orientation of a symbol one after the other.
const WALK: [Turn; 4] = [Turn::Left, Turn::MirrorX, Turn::MirrorY, Turn::Right];

#[test]
fn turning_and_mirroring_gives_the_same_model_on_both_stores() {
    for page in [102, 104] {
        let (mut s, mut k, sheet, _p) = both_on(&format!("turn{page}"), page);
        let devices: Vec<kxmodel::Placement> = s.model(page).unwrap().devices.clone();
        assert!(!devices.is_empty());
        // each device by itself, one turn after the other so later turns start from a turned symbol
        for d in &devices {
            for turn in WALK {
                step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![d.id], turn });
            }
        }
        // two devices together (turning many at once can join nets, and EWF then names the potential from the names again)
        let two: Vec<ElementId> = devices.iter().take(2).map(|d| d.id).collect();
        step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: two, turn: Turn::Right });
    }
}

#[test]
fn turning_drawn_elements_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("turn-drawn");
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    let red = Stroke { width: 0.5, color: Rgb(0xC0, 0, 0), dash: vec![] };
    let mut ids = step(&mut s, &mut k, sheet, &Edit::AddWires { sheet, pieces: vec![(at(0.0, 0.0), at(60.0, 0.0)), (at(60.0, 0.0), at(60.0, -40.0))], stroke: None, junctions: true });
    ids.push(step(&mut s, &mut k, sheet, &Edit::AddLine { sheet, from: at(0.0, 20.0), to: at(80.0, 25.0), stroke: Stroke { width: 0.25, color: Rgb(0, 0, 0), dash: vec![] } })[0]);
    for (figure, fill) in [
        (Figure::Rect { a: at(100.0, 0.0), b: at(140.0, 20.0) }, Fill::Paper),
        (Figure::RoundRect { a: at(100.0, 30.0), b: at(140.0, 50.0) }, Fill::None),
        (Figure::Oval { a: at(100.0, 60.0), b: at(130.0, 75.0) }, Fill::None),
        (Figure::Polygon(vec![at(150.0, 0.0), at(190.0, 0.0), at(170.0, 30.0)]), Fill::None),
        (Figure::Arrow { from: at(150.0, 40.0), to: at(190.0, 45.0) }, Fill::None),
        (Figure::Arc { from: at(170.0, 70.0), to: at(190.0, 50.0) }, Fill::None),
        (Figure::Arc { from: at(170.0, 90.0), to: at(150.0, 110.0) }, Fill::None),
    ] {
        ids.extend(step(&mut s, &mut k, sheet, &Edit::AddShape { sheet, figure, stroke: red.clone(), fill }));
    }
    for turn in TURNS {
        step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: ids.clone(), turn });
    }
    // free texts turn with the others and by themselves; the box of one without a box is the one a new text gets
    let text = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: at(0.0, 40.0), text: "T".into(), size: 3.5 })[0];
    let wide = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: at(30.0, 60.0), text: "Motor\nUmwälzpumpe".into(), size: 5.0 })[0];
    for turn in TURNS {
        step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![text], turn });
    }
    for turn in WALK {
        step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![text, wide, ids[0]], turn });
    }
    let (la, lb) = looks(&s, &k, sheet);
    assert_eq!(la, lb, "the turned texts are drawn alike");
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![ElementId::from_u32(99_999)], turn: Turn::Left });
}

/// Frames of figures and texts read and change the same on both stores; what has no frame is refused alike.
#[test]
fn resizing_frames_gives_the_same_model_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("resize");
    let num = s.sheet_num(sheet).unwrap();
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    let mut ids = Vec::new();
    for figure in [
        Figure::Rect { a: at(100.0, 0.0), b: at(140.0, 20.0) },
        Figure::RoundRect { a: at(100.0, 50.0), b: at(140.0, 30.0) },
        Figure::Oval { a: at(100.0, 60.0), b: at(130.0, 75.0) },
        Figure::Arc { from: at(170.0, 70.0), to: at(190.0, 50.0) },
        Figure::Arc { from: at(170.0, 90.0), to: at(150.0, 110.0) },
    ] {
        ids.extend(step(&mut s, &mut k, sheet, &Edit::AddShape { sheet, figure, stroke: Stroke::default(), fill: Fill::None }));
    }
    ids.extend(step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: at(0.0, 40.0), text: "Rahmen".into(), size: 3.5 }));
    type Frames = Vec<Option<[i64; 4]>>;
    let frames = |s: &Session, k: &kxkxp::store::Project| -> (Frames, Frames) {
        (ids.iter().map(|i| s.obj_rect(num, *i).map(hundredths)).collect(), ids.iter().map(|i| k.frame(sheet, *i).map(hundredths)).collect())
    };
    let (a, b) = frames(&s, &k);
    assert!(a.iter().all(Option::is_some), "every element has a frame: {a:?}");
    assert_eq!(a, b, "the same frames");
    for (i, id) in ids.iter().enumerate() {
        step(&mut s, &mut k, sheet, &Edit::Resize { sheet, id: *id, size: [30.0 + i as f64 * 5.0, 12.0] });
    }
    let (a, b) = frames(&s, &k);
    assert_eq!(a, b, "the same frames after resizing");
    assert_eq!(a[0].map(|r| [r[2], r[3]]), Some([3000, 1200]));
    // a wire has no frame; a missing element is refused alike
    let wire = Store::sheet(&k, sheet).unwrap().wires[0].id;
    step(&mut s, &mut k, sheet, &Edit::Resize { sheet, id: wire, size: [10.0, 10.0] });
    step(&mut s, &mut k, sheet, &Edit::Resize { sheet, id: ElementId::from_u32(99_999), size: [10.0, 10.0] });
}

#[test]
fn parts_of_a_device_move_alone_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("parts");
    let q = device_of(&s, kxmodel::Class::Protection);
    let motor = device_of(&s, kxmodel::Class::Field(kxmodel::FieldKind::Motor));
    let tag = q.text(&Field::Tag).unwrap().id;
    let go = |s: &mut Session, k: &mut kxkxp::store::Project, ids: Vec<ElementId>, by: P| {
        step(s, k, sheet, &Edit::MoveParts { sheet, ids, by, wires: Wires::Stay });
    };
    // a text, a pin, the drawing of the symbol, a text of a form-free device beside it
    go(&mut s, &mut k, vec![tag], [10.0, -5.0]);
    go(&mut s, &mut k, vec![q.pins[0].id, q.pins[1].id], [0.0, 10.0]);
    go(&mut s, &mut k, vec![q.symbol], [20.0, 0.0]);
    go(&mut s, &mut k, vec![motor.symbol, motor.text(&Field::Tag).unwrap().id], [-30.0, 10.0]);
    // every part: the same as moving the device
    go(&mut s, &mut k, q.members.clone(), [100.0, 0.0]);
    // a free text by name moves as one element, a missing one is refused alike
    let at = spot(&s, 0.0, 0.0);
    let text = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at, text: "x".into(), size: 3.5 })[0];
    go(&mut s, &mut k, vec![text], [10.0, 10.0]);
    go(&mut s, &mut k, vec![ElementId::from_u32(99_999)], [10.0, 10.0]);
}

#[test]
fn wires_drawn_like_another_wire_and_fills_change_the_same_on_both_stores() {
    let (mut s, mut k, sheet, _p) = both("like");
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    let thick = Stroke { width: 2.0, color: Rgb(0, 0x66, 0xCC), dash: vec![4.0, 1.0] };
    let wire = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: at(0.0, 0.0), to: at(40.0, 0.0), stroke: Some(thick) })[0];
    step(&mut s, &mut k, sheet, &Edit::AddWiresLike { sheet, pieces: vec![(at(40.0, 0.0), at(40.0, 30.0)), (at(40.0, 30.0), at(80.0, 30.0))], like: wire, junctions: true });
    step(&mut s, &mut k, sheet, &Edit::AddWiresLike { sheet, pieces: vec![(at(20.0, 0.0), at(20.0, -30.0))], like: wire, junctions: false });
    let dot = step(&mut s, &mut k, sheet, &Edit::AddJunction { sheet, at: at(200.0, 0.0) })[0];
    step(&mut s, &mut k, sheet, &Edit::AddWiresLike { sheet, pieces: vec![(at(0.0, 50.0), at(40.0, 50.0))], like: dot, junctions: true });
    step(&mut s, &mut k, sheet, &Edit::AddWiresLike { sheet, pieces: vec![(at(0.0, 50.0), at(40.0, 50.0))], like: ElementId::from_u32(99_999), junctions: true });
    // fills: the colour on its own, the fill with the colour it has, switched off and on again
    let red = Stroke { width: 0.5, color: Rgb(0xC0, 0, 0), dash: vec![] };
    let mut shapes = Vec::new();
    for (figure, fill) in [
        (Figure::Rect { a: at(100.0, 0.0), b: at(140.0, 20.0) }, Fill::None),
        (Figure::Oval { a: at(100.0, 60.0), b: at(130.0, 75.0) }, Fill::Color(Rgb(0, 0x66, 0xCC))),
        (Figure::Arrow { from: at(150.0, 40.0), to: at(190.0, 40.0) }, Fill::None),
        (Figure::Arc { from: at(170.0, 70.0), to: at(190.0, 50.0) }, Fill::Paper),
    ] {
        shapes.extend(step(&mut s, &mut k, sheet, &Edit::AddShape { sheet, figure, stroke: red.clone(), fill }));
    }
    let all = |look: Look| Edit::Restyle { sheet, ids: shapes.clone(), look };
    step(&mut s, &mut k, sheet, &all(Look::FillColor(Rgb(0, 0x99, 0))));
    step(&mut s, &mut k, sheet, &all(Look::FillOwnColor));
    step(&mut s, &mut k, sheet, &all(Look::Fill(Fill::None)));
    step(&mut s, &mut k, sheet, &all(Look::FillOwnColor));
    step(&mut s, &mut k, sheet, &all(Look::Fill(Fill::Paper)));
    step(&mut s, &mut k, sheet, &all(Look::FillColor(Rgb(1, 2, 3))));
    step(&mut s, &mut k, sheet, &all(Look::Fill(Fill::Color(Rgb(9, 9, 9)))));
    step(&mut s, &mut k, sheet, &all(Look::Fill(Fill::Paper)));
    // lines and texts take no fill
    step(&mut s, &mut k, sheet, &Edit::Restyle { sheet, ids: vec![wire, dot], look: Look::FillOwnColor });
}

/// Moves with the wires following: the same plan, the same pieces and ids on both stores, with the plain L-shape and
/// with the router of the editor plugged into both.
fn following_moves_the_same_wires(tag: &str, routed: bool) {
    let (mut s, mut k, sheet, _p) = both(tag);
    if routed {
        s.router = Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing));
        k.set_router(Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing)));
    }
    let q = device_of(&s, kxmodel::Class::Protection);
    let motor = device_of(&s, kxmodel::Class::Field(kxmodel::FieldKind::Motor));
    // a whole device with its wires, on the grid of the sheet and on a finer one, with and without dots
    let before = Store::sheet(&k, sheet).unwrap().wires.clone();
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![q.id], by: [0.0, 10.0], wires: Wires::Follow });
    assert_ne!(Store::sheet(&k, sheet).unwrap().wires, before, "the wires of the device follow it");
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![q.id], by: [20.0, 0.0], wires: Wires::FollowOn { grid: 2.5, dots: true } });
    step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids: vec![q.id], by: [-10.0, -15.0], wires: Wires::FollowOn { grid: 5.0, dots: false } });
    // the pins of a device alone, and the drawing of a symbol alone
    step(&mut s, &mut k, sheet, &Edit::MoveParts { sheet, ids: vec![motor.pins[0].id], by: [0.0, 5.0], wires: Wires::FollowOn { grid: 2.5, dots: true } });
    step(&mut s, &mut k, sheet, &Edit::MoveParts { sheet, ids: motor.members.clone(), by: [30.0, 10.0], wires: Wires::Follow });
    // wires drawn here move with and against others: a run, a branch on its middle, a free line
    let o = spot(&s, 0.0, 0.0);
    let at = |dx: f64, dy: f64| [o[0] + dx, o[1] + dy];
    let run = step(&mut s, &mut k, sheet, &Edit::AddWires { sheet, pieces: vec![(at(0.0, 0.0), at(60.0, 0.0)), (at(60.0, 0.0), at(60.0, 40.0))], stroke: None, junctions: true });
    let branch = step(&mut s, &mut k, sheet, &Edit::AddWire { sheet, from: at(30.0, 0.0), to: at(30.0, 20.0), stroke: None });
    let free = step(&mut s, &mut k, sheet, &Edit::AddLine { sheet, from: at(80.0, 0.0), to: at(80.0, 30.0), stroke: Stroke { width: 0.25, color: Rgb(0, 0, 0), dash: vec![] } });
    for (ids, by) in [
        (vec![run[1]], [20.0, 0.0]),
        (vec![run[0]], [0.0, 10.0]),
        (vec![branch[0]], [10.0, 0.0]),
        (vec![run[0], run[1]], [0.0, -10.0]),
        (vec![free[0]], [-30.0, 0.0]),
        (vec![ElementId::from_u32(99_999)], [10.0, 0.0]),
    ] {
        step(&mut s, &mut k, sheet, &Edit::MoveParts { sheet, ids: ids.clone(), by, wires: Wires::FollowOn { grid: 2.5, dots: true } });
        step(&mut s, &mut k, sheet, &Edit::Move { sheet, ids, by: [-by[0], -by[1]], wires: Wires::Follow });
    }
}

#[test]
fn wires_follow_a_move_the_same_on_both_stores() {
    following_moves_the_same_wires("follow", false);
}

#[test]
fn wires_follow_a_move_around_other_nets_the_same_on_both_stores() {
    following_moves_the_same_wires("follow-routed", true);
}
