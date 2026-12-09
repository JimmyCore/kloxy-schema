//! Align, distribute and snap the selected units.

use super::{done, failed, CommandOut};
use crate::draw::tools::follow_route;
use crate::workspace::Workspace;
use kxsdk::editing::arrange::{align_plan, arrange_units, distribute_plan, Align};
use std::collections::BTreeSet;

/// Moves units (devices, single objects) by their offsets; wires follow.
/// Ids stay when moving, so the selection and the other units need no update.
fn move_units(w: &mut Workspace, page: i64, moves: Vec<(Vec<kxmodel::ElementId>, f64, f64)>) -> usize {
    let mut moved = 0;
    for (ids, dx, dy) in moves {
        if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
            continue;
        }
        let s = w.doc.session.as_mut().expect("schematic open: exec_arg checks is_open before every command");
        s.move_with_wires(page, &ids, [dx, dy], &follow_route, true);
        moved += 1;
    }
    moved
}

fn units_of(w: &mut Workspace, page: i64) -> Vec<kxsdk::editing::arrange::Unit> {
    let items = w.doc.page_items(page);
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    match w.doc.session.as_ref().and_then(|s| s.model(page)) {
        Some(m) => arrange_units(&m, &items, &sel),
        None => vec![],
    }
}

pub(super) fn align(w: &mut Workspace, a: Align, what: &str) -> CommandOut {
    let page = w.view.sel_page();
    let units = units_of(w, page);
    if units.len() < 2 {
        return failed(w, "Ausrichten: mindestens zwei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = align_plan(&boxes, a);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.doc.checkpoint();
    let n = move_units(w, page, moves);
    w.doc.touch(page);
    done(w, format!("{what}: {n} verschoben."), vec![page])
}

pub(super) fn distribute(w: &mut Workspace, horizontal: bool) -> CommandOut {
    let page = w.view.sel_page();
    let units = units_of(w, page);
    if units.len() < 3 {
        return failed(w, "Verteilen: mindestens drei Geräte oder Objekte wählen.");
    }
    let boxes: Vec<[f64; 4]> = units.iter().map(|u| u.b).collect();
    let plan = distribute_plan(&boxes, horizontal);
    let moves = units.into_iter().zip(plan).map(|(u, (dx, dy))| (u.ids, dx, dy)).collect();
    w.doc.checkpoint();
    let n = move_units(w, page, moves);
    w.doc.touch(page);
    done(w, format!("Gleichmässig verteilt: {n} verschoben."), vec![page])
}

/// Selection onto the grid: each unit by its lower left corner.
pub(super) fn to_grid(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let units = units_of(w, page);
    if units.is_empty() {
        return failed(w, "Am Raster: Objekte wählen.");
    }
    let h = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).unwrap_or_default();
    let grid = if h.grid > 0.0 { h.grid } else { 10.0 };
    let moves = units
        .into_iter()
        .map(|u| {
            let x = h.zero[0] + ((u.b[0] - h.zero[0]) / grid).round() * grid;
            let y = h.zero[1] + ((u.b[1] - h.zero[1]) / grid).round() * grid;
            (u.ids, x - u.b[0], y - u.b[1])
        })
        .collect();
    w.doc.checkpoint();
    let n = move_units(w, page, moves);
    w.doc.touch(page);
    done(w, format!("Am Raster: {n} verschoben."), vec![page])
}
