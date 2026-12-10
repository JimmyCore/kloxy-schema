//! The same operations on an EWF project and on its kloxy copy give the same model after every step, and the same
//! answer (the ids of what is new, or a refusal).

use super::{differences, open};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Figure, Fill, Look, Rgb, Store, Stroke, Turn, Wires};
use kxmodel::{ElementId, Field, SheetId, P};
use kxsdk::convert;

const PAGE: i64 = 102;

/// The EWF session and a kloxy store of the same project.
fn both(tag: &str) -> (Session, kxkxp::store::Project, SheetId, kxtest::Projekt) {
    both_on(tag, PAGE)
}

/// Like [`both`], with the sheet of page `page`.
fn both_on(tag: &str, page: i64) -> (Session, kxkxp::store::Project, SheetId, kxtest::Projekt) {
    let (mut s, p) = open(&format!("parity-{tag}"));
    let c = convert::to_kloxy(&mut s);
    let mut folder = kxkxp::Folder::create(&p.dir().join("copy.kxp"), c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let sheet = s.sheet_id(page).expect("sheet");
    (s, kxkxp::store::Project::new(folder), sheet, p)
}

/// Runs `edit` on both and compares answer, sheet model and device register.
fn step(s: &mut Session, k: &mut kxkxp::store::Project, sheet: SheetId, edit: &Edit) -> Vec<ElementId> {
    let a = s.apply(edit);
    let b = k.apply(edit);
    assert_eq!(a, b, "answer to {edit:?}");
    let (ma, mb) = (Store::sheet(s, sheet).unwrap(), Store::sheet(k, sheet).unwrap());
    let d = differences(&ma, &mb);
    assert!(d.is_empty(), "after {edit:?}:\n{}", d.join("\n"));
    let (ra, rb) = (s.devices(), kxkxp::model::devices(&k.folder.data));
    let (pa, pb) = (ra.placements(), rb.placements());
    if let Some(i) = (0..pa.len().max(pb.len())).find(|i| pa.get(*i) != pb.get(*i)) {
        panic!(
            "register after {edit:?} ({} / {} placements), first at {i}:
  ewf    {:?}
  kloxy  {:?}",
            pa.len(),
            pb.len(),
            pa.get(i),
            pb.get(i)
        );
    }
    assert_eq!(ra.devices(), rb.devices(), "devices after {edit:?}");
    a.map(|x| x.new).unwrap_or_default()
}

/// A point in the free right part of the frame.
fn spot(s: &Session, dx: f64, dy: f64) -> P {
    let f = s.model(PAGE).unwrap().header.frame;
    [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0 + dy]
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

/// A device that a contact mirror or a PLC card keeps in the register in ways the kloxy store does not follow yet.
fn left_to_ewf(d: &kxmodel::Placement) -> bool {
    let contact = matches!(d.role, kxmodel::Role::Linked | kxmodel::Role::LinkedPart) && matches!(d.class, kxmodel::Class::Coil | kxmodel::Class::Switch | kxmodel::Class::Protection);
    contact || matches!(d.class, kxmodel::Class::PlcChannel | kxmodel::Class::PlcModule)
}

#[test]
fn every_device_of_some_sheets_changes_its_texts_the_same_on_both_stores() {
    for page in [102, 104] {
        let (mut s, mut k, sheet, _p) = both_on(&format!("sweep{page}"), page);
        let devices: Vec<kxmodel::Placement> = s.model(page).unwrap().devices.iter().filter(|d| !left_to_ewf(d)).cloned().collect();
        assert!(!devices.is_empty());
        for (n, d) in devices.iter().enumerate() {
            // EWF reads the kind of a terminal, the cores of a cable and the potential of a net from names; the kloxy project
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
    // a free text has no stored box: refused by the kloxy store (EWF turns it)
    let text = step(&mut s, &mut k, sheet, &Edit::AddText { sheet, at: at(0.0, 40.0), text: "T".into(), size: 3.5 })[0];
    assert!(k.apply(&Edit::Turn { sheet, ids: vec![text], turn: Turn::Left }).is_err());
    step(&mut s, &mut k, sheet, &Edit::Turn { sheet, ids: vec![ElementId::from_u32(99_999)], turn: Turn::Left });
}
