//! The settings: one registry of typed definitions, three layers (user, company, project), one resolver.
//!
//! A definition (`catalog`) says what a setting is: key, labels, scopes, level, kind of value and where each layer keeps it.
//! `Setting::resolve` gives the value and its origin; the window, the search, the command line and the AI work with the
//! definitions through [`Def`]. Nothing else in the program reads the files of the layers.
//!
//! The user layer is this structure in one file in the user folder.
//!
//! File: `%APPDATA%\kloxy\einstellungen.json` (format 1). Never an API key: those are in the keychain
//! (`kxai::secrets`). The file is written through a temporary file (`.json.tmp`, then rename).
//! When the file is missing, the settings of the old egui program are imported (`%APPDATA%\Schema-Editor\data\app.ron`,
//! read only, never changed) and written to the new file at once.
//!
//! The core knows one place for the current state (`current`, `update`). What acts in the core reads it through small
//! accessors (`grid_override`, `pin_snap`, `auto_dots`, `company_dir`, `catalog_dir`, `media_dir`, `forms_dir` …); what
//! the UI draws (theme, scrolling, grid look) it fetches as a whole (`settings_get`). Without `init()` the defaults
//! apply, so tests stay independent of the machine. Tests use only temp folders (`set_file`).
//!
//! Command `app.settings` (also without an open schematic): argument `key=value;…`, e.g. `raster=5;rasterform=kreuze`
//! (keys see `args_to_patch`); without argument it reports the state.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};

mod access;
pub mod admin;
mod aks;
mod catalog;
mod command;
pub mod company;
mod cx;
mod def;
mod effect;
mod file;
mod legacy;
mod numbering;
mod resolver;
mod setting;
mod sheets;
mod view;
mod write;

pub use crate::check::norm_rules::ColourRule;
pub use access::*;
pub use aks::{AksCode, AksSetting};
pub use catalog::*;
pub use command::{args_to_patch, command, summary};
pub use cx::{CompanyData, Cx};
pub use def::{Area, Automatic, Effect, Kind, Level, Meta, Opt, Placeholder, Preview, Scope, Touch};
pub use effect::{EffectPreview, Existing, Touched};
use file::{in_scope, legacy_file, HERE};
pub use file::{load_from, save_to, set_file, set_legacy_file, settings_file, SettingsHere};
pub use legacy::import_legacy;
pub use numbering::TerminalNumbering;
pub use resolver::{Origin, ResolvedValue};
pub use setting::{CompanyField, Def, ProjectField, Setting, UserField, Val};
pub use sheets::{assigned_forms, dcc_of, type_key, type_of_key};
pub use view::{definitions, find, search, user_values, view, SettingView};

pub const FORMAT: u32 = 1;

/// Look of the UI.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct UiSettings {
    /// 0 = as the system, 1 = light, 2 = dark
    pub theme_mode: u8,
    /// Page colour on screen: 0 = light (paper), 1 = dark, 2 = as the UI. Print and file stay white.
    pub paper: u8,
    /// Mouse wheel: `fliessend` (pages one below the other) or `seite` (one whole page per notch)
    pub scroll: String,
    /// Colour scheme of the UI: `standard`, `feldbus` or `dracula` (Dracula is always dark)
    pub scheme: String,
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings { theme_mode: 2, paper: 2, scroll: "fliessend".into(), scheme: "standard".into() }
    }
}

