//! Tauri commands for PLC I/O and the principle schematic: data for the panels „Modul“, „Kanal zuweisen“, „Aggregat“,
//! „Abgleich“, „Datenpunkt“, „Katalog“ and the media choice of the pipe tool. Nothing changes here: the panels run their
//! actions through `exec_arg` (`io.*`, `pr.*`); these commands only read.

use crate::kern::CoreHandle;
use kxcore::principle::{AggregateChoice, AggregateDefaults, CatalogOverview, MediumInfo};
use kxcore::{io, principle};
use kxplant::io::ControllerInfo;
use kxplant::principle::recon::ReconFinding;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

/// Controllers of the project with channels and use, and the patterns that apply.
#[derive(Serialize)]
pub struct IoOverview {
    pub controllers: Vec<ControllerInfo>,
    /// the patterns that apply (own ones, otherwise the defaults)
    pub patterns: Vec<String>,
    /// the own patterns of the project file (empty: the defaults apply)
    pub own: Vec<String>,
}

#[tauri::command]
pub async fn io_overview(core: State<'_, CoreHandle>) -> Result<IoOverview, String> {
    core.call(|c| {
        let own = c.doc.kp.as_ref().map(|k| k.controllers.clone()).unwrap_or_default();
        let patterns = io::patterns(c);
        IoOverview { controllers: io::controllers(c), patterns, own }
    })
    .await
}

fn dir(d: Option<String>) -> Option<PathBuf> {
    d.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// All aggregate types and products of the catalog (`dir` empty = catalog folder of the company).
#[tauri::command]
pub async fn pr_catalog(dir_arg: Option<String>) -> Result<CatalogOverview, String> {
    Ok(principle::catalog_overview(dir(dir_arg).as_deref()))
}

#[derive(Serialize)]
pub struct Choices {
    pub choices: Vec<AggregateChoice>,
    /// the types come from the catalog (otherwise the built-in list)
    pub from_catalog: bool,
}

/// Types the dialog „Aggregat“ offers.
#[tauri::command]
pub async fn pr_choices(dir_arg: Option<String>) -> Result<Choices, String> {
    let (choices, from_catalog) = principle::aggregate_choices(dir(dir_arg).as_deref());
    Ok(Choices { choices, from_catalog })
}

/// Proposal for an aggregate on a sheet: plant, next free number, column count.
#[tauri::command]
pub async fn pr_defaults(core: State<'_, CoreHandle>, page: i64, code: String, name: String) -> Result<Option<AggregateDefaults>, String> {
    core.call(move |c| principle::aggregate_defaults(c, page, &code, &name)).await
}

/// Findings of the reconciliation with their actions.
#[tauri::command]
pub async fn pr_findings(core: State<'_, CoreHandle>, dir_arg: Option<String>) -> Result<Vec<ReconFinding>, String> {
    let d = dir(dir_arg);
    core.call(move |c| principle::reconcile_findings(c, d.as_deref().map(Path::new))).await
}

/// Media for the pipe tool (media table of the company, otherwise the built-in list).
#[tauri::command]
pub async fn pr_media() -> Result<Vec<MediumInfo>, String> {
    Ok(principle::media(None))
}

/// The chosen principle symbol for the panel „Datenpunkt“.
#[derive(Serialize)]
pub struct DpInfo {
    /// a symbol is chosen
    pub symbol: Option<kxmodel::PlacementId>,
    pub page: i64,
    /// label (AKS) of the symbol, if it has one
    pub aks: Option<String>,
    /// the data points are at the symbol already
    pub shown: bool,
    /// expected data points (code, text) of the aggregate
    pub targets: Vec<(String, String)>,
}

#[tauri::command]
pub async fn pr_datapoint_info(core: State<'_, CoreHandle>) -> Result<DpInfo, String> {
    core.call(|c| {
        let page = c.view.sel_page();
        let sym = c.sel_ids().into_iter().find_map(|i| c.doc.session.as_ref().and_then(|s| s.placement_of_object(page, i)));
        let (aks, shown) = match (sym, c.doc.kp.as_ref()) {
            (Some(sy), Some(kp)) => {
                (kp.plant.princ_labels.iter().find(|l| l.page == page && l.sym == sy).map(|l| l.aks.clone()).filter(|a| !a.is_empty()), kp.plant.dp_marks.iter().any(|d| d.page == page && d.sym == sy))
            }
            _ => (None, false),
        };
        let targets = aks.as_deref().map(|a| principle::datapoint_targets(c, a, None)).unwrap_or_default();
        DpInfo { symbol: sym, page, aks, shown, targets }
    })
    .await
}
