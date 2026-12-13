//! Import of the settings of the old egui program (`app.ron`).

use super::*;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::Path;

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Debug)]
pub(super) enum OldScroll {
    #[default]
    Continuous,
    Page,
}

/// The parts of the old section `settings_v2` or of the flat format that belong here (the rest is skipped).
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldUi {
    theme_mode: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldSheet {
    scroll_mode: OldScroll,
    grid: f64,
    grid_hidden: bool,
    grid_style: u8,
    pin_snap_off: bool,
    auto_dot_off: bool,
    show_paths: bool,
    no_retag: bool,
    pins_always: bool,
    paper: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldPaths {
    libraries: Vec<PathBuf>,
    forms_dir: Option<PathBuf>,
    template_project: Option<PathBuf>,
    articles_dir: Option<PathBuf>,
    company_dir: Option<PathBuf>,
    catalog_manager: bool,
    standard_manager: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldSymbols {
    favs: Vec<String>,
    recent: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldV2 {
    ui: OldUi,
    sheet: OldSheet,
    paths: OldPaths,
    symbols: OldSymbols,
}

/// The old flat format (key `app`).
#[derive(Deserialize, Default)]
#[serde(default)]
pub(super) struct OldFlat {
    libraries: Vec<PathBuf>,
    forms_dir: Option<PathBuf>,
    template_project: Option<PathBuf>,
    articles_dir: Option<PathBuf>,
    company_dir: Option<PathBuf>,
    theme_mode: u8,
    scroll_mode: OldScroll,
    grid: f64,
    grid_hidden: bool,
    grid_style: u8,
    pin_snap_off: bool,
    auto_dot_off: bool,
    show_paths: bool,
    no_retag: bool,
    pins_always: bool,
    sym_favs: Vec<String>,
    sym_recent: Vec<String>,
}

impl From<OldFlat> for OldV2 {
    fn from(o: OldFlat) -> Self {
        OldV2 {
            ui: OldUi { theme_mode: o.theme_mode },
            sheet: OldSheet {
                scroll_mode: o.scroll_mode,
                grid: o.grid,
                grid_hidden: o.grid_hidden,
                grid_style: o.grid_style,
                pin_snap_off: o.pin_snap_off,
                auto_dot_off: o.auto_dot_off,
                show_paths: o.show_paths,
                no_retag: o.no_retag,
                pins_always: o.pins_always,
                paper: 0,
            },
            paths: OldPaths {
                libraries: o.libraries,
                forms_dir: o.forms_dir,
                template_project: o.template_project,
                articles_dir: o.articles_dir,
                company_dir: o.company_dir,
                catalog_manager: false,
                standard_manager: false,
            },
            symbols: OldSymbols { favs: o.sym_favs, recent: o.sym_recent },
        }
    }
}

pub(super) fn path_text(p: &Path) -> String {
    p.display().to_string()
}

impl From<OldV2> for Settings {
    fn from(o: OldV2) -> Self {
        let mut s = Settings::default();
        // the new program is dark; whoever explicitly chose light or dark in the old program keeps that
        s.ui.theme_mode = o.ui.theme_mode.min(2);
        s.ui.paper = o.sheet.paper.min(2);
        s.ui.scroll = if o.sheet.scroll_mode == OldScroll::Page { "seite".into() } else { CHOICES.scroll.default.into() };
        s.sheet.grid = o.sheet.grid;
        s.sheet.grid_style = GRID_STYLES.get(o.sheet.grid_style as usize).copied().unwrap_or(CHOICES.grid_style.default).to_string();
        s.sheet.pin_snap = !o.sheet.pin_snap_off;
        s.sheet.auto_dots = !o.sheet.auto_dot_off;
        s.sheet.show_paths = o.sheet.show_paths;
        s.sheet.pins_always = o.sheet.pins_always;
        s.sheet.retag = !o.sheet.no_retag;
        s.paths.libraries = o.paths.libraries.iter().map(|p| path_text(p)).collect();
        s.paths.forms_dir = o.paths.forms_dir.map(|p| path_text(&p)).unwrap_or_default();
        s.paths.template_project = o.paths.template_project.map(|p| path_text(&p)).unwrap_or_default();
        s.paths.articles_dir = o.paths.articles_dir.map(|p| path_text(&p)).unwrap_or_default();
        s.paths.company_dir = o.paths.company_dir.map(|p| path_text(&p)).unwrap_or_default();
        s.paths.catalog_manager = o.paths.catalog_manager;
        s.paths.standard_manager = o.paths.standard_manager;
        s.symbols = SymbolSettings { favs: o.symbols.favs, recent: o.symbols.recent, ..Default::default() };
        s.sanitize();
        s
    }
}

/// The settings from an old `app.ron` (read only). `None` when there is none or it holds nothing.
/// Of the old values these apply: folders, grid, snap, junctions, scrolling, symbol favourites, theme mode. The grid
/// visibility (`grid_hidden`) belongs to F7 in the Tauri program and is not imported.
pub fn import_legacy(file: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(file).ok()?;
    let map = ron::from_str::<HashMap<String, String>>(&text).ok()?;
    let old: OldV2 = match map.get("settings_v2").and_then(|v| ron::from_str::<OldV2>(v).ok()) {
        Some(v) => v,
        None => ron::from_str::<OldFlat>(map.get("app")?).ok()?.into(),
    };
    Some(old.into())
}