/// Drawing: grid, snap, junctions, paths.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SheetSettings {
    /// Grid spacing in points; 0 = the page's (else 10)
    pub grid: f64,
    /// Grid look: `punkte`, `kreuze`, `linien`
    pub grid_style: String,
    /// Crosshair in the drawing tools: `klein` (24 px at the snap point), `ganz` (across the whole view) or `aus` (Windows pointer)
    pub crosshair: String,
    /// Snap radius in screen pixels (4 to 30, default 10): how close the pointer must be to a pin, wire end or wire
    pub snap_radius_px: f64,
    /// small patch of grid dots around the crosshair in the drawing tools while the grid (F7) is off
    pub local_grid: bool,
    /// snap to device pins (off: only grid, wire ends and junctions)
    pub pin_snap: bool,
    /// set junctions automatically when a new wire ends on another
    pub auto_dots: bool,
    /// snap tracking: the pointer follows horizontal and vertical tracks from pins and wire ends
    pub track: bool,
    /// form columns (path division) as guide lines
    pub show_paths: bool,
    /// always show pin points
    pub pins_always: bool,
    /// copied devices next to the original get the next free tag
    pub retag: bool,
    /// a selection frame from right to left selects everything it touches (as in AutoCAD); off (default): in both directions
    /// only what is fully enclosed, a wire through the frame stays unselected
    pub crossing_select: bool,
    /// guide lines when placing and moving devices: same height or alignment as pins of other devices, middle of a path
    pub align_guides: bool,
}

impl Default for SheetSettings {
    fn default() -> Self {
        SheetSettings {
            grid: 0.0,
            grid_style: "punkte".into(),
            crosshair: "klein".into(),
            snap_radius_px: SNAP_RADIUS_PX,
            local_grid: true,
            pin_snap: true,
            auto_dots: true,
            track: true,
            show_paths: false,
            pins_always: false,
            retag: true,
            crossing_select: false,
            align_guides: true,
        }
    }
}

/// Folders and roles. Empty = default.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct PathSettings {
    /// symbol libraries (`.ewl` folders); the first is the standard library
    pub libraries: Vec<String>,
    pub forms_dir: String,
    pub template_project: String,
    pub articles_dir: String,
    /// catalog (unit types, products); empty = `<Firma>/Katalog`
    pub catalog_dir: String,
    /// media table (`Medien.json`); empty = the company folder
    pub media_dir: String,
    /// company folder (profile, macros, networks, standard); empty = `%APPDATA%\kloxy\Firma`
    pub company_dir: String,
    /// maintains the company catalog
    pub catalog_manager: bool,
    /// maintains the company standard
    pub standard_manager: bool,
    /// the name the change log of the company standard shows for this person's changes
    pub manager_name: String,
}

/// Symbol list: favourites and recently used (library ids like `ETM019`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SymbolSettings {
    pub favs: Vec<String>,
    pub recent: Vec<String>,
    /// how often a symbol was placed (id upper case): the search prefers often placed ones among equally good hits
    pub uses: std::collections::BTreeMap<String, u32>,
    /// libraries in their order, with own name and on/off (`kxsdk::symbols::libs`, Einstellungen › Bibliotheken)
    pub libraries: Vec<kxsdk::symbols::libs::LibPref>,
    /// still offer third-party symbols that have an own version (else only the own one)
    pub show_duplicates: bool,
}

/// At most this many symbols are counted in `SymbolSettings::uses` (the most placed stay).
pub const USES_MAX: usize = 400;

/// AI tasks: defaults for new tasks, changeable in the task.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TaskSettings {
    /// mode of new tasks: `fragen`, `planen`, `freigabe`, `automatisch`
    pub mode: String,
    /// have the plan approved first when it touches more than one page (also in the modes with approval and automatic)
    pub plan_multi: bool,
    /// the automatic mode (accepts by itself when the check gate passes) can be chosen
    pub allow_auto: bool,
    /// cost limit per task in dollars; 0 = none
    pub cost_limit: f64,
    /// daily limit over all tasks in dollars; 0 = none
    pub day_limit: f64,
    /// Windows notification when a task is done or needs something and the window is not in front
    pub notify: bool,
}

impl Default for TaskSettings {
    fn default() -> Self {
        TaskSettings { mode: "freigabe".into(), plan_multi: true, allow_auto: true, cost_limit: 2.0, day_limit: 0.0, notify: true }
    }
}

