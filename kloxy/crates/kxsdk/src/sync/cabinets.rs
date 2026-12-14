//! The cabinet views: a view the source holds is made in the target (its housing is a device the sheets already carry), and
//! its device list and the ranges of its rails follow the source's.

use super::{IdMap, Run, SyncStore};
use kxmodel::cabinet::rails;
use kxmodel::edit::{Edit, Splice};
use kxmodel::symbol::Component;
use kxmodel::{CabSlot, CabinetEdit, CabinetRec, PlacementId};
use std::collections::HashSet;

/// Sheets (by number) a sync is limited to; `None`: all.
type Pages<'a> = Option<&'a HashSet<i64>>;

/// A view of the source in the terms of the target: its housing, its list and how many entries each rail shows. `None`
/// when the housing has no counterpart there. An entry without a counterpart is left out.
pub(super) fn mapped(view: &CabinetRec, map: &IdMap) -> Option<(PlacementId, Vec<CabSlot>, Vec<usize>)> {
    let housing = map.placements.to_target(view.housing)?;
    let to = |s: &CabSlot| match s {
        CabSlot::Break => Some(CabSlot::Break),
        CabSlot::Device(id) => map.placements.to_target(*id).map(CabSlot::Device),
    };
    let list: Vec<CabSlot> = view.list.iter().filter_map(to).collect();
    let counts = rails(view)
        .iter()
        .map(|r| {
            let (from, to_) = (r.first - 1, (r.first - 1 + r.count).min(view.list.len()));
            view.list.get(from..to_).map(|part| part.iter().filter_map(to).count()).unwrap_or(0)
        })
        .collect();
    Some((housing, list, counts))
}

/// The number of entries each rail of `view` shows.
pub(super) fn counts(view: &CabinetRec) -> Vec<usize> {
    rails(view).iter().map(|r| r.count).collect()
}

/// Places the housing of `view` in the target, on the sheet that corresponds to the one it stands on in the source, and pairs
/// the new placement with it. A housing the target cannot place stays unpaired: the view is left out.
fn place_housing<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &mut IdMap, view: &CabinetRec) {
    let devs = source.devices();
    let Some(housing) = devs.placement(view.housing) else { return };
    let Some(tsheet) = source.open_sheet(housing.page).and_then(|s| map.target_of(s)) else { return };
    let Some(tpage) = run.t.sheets().iter().find(|i| run.t.sheet_of(i.number) == Some(tsheet)).map(|i| i.number) else { return };
    let known: HashSet<PlacementId> = run.t.devices().placements().iter().map(|p| p.id).collect();
    let tag = devs.tagged_of(view.housing).map(|t| t.tag().to_string());
    let edit = Edit::Place { sheet: tsheet, symbol: run.o.symbol(&housing.symbol), at: view.at, tag, turn: vec![], splice: Splice::default() };
    if run.apply(super::Tally::Create, edit).is_none() {
        return;
    }
    if let Some(new) = run.t.devices().placements().iter().find(|p| p.page == tpage && !known.contains(&p.id)) {
        map.placements.insert(view.housing, new.id);
    }
}

/// Makes the views of the target those of the source.
pub(super) fn sync_cabinets<S: SyncStore, T: SyncStore>(source: &mut S, run: &mut Run<T>, map: &mut IdMap, pages: Pages) {
    let src = source.cabinets();
    let src_devs = source.devices();
    // the dimensions of the device types come first: the views read them
    let known = run.t.cabinets().types;
    for t in src.types.iter().filter(|t| !known.contains(t)) {
        match run.t.apply_cabinet(&CabinetEdit::SetType { typ: t.clone() }) {
            Ok(()) => run.done(super::Tally::Other, None),
            Err(e) => run.r.refused.push(super::Refusal { sheet: None, edit: format!("Maße des Typs {}", t.typ), error: e }),
        }
    }
    for sv in &src.views {
        let page = src_devs.placement(sv.housing).map(|p| p.page).unwrap_or(0);
        if pages.is_some_and(|p| !p.contains(&page)) {
            continue;
        }
        if map.placements.to_target(sv.housing).is_none() {
            place_housing(source, run, map, sv);
        }
        let Some((housing, list, counts_now)) = mapped(sv, map) else { continue };
        let have = run.t.cabinets().view(&sv.place).cloned();
        if have.is_none() {
            let comps = sv.comps.iter().map(|c| kxmodel::CabComp { first: if c.component == Component::Rail { 1 } else { 0 }, count: 0, ..c.clone() }).collect();
            let rec = CabinetRec { housing, comps, list: Vec::new(), ..sv.clone() };
            if let Err(e) = run.t.apply_cabinet(&CabinetEdit::Add { rec }) {
                run.r.refused.push(super::Refusal { sheet: None, edit: format!("Schaltschrank-Ansicht +{}", sv.place), error: e });
                continue;
            }
            run.done(super::Tally::Create, None);
        }
        let now = run.t.cabinets().view(&sv.place).cloned();
        if now.as_ref().is_some_and(|n| n.list == list && counts(n) == counts_now) {
            continue;
        }
        match run.t.apply_cabinet(&CabinetEdit::SetList { place: sv.place.clone(), list, counts: counts_now }) {
            Ok(()) => run.done(super::Tally::Other, None),
            Err(e) => run.r.refused.push(super::Refusal { sheet: None, edit: format!("Geräteliste von +{}", sv.place), error: e }),
        }
    }
}
