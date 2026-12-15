//! Cabinet views on either store: adding a view with its housing sheet, completing a view with the devices of its place
//! and moving a device on the rails. The plans are `kxmodel::cabinet`; this module reads the register and applies them.

use kxmodel::cabinet::{layout, plan_move, plan_update};
use kxmodel::edit::{EditError, Schematic};
use kxmodel::{CabMove, CabRail, CabinetEdit, CabinetUpdate, PlacementId};
use std::collections::HashMap;

fn refused(s: impl Into<String>) -> EditError {
    EditError::Refused(s.into())
}

/// The place (without its sign) of every sheet by its number.
pub fn sheet_places<S: Schematic + ?Sized>(s: &mut S) -> HashMap<i64, String> {
    let mut out = HashMap::new();
    for info in s.sheets() {
        if let Some(head) = s.open_sheet(info.number).and_then(|id| s.head(id)) {
            out.insert(info.number, head.place.trim().trim_matches('-').trim_start_matches('+').to_string());
        }
    }
    out
}

/// The places that have a cabinet view, in the order of the views.
pub fn places<S: Schematic + ?Sized>(s: &mut S) -> Vec<String> {
    s.cabinets().views.into_iter().map(|v| v.place).collect()
}

/// The sheet that carries the view of `place`.
pub fn page_of<S: Schematic + ?Sized>(s: &mut S, place: &str) -> Option<i64> {
    let view = s.cabinets().view(place)?.clone();
    s.devices().placement(view.housing).map(|p| p.page)
}

/// The devices on the rails of the view of `place`, left to right.
pub fn rails<S: Schematic + ?Sized>(s: &mut S, place: &str) -> Result<Vec<CabRail>, String> {
    let cabs = s.cabinets();
    let view = cabs.view(place).ok_or_else(|| format!("Kein Schaltschrank-Blatt für +{place} gefunden."))?;
    layout(view, &s.devices(), &cabs.types)
}

/// Completes the view of `place` with the devices of its place that are not on the rails. Changes nothing when none is
/// missing.
pub fn update<S: Schematic + ?Sized>(s: &mut S, place: &str) -> Result<CabinetUpdate, EditError> {
    let cabs = s.cabinets();
    let view = cabs.view(place).ok_or_else(|| refused(format!("Kein Schaltschrank-Blatt für +{place} gefunden.")))?.clone();
    let places = sheet_places(s);
    let (plan, done) = plan_update(&view, &s.devices(), &cabs.types, &|n| places.get(&n).cloned().unwrap_or_default()).map_err(refused)?;
    if !done.added.is_empty() {
        s.apply_cabinet(&CabinetEdit::SetList { place: place.to_string(), list: plan.list, counts: plan.counts })?;
    }
    Ok(done)
}

/// Moves the device `sym` (with its sub devices) on the rails of the view of `place`.
pub fn move_device<S: Schematic + ?Sized>(s: &mut S, place: &str, sym: PlacementId, mv: CabMove) -> Result<(), EditError> {
    let cabs = s.cabinets();
    let view = cabs.view(place).ok_or_else(|| refused(format!("Kein Schaltschrank-Blatt für +{place} gefunden.")))?;
    let plan = plan_move(view, &s.devices(), &cabs.types, sym, mv).map_err(refused)?;
    s.apply_cabinet(&CabinetEdit::SetList { place: place.to_string(), list: plan.list, counts: plan.counts })
}

/// The list of the view of `place` as the plan of a move would leave it, without changing anything.
pub fn preview_move<S: Schematic + ?Sized>(s: &mut S, place: &str, sym: PlacementId, mv: CabMove) -> Result<Vec<CabRail>, String> {
    let cabs = s.cabinets();
    let view = cabs.view(place).ok_or_else(|| format!("Kein Schaltschrank-Blatt für +{place} gefunden."))?;
    let plan = plan_move(view, &s.devices(), &cabs.types, sym, mv)?;
    let after = view.with_list(&plan.list, &plan.counts)?;
    layout(&after, &s.devices(), &cabs.types)
}
