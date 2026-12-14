//! Read-only PLC data: module catalog, data points that need a channel, overview of the open project.

use super::selection;
use crate::workspace::Workspace;
use kxplant::plc::native::{derive_with, Derived};
use kxplant::plc::view::{self as pv, ModuleSummary, PlcOverview};
use kxplc::{Catalog, Demand, ModuleType};

/// PLC data of the open project: from the drawing and the seats, with jumpers, settings and signals from the project
/// file.
pub(crate) fn derived(w: &Workspace, cat: &Catalog) -> Option<Derived> {
    let stored = w.doc.plc_record();
    let devs = w.doc.devices();
    let nat = native(w)?;
    Some(derive_with(&devs, &nat, cat, &stored, &w.doc.seats()))
}

/// The cards and channels in the drawing of the open project, on either store.
pub(crate) fn native(w: &Workspace) -> Option<kxewf::session::plcnative::NativePlc> {
    match (&w.doc.session, &w.doc.kloxy) {
        (Some(s), _) => Some(s.native_plc()),
        (None, Some(_)) => Some(kxplant::plc::native::read_model(&w.doc.devices())),
        _ => None,
    }
}

/// Folder of the company's own module data: `<company>/SPS`.
pub fn company_plc_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("SPS")
}

/// Shipped manufacturer data plus the company's own (the same order number replaces).
pub fn plc_catalog() -> Catalog {
    Catalog::with_company(&company_plc_dir()).0
}

/// Search in the module catalog. `family` limits to what fits into a station of that family.
pub fn catalog_search(query: &str, family_id: Option<&str>, kind: Option<&str>, class: Option<&str>, signal: Option<&str>, with_old: bool) -> Vec<ModuleSummary> {
    pv::search(&plc_catalog(), query, family_id, kind, class, signal, with_old)
}

/// A model with all data (terminals, channels, settings, rules, source).
pub fn module_detail(typ: &str) -> Option<ModuleType> {
    plc_catalog().get(typ).cloned()
}

/// Data points of the plant model that need a channel, with the signal from the product catalog.
pub fn demands(w: &Workspace) -> Vec<Demand> {
    let Some(plant) = w.doc.plant_model().filter(|p| !p.aggregates.is_empty()) else { return Vec::new() };
    let (_, cat) = crate::plant::principle::open_catalog(None);
    pv::demands(plant, &cat)
}

/// Everything for the "Steuerung" tab of the open project.
pub fn overview(w: &Workspace) -> PlcOverview {
    let cat = plc_catalog();
    let d = derived(w, &cat).unwrap_or_default();
    // principle diagrams that carry PLC symbols (loaded sheets): there they are not devices
    let mut on_principle: Vec<i64> = w
        .doc
        .loaded_pages()
        .into_iter()
        .filter(|n| w.doc.is_principle_sheet(*n) && w.doc.model(*n).is_some_and(|m| m.devices.iter().any(|d| kxsdk::library::plc::is_plc_symbol(&d.symbol_name))))
        .collect();
    on_principle.sort();
    pv::overview(&w.doc.devices(), on_principle, &d, &demands(w), &cat, selection(w))
}
