//! Wires, junctions, texts and figures: what is deleted, moved, added and restyled on one store reads the same on the
//! other after the sync, in both directions.

use super::rig::{bytes, Rig, PAGE};
use kxmodel::edit::{Edit, Figure, Fill, Look, Rgb, Store, Stroke, Symbol, Wires};
use kxmodel::{Class, ElementId, SheetId, P};
use kxsdk::api::sync::SyncStore;

/// A point in the free right part of the frame.
fn spot<S: SyncStore, T: SyncStore>(r: &mut Rig<S, T>, dx: f64, dy: f64) -> P {
    let sheet = r.sheet(PAGE);
    let f = Store::sheet(&r.a, sheet).unwrap().header.frame;
    [(f[0] + f[2] * 0.7 / 10.0).round() * 10.0 + dx, (f[1] + f[3] * 0.5 / 10.0).round() * 10.0 + dy]
}

/// What `draw` made: the text, the figures, the line and the wires.
struct Drawn {
    text: ElementId,
    shapes: Vec<ElementId>,
    line: ElementId,
    wires: Vec<ElementId>,
}

/// Draws new things of every kind on the sheet.
fn draw<S: SyncStore, T: SyncStore>(r: &mut Rig<S, T>, sheet: SheetId) -> Drawn {
    let (a, b) = (spot(r, 0.0, 0.0), spot(r, 60.0, 0.0));
    let mut wires = r.step(Edit::AddWire { sheet, from: a, to: b, stroke: None });
    let (c, d) = (spot(r, 30.0, -30.0), spot(r, 30.0, 0.0));
    wires.extend(r.step(Edit::AddWire { sheet, from: c, to: d, stroke: None }));
    let at = spot(r, 30.0, 0.0);
    r.step(Edit::AddJunction { sheet, at });
    let (from, to) = (spot(r, 0.0, 60.0), spot(r, 50.0, 60.0));
    let line = r.step(Edit::AddLine { sheet, from, to, stroke: Stroke { width: 0.25, color: Rgb(0x80, 0x80, 0x80), dash: vec![2.0, 2.0] } })[0];
    let at = spot(r, 0.0, 40.0);
    let text = r.step(Edit::AddText { sheet, at, text: "Sync geprüft".into(), size: 3.5 })[0];
    let red = Stroke { width: 0.5, color: Rgb(0xC0, 0, 0), dash: vec![] };
    let p = |r: &mut Rig<S, T>, dx: f64, dy: f64| spot(r, dx, dy);
    let figures = [
        (Figure::Rect { a: p(r, 100.0, 0.0), b: p(r, 140.0, 20.0) }, Fill::Paper),
        (Figure::RoundRect { a: p(r, 100.0, 30.0), b: p(r, 140.0, 50.0) }, Fill::None),
        (Figure::Oval { a: p(r, 100.0, 60.0), b: p(r, 130.0, 75.0) }, Fill::Color(Rgb(0, 0x66, 0xCC))),
        (Figure::Polygon(vec![p(r, 150.0, 0.0), p(r, 190.0, 0.0), p(r, 170.0, 30.0), p(r, 150.0, 0.0)]), Fill::None),
        (Figure::Arrow { from: p(r, 150.0, 40.0), to: p(r, 190.0, 40.0) }, Fill::None),
        (Figure::Arc { from: p(r, 170.0, 70.0), to: p(r, 190.0, 50.0) }, Fill::None),
    ];
    let mut shapes = Vec::new();
    for (figure, fill) in figures {
        shapes.extend(r.step(Edit::AddShape { sheet, figure, stroke: red.clone(), fill }));
    }
    Drawn { text, shapes, line, wires }
}

fn new_elements<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) -> Rig<S, T> {
    let sheet = r.sheet(PAGE);
    draw(&mut r, sheet);
    let report = r.sync();
    assert_eq!(report.touched.len(), 1, "only the sheet that was drawn on");
    assert!(report.counts.created >= 10, "{:?}", report.counts);
    assert_eq!(report.counts.recreated, 0);
    r
}

#[test]
fn new_elements_of_every_kind_are_made_in_the_ewf_original() {
    let r = new_elements(Rig::up("new-up"));
    assert!(r.map.sheets.iter().all(|l| !l.elements.is_empty()), "the map pairs what was made");
}

#[test]
fn new_elements_of_every_kind_are_made_in_the_kloxy_copy() {
    new_elements(Rig::down("new-down"));
}

