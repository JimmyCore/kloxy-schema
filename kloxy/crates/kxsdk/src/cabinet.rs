//! Cabinet views on either store: adding a view with its housing sheet, completing a view with the devices of its place
//! and moving a device on the rails. The plans are `kxmodel::cabinet`; this module reads the register and applies them.

use kxewf::library::SymbolFile;
use kxmodel::cabinet::{layout, plan_move, plan_update};
use kxmodel::edit::{Edit, EditError, FormDef, HeadData, Schematic, SheetEdit, Splice};
use kxmodel::{CabMove, CabRail, CabinetEdit, CabinetUpdate, PlacementId, P};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

fn refused(s: impl Into<String>) -> EditError {
    EditError::Refused(s.into())
}

/// Where the housing stands on its sheet.
const HOUSING_AT: P = [240.0, 200.0];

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

/// Does the housing fit on a sheet whose frame is `frame`? The sheet has its drawing area inside the frame; the title block
/// takes the lower part.
fn fits(housing: &SymbolFile, frame: [f64; 4]) -> Result<(), String> {
    let sym_scale: f64 = housing.graphic.iter().find(|l| l.key() == b"scale").and_then(|l| l.value_str().trim().parse().ok()).filter(|s: &f64| *s > 0.0).unwrap_or(0.1);
    let k = 0.8 * 0.25 / sym_scale;
    let own = housing.frame();
    let (w_need, h_need) = (own[2] * k, own[3] * k);
    let (w_have, h_have) = (frame[2] - 100.0, frame[3] - 180.0);
    if w_need > w_have || h_need > h_have {
        return Err(format!(
            "Das Gehäuse „{}“ ist mit {:.0} × {:.0} pt zu gross für dieses Blatt ({:.0} × {:.0} pt frei). Dafür braucht es ein grösseres Formular.",
            housing.name(),
            w_need,
            h_need,
            w_have,
            h_have
        ));
    }
    Ok(())
}

/// Adds the cabinet view for `place`: a new sheet `number` on `form` named `title` with the housing, its rails and ducts;
/// the devices of the place then go onto the rails. Returns what that placed.
pub fn add_view<S: Schematic + ?Sized>(s: &mut S, number: i64, form: &Arc<FormDef>, title: &str, place: &str, housing: &SymbolFile) -> Result<CabinetUpdate, EditError> {
    if !housing.objects.iter().any(|o| o.head_value() == "Work") {
        return Err(refused("Dieses Symbol ist kein Schaltschrank-Gehäuse."));
    }
    if s.cabinets().view(place).is_some() {
        return Err(refused(format!("Für +{place} gibt es schon eine Schaltschrank-Ansicht.")));
    }
    let bytes = form.body.ewf().ok_or_else(|| refused("Das Formular ist nicht lesbar."))?;
    let frame = kxewf::doc::Doc::parse(bytes).map_err(|e| refused(e.to_string()))?.header().frame;
    fits(housing, frame).map_err(refused)?;
    let sheet = s.apply_sheet(&SheetEdit::Add { number, title: title.to_string(), form: form.clone() })?.ok_or_else(|| refused(format!("Blatt {number} wurde nicht angelegt.")))?;
    let mut head: HeadData = s.head(sheet).ok_or(EditError::NoSheet(sheet))?;
    head.place = place.to_string();
    s.apply_sheet(&SheetEdit::SetHead { sheet, head })?;
    let known: HashSet<PlacementId> = s.devices().placements().iter().map(|p| p.id).collect();
    s.apply(&Edit::Place { sheet, symbol: crate::ops::symbol(housing), at: HOUSING_AT, tag: None, turn: vec![], splice: Splice::default() })?;
    let placement = s.devices().placements().iter().find(|p| p.page == number && !known.contains(&p.id)).map(|p| p.id).ok_or_else(|| refused("Das Gehäuse konnte nicht platziert werden."))?;
    let rec = kxewf::cabview::new_view(housing, placement, place, HOUSING_AT);
    s.apply_cabinet(&CabinetEdit::Add { rec })?;
    update(s, place)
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

/// The primitives and positions of the view of `place`; `symbol` finds a symbol of the libraries by its id. `None` when
/// the view has no readable housing.
pub fn draw<S: Schematic + ?Sized>(s: &mut S, place: &str, symbol: &dyn Fn(&str) -> Option<SymbolFile>) -> Option<(Vec<kxmodel::draw::Prim>, kxewf::cabview::CabGeometry)> {
    let cabs = s.cabinets();
    draw_view(cabs.view(place)?, &cabs, &s.devices(), symbol)
}

/// The primitives and positions of `view`; its housing is a placement of `devs`.
pub fn draw_view(
    view: &kxmodel::CabinetRec,
    cabs: &kxmodel::Cabinets,
    devs: &kxmodel::Devices,
    symbol: &dyn Fn(&str) -> Option<SymbolFile>,
) -> Option<(Vec<kxmodel::draw::Prim>, kxewf::cabview::CabGeometry)> {
    let sign = devs.placement(view.housing)?.symbol.clone();
    kxewf::cabview::draw_view(view, &sign, &kxmodel::cabinet::items(view, devs, &cabs.types), symbol)
}
