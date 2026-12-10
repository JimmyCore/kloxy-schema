//! The same operations on an EWF project and on its kloxy copy give the same model after every step, and the same
//! answer (the ids of what is new, or a refusal).

use super::{differences, open};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Figure, Fill, Look, Rgb, Store, Stroke, Wires};
use kxmodel::{ElementId, SheetId, P};
use kxsdk::convert;

pub(super) const PAGE: i64 = 102;

/// The EWF session and a kloxy store of the same project.
pub(super) fn both(tag: &str) -> (Session, kxkxp::store::Project, SheetId, kxtest::Projekt) {
    let (mut s, p) = open(&format!("parity-{tag}"));
    let c = convert::to_kloxy(&mut s);
    let mut folder = kxkxp::Folder::create(&p.dir().join("copy.kxp"), c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let sheet = s.sheet_id(PAGE).expect("sheet");
    (s, kxkxp::store::Project::new(folder), sheet, p)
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
}

/// A point in the free right part of the frame.
pub(super) fn spot(s: &Session, dx: f64, dy: f64) -> P {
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