/// Moves what was there and what was drawn: devices with their wires following or staying, wires, junctions, texts and
/// figures.
fn moved_elements<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let d = draw(&mut r, sheet);
    r.sync();
    let m = Store::sheet(&r.a, sheet).unwrap();
    let mut devices = m.devices.iter().filter(|d| d.placement.is_some());
    let (first, second) = (devices.next().expect("a device").id, devices.next().expect("a second device").id);
    let wire = m.wires.iter().find(|w| w.horizontal() && (w.b[0] - w.a[0]).abs() > 30.0 && !d.wires.contains(&w.id)).expect("a long wire").id;
    let junction = m.junctions.first().map(|j| j.id).expect("a junction");
    // the wires follow the first device, stay at the second
    r.step(Edit::Move { sheet, ids: vec![first], by: [0.0, -20.0], wires: Wires::Follow });
    r.step(Edit::Move { sheet, ids: vec![second], by: [20.0, 0.0], wires: Wires::Stay });
    r.step(Edit::Move { sheet, ids: vec![wire], by: [0.0, 10.0], wires: Wires::Stay });
    r.step(Edit::Move { sheet, ids: vec![junction], by: [10.0, 0.0], wires: Wires::Stay });
    r.step(Edit::Move { sheet, ids: vec![d.text, d.shapes[2], d.line], by: [10.0, -10.0], wires: Wires::Stay });
    r.step(Edit::Move { sheet, ids: vec![d.shapes[0]], by: [-10.0, 10.0], wires: Wires::Stay });
    let report = r.sync();
    assert!(report.counts.moved >= 4, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
}

#[test]
fn moved_elements_move_in_the_ewf_original() {
    moved_elements(Rig::up("move-up"));
}

#[test]
fn moved_elements_move_in_the_kloxy_copy() {
    moved_elements(Rig::down("move-down"));
}

/// Graphics are placed, moved, turned, drawn again with another symbol and deleted.
fn graphics<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    use crate::ewf::graphics::drawing;
    use kxmodel::edit::{Splice, Turn};
    let sheet = r.sheet(PAGE);
    let (frame, small) = (drawing("FXG001", 50.0, 30.0), drawing("FXG002", 20.0, 20.0));
    r.know(&frame);
    r.know(&small);
    let (a, b, c) = (spot(&mut r, 0.0, 0.0), spot(&mut r, 80.0, 0.0), spot(&mut r, 0.0, 60.0));
    let place = |symbol: &Symbol, at: P, turn: Vec<Turn>| Edit::Place { sheet, symbol: symbol.clone(), at, tag: None, turn, splice: Splice::default() };
    let first = r.step(place(&frame, a, vec![]));
    let second = r.step(place(&frame, b, vec![Turn::MirrorX, Turn::Left]));
    let third = r.step(place(&small, c, vec![Turn::Half]));
    let report = r.sync();
    assert!(report.counts.created >= 3, "{:?}", report.counts);
    r.step(Edit::Move { sheet, ids: vec![first[0], third[0]], by: [10.0, 20.0], wires: Wires::Stay });
    r.step(Edit::Turn { sheet, ids: vec![second[0]], turn: Turn::MirrorY });
    r.step(Edit::Turn { sheet, ids: vec![third[0]], turn: Turn::Left });
    let report = r.sync();
    assert!(report.counts.moved >= 1 && report.counts.turned >= 1, "{:?}", report.counts);
    r.step(Edit::Delete { sheet, ids: vec![first[0], second[0]] });
    let report = r.sync();
    assert!(report.counts.deleted >= 1, "{:?}", report.counts);
    assert_eq!(Store::sheet(&r.t, r.map.sheet(sheet).unwrap().target).unwrap().graphics.len(), 1);
}

#[test]
fn graphics_are_placed_moved_turned_and_deleted_in_the_ewf_original() {
    graphics(Rig::up("graphic-up"));
}

#[test]
fn graphics_are_placed_moved_turned_and_deleted_in_the_kloxy_copy() {
    graphics(Rig::down("graphic-down"));
}

