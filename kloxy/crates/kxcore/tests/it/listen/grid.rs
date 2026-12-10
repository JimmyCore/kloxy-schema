//! A list read as a grid follows the schematic: read again after a change, it shows what the change did, by the same
//! row references.

use kxcore::Workspace;
use kxmodel::{Class, End, PlacementId, P};

/// A conductor from a pin of a terminal whose row shows a target straight to a pin of another device: its sheet, the
/// terminal, the pieces and the course.
fn terminal_wire(w: &Workspace, list: &kxdocs::lists::ListData) -> Option<(i64, PlacementId, Vec<kxmodel::ElementId>, Vec<P>)> {
    let has_target = |id: PlacementId| list.refs.iter().zip(&list.rows).any(|(r, row)| r.syms.contains(&id) && (!row[3].is_empty() || !row[5].is_empty()));
    let index = w.doc.session.as_ref()?.index();
    for (page, m) in index.sheets() {
        for t in m.devices.iter().filter(|d| d.class == Class::Terminal) {
            let Some(id) = t.placement.filter(|id| has_target(*id)) else { continue };
            for pin in &t.pins {
                let other = |e: &End| matches!(e, End::Pin(p) if !t.pins.iter().any(|q| q.id == *p));
                if let Some(c) = m.conductors_at(End::Pin(pin.id)).find(|c| c.taps.is_empty() && c.path.len() >= 2 && (other(&c.a) || other(&c.b))) {
                    return Some((page, id, c.wires.clone(), c.path.clone()));
                }
            }
        }
    }
    None
}

#[test]
fn the_terminal_plan_follows_a_wire_drawn_on_the_sheet() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-grid-follow");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let wired = w.doc.table_data("klemmen").unwrap();
    let (page, terminal, wires, path) = terminal_wire(&w, &wired).expect("the sample has a terminal wired to a device");
    let row = |d: &kxdocs::lists::ListData| d.refs.iter().position(|r| r.syms.contains(&terminal)).expect("the terminal has a row");
    let wired_row = wired.rows[row(&wired)].clone();

    // the wire is gone: the row loses its target
    w.doc.checkpoint();
    kxsdk::ops::delete(w.doc.session.as_mut().unwrap(), page, &wires).unwrap();
    w.doc.touch_all();
    let loose = w.doc.table_data("klemmen").unwrap();
    let loose_row = loose.rows[row(&loose)].clone();
    assert_ne!(loose_row, wired_row, "the terminal shows no target without its wire");

    // drawn again on the same course: the target is back
    w.doc.checkpoint();
    let pieces: Vec<(P, P)> = path.windows(2).map(|s| (s[0], s[1])).collect();
    assert!(!kxsdk::ops::add_wires(w.doc.session.as_mut().unwrap(), page, &pieces, None, false).is_empty());
    w.doc.touch_all();
    let again = w.doc.table_data("klemmen").unwrap();
    assert_eq!(again.rows[row(&again)], wired_row, "the row of the terminal shows its target again");
    assert!(w.undo());
    assert_eq!(w.doc.table_data("klemmen").unwrap().rows[row(&loose)], loose_row, "and follows undo");
}
