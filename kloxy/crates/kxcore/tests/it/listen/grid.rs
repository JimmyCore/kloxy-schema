//! A list read as a grid follows the schematic: read again after a change, it shows what the change did, by the same
//! row references. Cells set in the grid are one step, checked like an input on the sheet.

use kxcore::Workspace;
use kxdocs::lists::{CellSet, ListField};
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
    let mut w = Workspace::open_ewf(p.path());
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

/// The cells of a paste: one value per row of the device list in the column of `field`.
fn column_paste(d: &kxdocs::lists::ListData, field: ListField, values: impl Fn(usize) -> String, rows: usize) -> Vec<CellSet> {
    assert!(d.edit.contains(&Some(field)), "the list has the column");
    d.refs
        .iter()
        .filter(|r| !r.syms.is_empty())
        .take(rows)
        .enumerate()
        .map(|(i, r)| CellSet { field, syms: r.syms.clone(), value: values(i), tag: None, wires: vec![], objects: vec![], page: 0 })
        .collect()
}

#[test]
fn pasting_forty_article_numbers_is_one_undo_step() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-grid-paste");
    let mut w = Workspace::open_ewf(p.path());
    // the sample has a dozen devices: its device sheets copied until the list has 40 rows
    let sheets: Vec<i64> = w.doc.table_data("geraete").unwrap().refs.iter().map(|r| r.page).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    for round in 0..4 {
        if w.doc.table_data("geraete").unwrap().refs.iter().filter(|r| !r.syms.is_empty()).count() >= 40 {
            break;
        }
        w.pages_copy(&sheets, None, &[("L01".into(), format!("L1{round}"))]).unwrap();
    }
    let before = w.doc.table_data("geraete").unwrap();
    let col = before.edit.iter().position(|e| *e == Some(ListField::Typ)).unwrap();
    let cells = column_paste(&before, ListField::Typ, |i| format!("KX-P-{i:02}"), 40);
    assert_eq!(cells.len(), 40, "{} rows", before.rows.len());
    let out = w.list_set_cells(&cells, false).unwrap();
    assert_eq!((out.set, out.refused.len()), (40, 0), "{}", out.message);
    let after = w.doc.table_data("geraete").unwrap();
    for c in &cells {
        let row = after.refs.iter().position(|r| r.syms == c.syms).unwrap();
        assert_eq!(after.rows[row][col], c.value);
    }
    assert!(w.undo());
    assert_eq!(w.doc.table_data("geraete").unwrap().rows, before.rows, "one undo takes back all 40 cells");
}

#[test]
fn a_paste_with_a_cell_that_cannot_be_set_changes_nothing_and_names_the_cell() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-grid-refuse");
    let mut w = Workspace::open_ewf(p.path());
    let before = w.doc.table_data("klemmen").unwrap();
    // an empty terminal number among valid ones
    let mut cells = column_paste(&before, ListField::Klemme, |i| format!("{}", 70 + i), 5);
    cells[2].value = " ".into();
    let out = w.list_set_cells(&cells, false).unwrap();
    assert_eq!(out.set, 0);
    assert_eq!(out.refused.iter().map(|r| r.index).collect::<Vec<_>>(), vec![2]);
    assert!(out.refused[0].reason.contains("leer"), "{}", out.refused[0].reason);
    assert_eq!(w.doc.table_data("klemmen").unwrap().rows, before.rows, "nothing changed");
    assert!(!w.doc.can_undo(), "and no undo step");

    // only the valid ones: a new step with the other four
    let out = w.list_set_cells(&cells, true).unwrap();
    assert_eq!((out.set, out.refused.len()), (4, 1), "{}", out.message);
    let after = w.doc.table_data("klemmen").unwrap();
    for (i, c) in cells.iter().enumerate().filter(|(i, _)| *i != 2) {
        let row = after.refs.iter().position(|r| r.syms == c.syms).unwrap();
        assert_eq!(after.rows[row][1], c.value, "cell {i}");
    }
    assert!(w.undo());
    assert_eq!(w.doc.table_data("klemmen").unwrap().rows, before.rows);
}

#[test]
fn a_cell_of_a_locked_device_changes_its_data_but_not_its_shape() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-grid-locked");
    let mut w = Workspace::open_ewf(p.path());
    let before = w.doc.table_data("geraete").unwrap();
    let row = before.refs.iter().find(|r| !r.syms.is_empty()).expect("a device row").clone();
    let sheet = w.doc.session.as_ref().unwrap().model(row.page).unwrap();
    let members: Vec<kxmodel::ElementId> = sheet.devices.iter().filter(|d| d.placement.is_some_and(|id| row.syms.contains(&id))).flat_map(|d| d.members.iter().copied()).collect();
    assert!(!members.is_empty());
    w.select_ids(row.page, members);
    assert!(kxcore::exec(&mut w, "mod.lock").ok);
    w.view.clear_selection();

    // the article is data: a lock on the drawing does not stop it, and the step is checked by the rules all the same
    let cells = vec![CellSet { field: ListField::Typ, syms: row.syms.clone(), value: "KX-GESPERRT".into(), tag: None, wires: vec![], objects: vec![], page: 0 }];
    let out = w.list_set_cells(&cells, false).unwrap();
    assert_eq!((out.set, out.refused.len()), (1, 0), "{}", out.message);
    assert!(w.undo());
    assert_eq!(w.doc.table_data("geraete").unwrap().rows, before.rows);
}
