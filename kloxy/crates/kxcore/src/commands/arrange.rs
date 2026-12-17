//! Align, distribute and snap the selected units.

use super::{done, failed, CommandOut};
use crate::workspace::Workspace;
use kxsdk::api::editing::arrange::{align_plan, arrange_units, distribute_plan, Align};
use std::collections::BTreeSet;

/// Moves units (devices, single objects) by their offsets as one undo step; wires follow. Ids stay when moving, so the
/// selection and the other units need no update.
fn move_units(w: &mut Workspace, page: i64, moves: Vec<(Vec<kxmodel::ElementId>, f64, f64)>, what: &str) -> CommandOut {
    let moves: Vec<(Vec<kxmodel::ElementId>, [f64; 2])> = moves.into_iter().map(|(ids, dx, dy)| (ids, [dx, dy])).collect();
    match w.doc.move_units(page, &moves) {
        Ok(n) => done(w, format!("{what}: {n} verschoben."), vec![page]),
        Err(e) => failed(w, e.to_string()),
    }
}

fn units_of(w: &mut Workspace, page: i64) -> Vec<kxsdk::api::editing::arrange::Unit> {
    let items = w.doc.page_items(page);
    let sel: BTreeSet<kxmodel::ElementId> = w.sel_ids().into_iter().collect();
    match w.doc.model(page) {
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
    move_units(w, page, moves, what)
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
    move_units(w, page, moves, "Gleichmässig verteilt")
}

/// Selection onto the grid: each unit by its lower left corner.
pub(super) fn to_grid(w: &mut Workspace) -> CommandOut {
    let page = w.view.sel_page();
    let units = units_of(w, page);
    if units.is_empty() {
        return failed(w, "Am Raster: Objekte wählen.");
    }
    let h = w.doc.header(page).unwrap_or_default();
    let grid = if h.grid > 0.0 { h.grid } else { 10.0 };
    let moves = units
        .into_iter()
        .map(|u| {
            let x = h.zero[0] + ((u.b[0] - h.zero[0]) / grid).round() * grid;
            let y = h.zero[1] + ((u.b[1] - h.zero[1]) / grid).round() * grid;
            (u.ids, x - u.b[0], y - u.b[1])
        })
        .collect();
    move_units(w, page, moves, "Am Raster")
}
