//! Cabinet views on an EWF project: adding a view with its housing sheet from the housing symbol file, and drawing a view
//! from the symbol files of its housing and devices. The plans are `kxsdk::api::cabinet`.

use kxewf::library::SymbolFile;
use kxmodel::edit::{Edit, EditError, FormDef, HeadData, Schematic, SheetEdit, Splice};
use kxmodel::{CabinetEdit, CabinetUpdate, PlacementId, P};
use std::collections::HashSet;
use std::sync::Arc;

fn refused(s: impl Into<String>) -> EditError {
    EditError::Refused(s.into())
}

/// Where the housing stands on its sheet.
const HOUSING_AT: P = [240.0, 200.0];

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
pub fn add_view<S: Schematic + ?Sized>(s: &mut S, number: i64, form: &Arc<FormDef>, title: &str, place: &str, def: &kxmodel::symbol::SymbolDefinition) -> Result<CabinetUpdate, EditError> {
    let housing = &kxewf::symdef::symbol_file_of(def).map_err(refused)?;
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
    s.apply(&Edit::Place { sheet, symbol: kxsdk::api::ops::symbol(def), at: HOUSING_AT, tag: None, turn: vec![], splice: Splice::default() })?;
    let placement = s.devices().placements().iter().find(|p| p.page == number && !known.contains(&p.id)).map(|p| p.id).ok_or_else(|| refused("Das Gehäuse konnte nicht platziert werden."))?;
    let rec = kxewf::cabview::new_view(housing, placement, place, HOUSING_AT);
    s.apply_cabinet(&CabinetEdit::Add { rec })?;
    kxsdk::api::cabinet::update(s, place)
}

/// The primitives and positions of the view of `place`; `symbol` finds a symbol of the libraries by its id. `None` when
/// the view has no readable housing.
pub fn draw<S: Schematic + ?Sized>(s: &mut S, place: &str, symbol: &dyn Fn(&str) -> Option<SymbolFile>) -> Option<(Vec<kxmodel::draw::Prim>, kxmodel::CabGeometry)> {
    let cabs = s.cabinets();
    draw_view(cabs.view(place)?, &cabs, &s.devices(), symbol)
}

/// The primitives and positions of `view`; its housing is a placement of `devs`.
pub fn draw_view(
    view: &kxmodel::CabinetRec,
    cabs: &kxmodel::Cabinets,
    devs: &kxmodel::Devices,
    symbol: &dyn Fn(&str) -> Option<SymbolFile>,
) -> Option<(Vec<kxmodel::draw::Prim>, kxmodel::CabGeometry)> {
    let sign = devs.placement(view.housing)?.symbol.clone();
    kxewf::cabview::draw_view(view, &sign, &kxmodel::cabinet::items(view, devs, &cabs.types), symbol)
}