pub const TASK_MODES: [&str; 4] = ["fragen", "planen", "freigabe", "automatisch"];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct Settings {
    pub format: u32,
    pub ui: UiSettings,
    pub sheet: SheetSettings,
    pub paths: PathSettings,
    pub symbols: SymbolSettings,
    pub tasks: TaskSettings,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { format: FORMAT, ui: UiSettings::default(), sheet: SheetSettings::default(), paths: PathSettings::default(), symbols: SymbolSettings::default(), tasks: TaskSettings::default() }
    }
}

/// Default snap radius in screen pixels.
pub const SNAP_RADIUS_PX: f64 = 10.0;

impl Settings {
    /// Brings values into the allowed range (neither the UI nor the file may bring in nonsense).
    pub fn sanitize(&mut self) {
        self.format = FORMAT;
        for d in ALL {
            d.clean_user(self);
        }
        self.paths.libraries = self.paths.libraries.iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).fold(vec![], |mut v, l| {
            if !v.contains(&l) {
                v.push(l);
            }
            v
        });
        self.symbols.recent.truncate(24);
        if self.symbols.uses.len() > USES_MAX {
            let mut v: Vec<(String, u32)> = std::mem::take(&mut self.symbols.uses).into_iter().collect();
            v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
            v.truncate(USES_MAX);
            self.symbols.uses = v.into_iter().collect();
        }
        if !TASK_MODES.contains(&self.tasks.mode.as_str()) || (self.tasks.mode == "automatisch" && !self.tasks.allow_auto) {
            self.tasks.mode = "freigabe".into();
        }
        let c = self.tasks.cost_limit;
        self.tasks.cost_limit = if c.is_finite() && c > 0.0 { (c * 100.0).round().clamp(1.0, 100_000.0) / 100.0 } else { 0.0 };
        let d = self.tasks.day_limit;
        self.tasks.day_limit = if d.is_finite() && d > 0.0 { (d * 100.0).round().clamp(1.0, 1_000_000.0) / 100.0 } else { 0.0 };
    }
}

// ------------------------------------------------------------------ State

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

fn default_settings() -> &'static Settings {
    static D: OnceLock<Settings> = OnceLock::new();
    D.get_or_init(Settings::default)
}

/// The current state (without `init` the defaults).
pub fn current() -> Settings {
    if let Some(s) = in_scope(|sc| sc.settings.clone().unwrap_or_else(|| default_settings().clone())) {
        return s;
    }
    CURRENT.read().ok().and_then(|g| g.clone()).unwrap_or_else(|| default_settings().clone())
}

/// Small read access without a copy.
pub fn with<R>(f: impl FnOnce(&Settings) -> R) -> R {
    let mut f = Some(f);
    let here = HERE.with(|h| h.borrow().as_ref().map(|sc| (f.take().expect("called once"))(sc.settings.as_ref().unwrap_or_else(|| default_settings()))));
    if let Some(r) = here {
        return r;
    }
    let f = f.expect("called once");
    match CURRENT.read() {
        Ok(g) => match g.as_ref() {
            Some(s) => f(s),
            None => f(default_settings()),
        },
        Err(_) => f(default_settings()),
    }
}

/// Effects that not every access looks up itself: the core's company folder.
fn apply(s: &Settings) {
    let dir = s.paths.company_dir.trim();
    crate::docs::projdata::set_company_dir(if dir.is_empty() { None } else { Some(PathBuf::from(dir)) });
}

/// Takes `s` over. With `folders` the company folder of the settings applies to the thread too; without, a folder the
/// thread has of its own (`CompanyDirHere`) stays.
fn store(s: Settings, folders: bool) {
    let dir = s.paths.company_dir.trim().to_string();
    let here = in_scope(|sc| sc.settings = Some(s.clone()));
    if here.is_some() {
        if folders {
            // the folder of the settings, else the thread's own
            let own = in_scope(|sc| sc.company.clone()).flatten();
            crate::docs::projdata::replace_company_dir_here((!dir.is_empty()).then(|| PathBuf::from(dir)).or(own));
        }
        return;
    }
    apply(&s);
    if let Ok(mut g) = CURRENT.write() {
        *g = Some(s);
    }
}