/// What an element says and how it looks changes; the drawing order too; a figure whose size changes is made again.
fn changed_elements<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let d = draw(&mut r, sheet);
    r.sync();
    r.step(Edit::SetFreeText { sheet, text: d.text, to: "Sync geprüft und geändert".into() });
    r.step(Edit::Restyle { sheet, ids: vec![d.text], look: Look::Bold(true) });
    r.step(Edit::Restyle { sheet, ids: vec![d.text], look: Look::TextSize(5.0) });
    r.step(Edit::Restyle { sheet, ids: d.shapes.clone(), look: Look::Fill(Fill::None) });
    r.step(Edit::Restyle { sheet, ids: vec![d.shapes[1]], look: Look::LineColor(Rgb(0, 0x80, 0)) });
    r.step(Edit::Order { sheet, ids: vec![d.shapes[0]], front: false });
    r.step(Edit::Order { sheet, ids: vec![d.text], front: true });
    r.step(Edit::Resize { sheet, id: d.shapes[1], size: [60.0, 30.0] });
    // a wire of the sample that gets another width
    let w = Store::sheet(&r.a, sheet).unwrap().wires.iter().find(|w| w.horizontal() && !d.wires.contains(&w.id)).expect("a wire").id;
    r.step(Edit::Restyle { sheet, ids: vec![w], look: Look::LineWidth(1.5) });
    let report = r.sync();
    assert!(report.counts.texts >= 1 && report.counts.restyled >= 4, "{:?}", report.counts);
    assert!(report.counts.recreated >= 1, "the resized figure is made again: {:?}", report.counts);
    assert!(report.counts.reordered >= 1, "{:?}", report.counts);
}

#[test]
fn changed_elements_change_in_the_ewf_original() {
    changed_elements(Rig::up("change-up"));
}

#[test]
fn changed_elements_change_in_the_kloxy_copy() {
    changed_elements(Rig::down("change-down"));
}

/// Things of the sample and drawn things are deleted: a device, wires, a text, a line and a figure.
fn deleted_elements<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let d = draw(&mut r, sheet);
    r.sync();
    let m = Store::sheet(&r.a, sheet).unwrap();
    let dev = m.devices.iter().find(|d| d.class == Class::Protection).expect("a protection device").id;
    let old_wires: Vec<ElementId> = m.wires.iter().map(|w| w.id).filter(|w| !d.wires.contains(w)).take(2).collect();
    r.step(Edit::Delete { sheet, ids: vec![dev] });
    r.step(Edit::Delete { sheet, ids: old_wires });
    r.step(Edit::Delete { sheet, ids: vec![d.text, d.shapes[0], d.line] });
    r.step(Edit::Delete { sheet, ids: d.wires });
    let report = r.sync();
    assert!(report.counts.deleted >= 1 && report.counts.created == 0, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
}

#[test]
fn deleted_elements_are_deleted_in_the_ewf_original() {
    deleted_elements(Rig::up("delete-up"));
}

#[test]
fn deleted_elements_are_deleted_in_the_kloxy_copy() {
    deleted_elements(Rig::down("delete-down"));
}

#[test]
fn syncing_twice_the_second_time_changes_nothing() {
    let mut r = new_elements(Rig::up("twice"));
    let before = bytes(&mut r.t);
    let again = r.sync();
    assert_eq!(again.counts, Default::default());
    assert_eq!(bytes(&mut r.t), before);
}

/// A wire is split at a bend and the bend dragged aside, a piece is shifted: wires change their ends and new pieces appear.
fn split_and_rewired<S: SyncStore, T: SyncStore>(mut r: Rig<S, T>) {
    let sheet = r.sheet(PAGE);
    let m = Store::sheet(&r.a, sheet).unwrap();
    let w = m.wires.iter().find(|w| w.vertical() && (w.a[1] - w.b[1]).abs() > 60.0).expect("a long vertical wire").clone();
    let third = [w.a[0], ((w.a[1] + (w.b[1] - w.a[1]) / 3.0) / 10.0).round() * 10.0];
    let new = r.step(Edit::SplitWire { sheet, wire: w.id, at: third });
    assert_eq!(new.len(), 1, "the second piece is new");
    let fabric = kxmodel::follow::Fabric::of(&Store::sheet(&r.a, sheet).unwrap());
    let straight = |a: P, b: P| vec![a, b];
    let plan = fabric.plan_end(w.id, 1, [third[0] + 30.0, third[1]], &straight).expect("a plan for the bend");
    r.step(Edit::Rewire { sheet, plan, junctions: true });
    let now = Store::sheet(&r.a, sheet).unwrap();
    let piece = now.wires.iter().find(|w| w.horizontal() && (w.a[0] - w.b[0]).abs() > 60.0).expect("a long horizontal wire").id;
    let plan = kxmodel::follow::Fabric::of(&now).plan_mid(piece, [0.0, 20.0]).expect("a plan for the piece");
    r.step(Edit::Rewire { sheet, plan, junctions: true });
    let report = r.sync();
    assert!(report.counts.created >= 1 && report.counts.restyled + report.counts.moved >= 1, "{:?}", report.counts);
    assert_eq!(report.touched.len(), 1);
}

#[test]
fn split_and_rewired_wires_change_in_the_ewf_original() {
    split_and_rewired(Rig::up("split-up"));
}

#[test]
fn split_and_rewired_wires_change_in_the_kloxy_copy() {
    split_and_rewired(Rig::down("split-down"));
}
