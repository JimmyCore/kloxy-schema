//! Tauri-Befehle für SPS-E/A und Prinzipschema: Daten für die Fenster „Modul“, „Kanal zuweisen“, „Aggregat“, „Abgleich“,
//! „Datenpunkt“, „Katalog“ und die Medienwahl des Rohr-Werkzeugs. Geändert wird nichts hier: die Fenster führen ihre
//! Aktionen über `exec_arg` (`io.*`, `pr.*`) aus; diese Befehle lesen nur.

use crate::kern::CoreHandle;
use mscore::io::ControllerInfo;
use mscore::principle::{AggregateChoice, AggregateDefaults, CatalogOverview, MediumInfo, ReconFinding};
use mscore::{io, principle};
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

/// Steuergeräte des Projekts mit Kanälen und Belegung, dazu die geltenden Muster.
#[derive(Serialize)]
pub struct IoOverview {
    pub controllers: Vec<ControllerInfo>,
    /// die geltenden Muster (eigene, sonst die Vorgaben)
    pub patterns: Vec<String>,
    /// die eigenen Muster der Projektdatei (leer: es gelten die Vorgaben)
    pub own: Vec<String>,
}

#[tauri::command]
pub async fn io_overview(core: State<'_, CoreHandle>) -> Result<IoOverview, String> {
    core
        .call(|c| {
            let own = c.kp.as_ref().map(|k| k.controllers.clone()).unwrap_or_default();
            let patterns = io::patterns(c);
            IoOverview { controllers: io::controllers(c), patterns, own }
        })
        .await
}

fn dir(d: Option<String>) -> Option<PathBuf> {
    d.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).map(PathBuf::from)
}

/// Alle Aggregattypen und Produkte des Katalogs (`dir` leer = Katalogordner der Firma).
#[tauri::command]
pub async fn pr_catalog(dir_arg: Option<String>) -> Result<CatalogOverview, String> {
    Ok(principle::catalog_overview(dir(dir_arg).as_deref()))
}

#[derive(Serialize)]
pub struct Choices {
    pub choices: Vec<AggregateChoice>,
    /// die Typen kommen aus dem Katalog (sonst die eingebaute Liste)
    pub from_catalog: bool,
}

/// Typen, die der Dialog „Aggregat“ anbietet.
#[tauri::command]
pub async fn pr_choices(dir_arg: Option<String>) -> Result<Choices, String> {
    let (choices, from_catalog) = principle::aggregate_choices(dir(dir_arg).as_deref());
    Ok(Choices { choices, from_catalog })
}

/// Vorschlag für ein Aggregat auf einem Blatt: Anlage, nächste freie Nummer, Spaltenzahl.
#[tauri::command]
pub async fn pr_defaults(core: State<'_, CoreHandle>, page: i64, code: String, name: String) -> Result<Option<AggregateDefaults>, String> {
    core.call(move |c| principle::aggregate_defaults(c, page, &code, &name)).await
}

/// Befunde des Abgleichs mit ihren Handlungen.
#[tauri::command]
pub async fn pr_findings(core: State<'_, CoreHandle>, dir_arg: Option<String>) -> Result<Vec<ReconFinding>, String> {
    let d = dir(dir_arg);
    core.call(move |c| principle::reconcile_findings(c, d.as_deref().map(Path::new))).await
}

/// Medien für das Rohr-Werkzeug (Medientabelle der Firma, sonst die eingebaute Liste).
#[tauri::command]
pub async fn pr_media() -> Result<Vec<MediumInfo>, String> {
    Ok(principle::media(None))
}

/// Das gewählte Prinzip-Symbol für das Fenster „Datenpunkt“.
#[derive(Serialize)]
pub struct DpInfo {
    /// ein Symbol ist gewählt
    pub symbol: Option<i64>,
    pub page: i64,
    /// Beschriftung (AKS) des Symbols, falls es eine hat
    pub aks: Option<String>,
    /// die Datenpunkte stehen schon am Symbol
    pub shown: bool,
    /// Soll-Datenpunkte (Kürzel, Text) des Aggregats
    pub targets: Vec<(String, String)>,
}

#[tauri::command]
pub async fn pr_datapoint_info(core: State<'_, CoreHandle>) -> Result<DpInfo, String> {
    core
        .call(|c| {
            let page = c.sel_page;
            let sym = c.selection.iter().find_map(|i| c.session.as_ref().and_then(|s| s.sym_of_object(page, *i)));
            let (aks, shown) = match (sym, c.kp.as_ref()) {
                (Some(sy), Some(kp)) => (kp.plant.princ_labels.iter().find(|l| l.page == page && l.sym == sy).map(|l| l.aks.clone()).filter(|a| !a.is_empty()), kp.plant.dp_marks.iter().any(|d| d.page == page && d.sym == sy)),
                _ => (None, false),
            };
            let targets = aks.as_deref().map(|a| principle::datapoint_targets(c, a, None)).unwrap_or_default();
            DpInfo { symbol: sym, page, aks, shown, targets }
        })
        .await
}