/// Program start: read the file, else import the old `app.ron` (and write it at once), else the defaults.
/// Afterwards the state applies in the whole core.
pub fn init() -> Settings {
    let file = settings_file();
    let mut s = file.as_deref().and_then(load_from);
    if s.is_none() {
        s = legacy_file().and_then(|f| import_legacy(&f));
        if let (Some(st), Some(f)) = (s.as_ref(), file.as_deref()) {
            // keep the import once; an error (no user folder) does no harm
            let _ = save_to(f, st);
        }
    }
    let s = s.unwrap_or_default();
    store(s.clone(), true);
    s
}

/// Merge: objects are completed field by field, everything else is replaced.
fn merge(base: &mut Value, patch: &Value) {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            for (k, v) in p {
                merge(b.entry(k.clone()).or_insert(Value::Null), v);
            }
        }
        (b, p) => *b = p.clone(),
    }
}

/// Changes settings: `patch` is a (partial) object shaped like `Settings`. Checks, takes it over, writes the file.
/// If writing fails, the new state still applies for the session; the error is reported.
pub fn update(patch: &Value) -> Result<Settings, String> {
    update_with(patch, true)
}

/// [`update`] for what the program keeps by itself while working (counts of used symbols, the last ones used, the choice
/// of snapping): the folders of the settings are not applied again, so a thread's own company folder
/// (`CompanyDirHere`) stays.
pub fn record(patch: &Value) -> Result<Settings, String> {
    update_with(patch, false)
}

fn update_with(patch: &Value, folders: bool) -> Result<Settings, String> {
    let mut v = serde_json::to_value(current()).map_err(|e| e.to_string())?;
    merge(&mut v, patch);
    let s: Settings = serde_json::from_value(v).map_err(|e| format!("Einstellung nicht verständlich: {e}"))?;
    mutate(|now| *now = s, folders)
}

/// Changes the user's settings by `f`, checks them, takes them over and writes the file.
pub(super) fn mutate(f: impl FnOnce(&mut Settings), folders: bool) -> Result<Settings, String> {
    let mut s = current();
    f(&mut s);
    s.sanitize();
    store(s.clone(), folders);
    match settings_file() {
        Some(file) => save_to(&file, &s).map(|_| s.clone()).map_err(|e| format!("Einstellungen gelten bis zum Ende der Sitzung, gespeichert werden konnten sie nicht: {e}")),
        None => Ok(s),
    }
}

/// Changes several settings at once from a patch shaped like the settings file (`{"sheet": {"grid": 5}}`). Every value is
/// checked against its definition and nothing is saved when one is not allowed; an unknown key is an error.
pub fn apply_patch(patch: &Value) -> Result<Settings, String> {
    let mut changes: Vec<(&'static dyn Def, &Value)> = Vec::new();
    let Value::Object(groups) = patch else { return Err("Einstellungen: ein Objekt erwartet.".into()) };
    for (group, fields) in groups {
        let Value::Object(fields) = fields else { continue };
        for (field, value) in fields {
            let key = format!("{group}.{field}");
            match find(&key).filter(|d| d.has_scope(Scope::User)) {
                Some(d) => changes.push((d, value)),
                None => return Err(format!("Einstellung „{key}“ gibt es nicht.")),
            }
        }
    }
    let mut probe = current();
    for (d, v) in &changes {
        d.set_user_json(&mut probe, v)?;
    }
    mutate(
        |s| {
            for (d, v) in &changes {
                let _ = d.set_user_json(s, v);
            }
        },
        true,
    )
}

/// Tests only: back to the defaults, without a file.
pub fn reset_for_tests() {
    if in_scope(|sc| sc.settings = None).is_some() {
        crate::docs::projdata::replace_company_dir_here(in_scope(|sc| sc.company.clone()).flatten());
        return;
    }
    if let Ok(mut g) = CURRENT.write() {
        *g = None;
    }
    crate::docs::projdata::set_company_dir(None);
}
