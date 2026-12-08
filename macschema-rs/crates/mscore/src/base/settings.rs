//! Einstellungen des Programms (Paket E): eine UI-freie Struktur, eine Datei im Nutzerordner.
//!
//! Datei: `%APPDATA%\SchemaGPT\einstellungen.json` (Format 1). Nie ein API-Schlüssel: die liegen im Schlüsselbund
//! (`msai::secrets`). Die Datei wird über eine Zwischendatei geschrieben (`.json.tmp`, dann Umbenennen).
//! Fehlt die Datei, werden die Einstellungen des alten egui-Programms übernommen (`%APPDATA%\Schema-Editor\data\app.ron`,
//! nur gelesen, nie verändert) und sofort in die neue Datei geschrieben.
//!
//! Der Kern kennt eine Stelle für den aktuellen Stand (`current`, `update`). Was im Kern wirkt, liest sie über kleine
//! Zugriffe (`grid_override`, `pin_snap`, `auto_dots`, `company_dir`, `catalog_dir`, `media_dir`, `forms_dir` …); was die
//! Oberfläche zeichnet (Theme, Scrollen, Rasterform), holt sie als Ganzes (`settings_get`). Ohne `init()` gelten die
//! Vorgaben: so bleiben Tests unabhängig vom Rechner. Die Tests nehmen nur Temp-Ordner (`set_file`).
//!
//! Befehl `app.settings` (auch ohne offenes Schema): Argument `schlüssel=wert;…`, z. B. `raster=5;rasterform=kreuze`
//! (Schlüssel siehe `apply_args`); ohne Argument meldet er den Stand.

use crate::commands::CommandOut;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, RwLock};

pub const FORMAT: u32 = 1;

/// Darstellung der Oberfläche.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct UiSettings {
    /// 0 = wie das System, 1 = hell, 2 = dunkel
    pub theme_mode: u8,
    /// Blattfarbe am Bildschirm: 0 = hell (Papier), 1 = dunkel, 2 = wie die Oberfläche. Druck und Datei bleiben weiss.
    pub paper: u8,
    /// Mausrad: `fliessend` (Blätter untereinander) oder `seite` (je Rasten ein ganzes Blatt)
    pub scroll: String,
    /// Farbschema der Oberfläche: `standard`, `feldbus` oder `dracula` (Dracula ist immer dunkel)
    pub scheme: String,
}

impl Default for UiSettings {
    fn default() -> Self {
        UiSettings { theme_mode: 2, paper: 2, scroll: "fliessend".into(), scheme: "standard".into() }
    }
}

/// Zeichnen: Raster, Fang, Verbindungspunkte, Pfade.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct SheetSettings {
    /// Rasterweite in Punkten; 0 = die des Blatts (sonst 10)
    pub grid: f64,
    /// Darstellung des Rasters: `punkte`, `kreuze`, `linien`
    pub grid_style: String,
    /// Fadenkreuz in den Zeichenwerkzeugen: `klein` (24 px am Fangpunkt), `ganz` (über die ganze Ansicht) oder `aus` (Windows-Zeiger)
    pub crosshair: String,
    /// Fangradius in Bildschirmpixeln (4 bis 30, Vorgabe 10): so nah muss der Zeiger an einem Anschluss, Leitungsende oder einer Leitung sein
    pub snap_radius_px: f64,
    /// kleiner Fleck aus Rasterpunkten um das Fadenkreuz in den Zeichenwerkzeugen, solange das Raster (F7) aus ist
    pub local_grid: bool,
    /// an Anschlüssen von Geräten fangen (aus: nur Raster, Leitungsenden und Punkte)
    pub pin_snap: bool,
    /// Verbindungspunkte automatisch setzen, wenn eine neue Leitung auf einer anderen endet
    pub auto_dots: bool,
    /// Fang-Spur: der Zeiger folgt waagrechten und senkrechten Spuren von Anschlüssen und Leitungsenden
    pub track: bool,
    /// Spalten des Formulars (Pfadeinteilung) als Hilfslinien
    pub show_paths: bool,
    /// Anschlusspunkte immer anzeigen
    pub pins_always: bool,
    /// kopierte Geräte neben dem Original bekommen das nächste freie Kennzeichen
    pub retag: bool,
    /// Aufziehrahmen von rechts nach links wählt alles, was er berührt (wie AutoCAD); aus (Vorgabe): in beiden Richtungen
    /// nur ganz Umschlossenes, eine Leitung durch den Rahmen bleibt ungewählt
    pub crossing_select: bool,
    /// Hilfslinien beim Setzen und Verschieben von Geräten: gleiche Höhe oder Flucht wie Anschlüsse anderer Geräte, Mitte eines Pfads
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

/// Ordner und Rollen. Leer = Vorgabe.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct PathSettings {
    /// Symbolbibliotheken (Ordner `.ewl`); die erste ist die Standardbibliothek
    pub libraries: Vec<String>,
    pub forms_dir: String,
    pub template_project: String,
    pub articles_dir: String,
    /// Katalog (Aggregattypen, Produkte); leer = `<Firma>/Katalog`
    pub catalog_dir: String,
    /// Medientabelle (`Medien.json`); leer = der Firmenordner
    pub media_dir: String,
    /// Firmenordner (Profil, Makros, Netze, Standard); leer = `%APPDATA%\SchemaGPT\Firma`
    pub company_dir: String,
    /// pflegt den Firmenkatalog
    pub catalog_manager: bool,
    /// pflegt den Firmenstandard
    pub standard_manager: bool,
}

/// Symbolliste: Favoriten und zuletzt benutzte (Bibliotheks-Ids wie `ETM019`).
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
#[serde(default)]
pub struct SymbolSettings {
    pub favs: Vec<String>,
    pub recent: Vec<String>,
    /// wie oft ein Symbol gesetzt wurde (Kennung gross): die Suche zieht oft gesetzte bei gleich gutem Treffer vor
    pub uses: std::collections::BTreeMap<String, u32>,
    /// Bibliotheken in ihrer Reihenfolge, mit eigenem Namen und ein/aus (`msproject::symlibs`, Einstellungen › Bibliotheken)
    pub libraries: Vec<msproject::symlibs::LibPref>,
    /// fremde Symbole mit eigener Fassung trotzdem anbieten (sonst nur das eigene)
    pub show_duplicates: bool,
}

/// So viele Symbole zählt `SymbolSettings::uses` höchstens (die meistgesetzten bleiben).
pub const USES_MAX: usize = 400;

/// KI-Aufträge (K2, docs/ki-agenten-konzept.md 3.3): Vorgaben für neue Aufträge, im Auftrag änderbar.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TaskSettings {
    /// Modus neuer Aufträge: `fragen`, `planen`, `freigabe`, `automatisch`
    pub mode: String,
    /// Plan erst freigeben lassen, wenn er mehr als ein Blatt betrifft (auch in den Modi Mit Freigabe und Automatisch)
    pub plan_multi: bool,
    /// Modus „Automatisch“ (übernimmt bei bestandenem Prüf-Tor selbst) ist wählbar
    pub allow_auto: bool,
    /// Kostengrenze je Auftrag in Dollar; 0 = keine
    pub cost_limit: f64,
    /// Tagesgrenze über alle Aufträge in Dollar; 0 = keine
    pub day_limit: f64,
    /// Windows-Benachrichtigung, wenn ein Auftrag fertig ist oder etwas braucht und das Fenster nicht vorne ist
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

/// Vorgabe des Fangradius in Bildschirmpixeln.
pub const SNAP_RADIUS_PX: f64 = 10.0;
pub const GRID_STYLES: [&str; 3] = ["punkte", "kreuze", "linien"];
pub const CROSSHAIRS: [&str; 3] = ["klein", "ganz", "aus"];
pub const SCROLL_MODES: [&str; 2] = ["fliessend", "seite"];
pub const SCHEMES: [&str; 3] = ["standard", "feldbus", "dracula"];

impl Settings {
    /// Werte in den erlaubten Bereich bringen (die Oberfläche und die Datei dürfen nichts Unsinniges einschleusen).
    pub fn sanitize(&mut self) {
        self.format = FORMAT;
        self.ui.theme_mode = self.ui.theme_mode.min(2);
        self.ui.paper = self.ui.paper.min(2);
        if !SCROLL_MODES.contains(&self.ui.scroll.as_str()) {
            self.ui.scroll = "fliessend".into();
        }
        if !SCHEMES.contains(&self.ui.scheme.as_str()) {
            self.ui.scheme = "standard".into();
        }
        let g = self.sheet.grid;
        self.sheet.grid = if g.is_finite() && g >= 0.5 { g.min(500.0) } else { 0.0 };
        if !GRID_STYLES.contains(&self.sheet.grid_style.as_str()) {
            self.sheet.grid_style = "punkte".into();
        }
        if !CROSSHAIRS.contains(&self.sheet.crosshair.as_str()) {
            self.sheet.crosshair = "klein".into();
        }
        let r = self.sheet.snap_radius_px;
        self.sheet.snap_radius_px = if r.is_finite() { r.clamp(4.0, 30.0) } else { SNAP_RADIUS_PX };
        let clean = |s: &mut String| *s = s.trim().to_string();
        for s in [&mut self.paths.forms_dir, &mut self.paths.template_project, &mut self.paths.articles_dir, &mut self.paths.catalog_dir, &mut self.paths.media_dir, &mut self.paths.company_dir] {
            clean(s);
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

// ------------------------------------------------------------------ Datei

static FILE: Mutex<Option<PathBuf>> = Mutex::new(None);
static LEGACY: Mutex<Option<PathBuf>> = Mutex::new(None);
static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

/// Einstellungen eines Threads ([`SettingsHere`]): Stand und Ablageorte gelten nur dort.
struct Scope {
    settings: Option<Settings>,
    file: Option<PathBuf>,
    legacy: Option<PathBuf>,
}

thread_local! {
    static HERE: std::cell::RefCell<Option<Scope>> = const { std::cell::RefCell::new(None) };
}

/// Eigene Einstellungen für diesen Thread, solange die Marke lebt: beginnt mit den Vorgaben, ohne Datei und ohne alte
/// `app.ron` (bis `set_file`/`set_legacy_file` im selben Thread); auch der Firmenordner aus den Einstellungen gilt nur
/// hier. Danach gilt wieder der vorige Stand. Wie [`crate::projdata::CompanyDirHere`]: so ändern Tests Einstellungen,
/// während andere Tests im selben Prozess gleichzeitig laufen (Testplan T3, ein Testprogramm je Crate).
///
/// ```ignore
/// let _einst = mscore::settings::SettingsHere::enter();
/// mscore::settings::update(&json!({ "sheet": { "grid": 25.0 } })).unwrap(); // nur dieser Test sieht es
/// ```
pub struct SettingsHere {
    prev: Option<Scope>,
    prev_company: Option<PathBuf>,
}

impl SettingsHere {
    pub fn enter() -> SettingsHere {
        let prev = HERE.with(|h| h.replace(Some(Scope { settings: None, file: None, legacy: None })));
        let prev_company = crate::docs::projdata::replace_company_dir_here(None);
        crate::docs::projdata::replace_company_dir_here(prev_company.clone());
        SettingsHere { prev, prev_company }
    }
}

impl Drop for SettingsHere {
    fn drop(&mut self) {
        let prev = self.prev.take();
        HERE.with(|h| *h.borrow_mut() = prev);
        crate::docs::projdata::replace_company_dir_here(self.prev_company.take());
    }
}

/// `Some(f(scope))`, wenn dieser Thread eigene Einstellungen hat.
fn in_scope<R>(f: impl FnOnce(&mut Scope) -> R) -> Option<R> {
    HERE.with(|h| h.borrow_mut().as_mut().map(f))
}

/// Ablageort der Datei ändern (Tests, Sonderfälle). `None`: `%APPDATA%\SchemaGPT\einstellungen.json`, in einem Thread
/// mit [`SettingsHere`] keine Datei.
pub fn set_file(file: Option<PathBuf>) {
    let Some(file) = in_scope(|sc| sc.file = file.clone()).map_or(Some(file), |_| None) else { return };
    *FILE.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

/// Ablageort der alten `app.ron` ändern (Tests). `None`: `%APPDATA%\Schema-Editor\data\app.ron`, in einem Thread mit
/// [`SettingsHere`] keine.
pub fn set_legacy_file(file: Option<PathBuf>) {
    let Some(file) = in_scope(|sc| sc.legacy = file.clone()).map_or(Some(file), |_| None) else { return };
    *LEGACY.lock().unwrap_or_else(|e| e.into_inner()) = file;
}

/// Die Einstellungsdatei, wenn es einen Nutzerordner gibt.
pub fn settings_file() -> Option<PathBuf> {
    if let Some(f) = in_scope(|sc| sc.file.clone()) {
        return f;
    }
    if let Some(f) = FILE.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("SchemaGPT").join("einstellungen.json"))
}

fn legacy_file() -> Option<PathBuf> {
    if let Some(f) = in_scope(|sc| sc.legacy.clone()) {
        return f;
    }
    if let Some(f) = LEGACY.lock().unwrap_or_else(|e| e.into_inner()).clone() {
        return Some(f);
    }
    std::env::var_os("APPDATA").map(|a| PathBuf::from(a).join("Schema-Editor").join("data").join("app.ron"))
}

/// Datei lesen: `None`, wenn sie fehlt oder kaputt ist (dann gelten die Vorgaben oder die Übernahme).
pub fn load_from(file: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(file).ok()?;
    let mut s: Settings = serde_json::from_str(&text).ok()?;
    s.sanitize();
    Some(s)
}

/// Datei schreiben: Zwischendatei, dann Umbenennen. Der Ordner wird bei Bedarf angelegt.
pub fn save_to(file: &Path, s: &Settings) -> Result<(), String> {
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
    }
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.tmp");
    std::fs::write(&tmp, text).map_err(|e| format!("{} nicht beschreibbar: {e}", tmp.display()))?;
    std::fs::rename(&tmp, file).map_err(|e| format!("{} nicht ersetzbar: {e}", file.display()))
}

// ------------------------------------------------------------------ Übernahme der alten Einstellungen (app.ron)

#[derive(Deserialize, Default, Clone, Copy, PartialEq, Debug)]
enum OldScroll {
    #[default]
    Continuous,
    Page,
}

/// Die Teile des alten Abschnitts `settings_v2` oder des flachen Formats, die hierher gehören (Rest wird übergangen).
#[derive(Deserialize, Default)]
#[serde(default)]
struct OldUi {
    theme_mode: u8,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OldSheet {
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
struct OldPaths {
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
struct OldSymbols {
    favs: Vec<String>,
    recent: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct OldV2 {
    ui: OldUi,
    sheet: OldSheet,
    paths: OldPaths,
    symbols: OldSymbols,
}

/// Das flache Format bis Stufe 7 (Schlüssel `app`).
#[derive(Deserialize, Default)]
#[serde(default)]
struct OldFlat {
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

fn path_text(p: &Path) -> String {
    p.display().to_string()
}

impl From<OldV2> for Settings {
    fn from(o: OldV2) -> Self {
        let mut s = Settings::default();
        // neu ist ein dunkles Programm; wer im alten Programm ausdrücklich hell oder dunkel gewählt hat, behält das
        s.ui.theme_mode = o.ui.theme_mode.min(2);
        s.ui.paper = o.sheet.paper.min(2);
        s.ui.scroll = if o.sheet.scroll_mode == OldScroll::Page { "seite".into() } else { "fliessend".into() };
        s.sheet.grid = o.sheet.grid;
        s.sheet.grid_style = GRID_STYLES.get(o.sheet.grid_style as usize).copied().unwrap_or("punkte").to_string();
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

/// Die Einstellungen aus einer alten `app.ron` (nur lesen). `None`, wenn es sie nicht gibt oder nichts darin steht.
/// Von den alten Werten gelten: Ordner, Raster, Fang, Verbindungspunkte, Scrollen, Symbolfavoriten, Themamodus. Die Raster-
/// Sichtbarkeit (`grid_hidden`) gehört im Tauri-Programm zu F7 und wird nicht übernommen.
pub fn import_legacy(file: &Path) -> Option<Settings> {
    let text = std::fs::read_to_string(file).ok()?;
    let map = ron::from_str::<HashMap<String, String>>(&text).ok()?;
    let old: OldV2 = match map.get("settings_v2").and_then(|v| ron::from_str::<OldV2>(v).ok()) {
        Some(v) => v,
        None => ron::from_str::<OldFlat>(map.get("app")?).ok()?.into(),
    };
    Some(old.into())
}

// ------------------------------------------------------------------ Stand

fn default_settings() -> &'static Settings {
    static D: OnceLock<Settings> = OnceLock::new();
    D.get_or_init(Settings::default)
}

/// Der aktuelle Stand (ohne `init` die Vorgaben).
pub fn current() -> Settings {
    if let Some(s) = in_scope(|sc| sc.settings.clone().unwrap_or_else(|| default_settings().clone())) {
        return s;
    }
    CURRENT.read().ok().and_then(|g| g.clone()).unwrap_or_else(|| default_settings().clone())
}

/// Kleiner Lesezugriff ohne Kopie.
pub fn with<R>(f: impl FnOnce(&Settings) -> R) -> R {
    let mut f = Some(f);
    let here = HERE.with(|h| h.borrow().as_ref().map(|sc| (f.take().expect("einmal"))(sc.settings.as_ref().unwrap_or_else(|| default_settings()))));
    if let Some(r) = here {
        return r;
    }
    let f = f.expect("einmal");
    match CURRENT.read() {
        Ok(g) => match g.as_ref() {
            Some(s) => f(s),
            None => f(default_settings()),
        },
        Err(_) => f(default_settings()),
    }
}

/// Wirkungen, die nicht jeder Zugriff selbst nachschlägt: der Firmenordner des Kerns.
fn apply(s: &Settings) {
    let dir = s.paths.company_dir.trim();
    crate::docs::projdata::set_company_dir(if dir.is_empty() { None } else { Some(PathBuf::from(dir)) });
}

fn store(s: Settings) {
    let dir = s.paths.company_dir.trim().to_string();
    let here = in_scope(|sc| sc.settings = Some(s.clone()));
    if here.is_some() {
        crate::docs::projdata::replace_company_dir_here((!dir.is_empty()).then(|| PathBuf::from(dir)));
        return;
    }
    apply(&s);
    if let Ok(mut g) = CURRENT.write() {
        *g = Some(s);
    }
}

/// Programmstart: Datei lesen, sonst die alte `app.ron` übernehmen (und sofort schreiben), sonst die Vorgaben.
/// Der Stand gilt danach im ganzen Kern.
pub fn init() -> Settings {
    let file = settings_file();
    let mut s = file.as_deref().and_then(load_from);
    if s.is_none() {
        s = legacy_file().and_then(|f| import_legacy(&f));
        if let (Some(st), Some(f)) = (s.as_ref(), file.as_deref()) {
            // Übernahme einmal festhalten; ein Fehler (kein Nutzerordner) ist nicht schlimm
            let _ = save_to(f, st);
        }
    }
    let s = s.unwrap_or_default();
    store(s.clone());
    s
}

/// Zusammenführen: Objekte werden Feld für Feld ergänzt, alles andere ersetzt.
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

/// Einstellungen ändern: `patch` ist ein (Teil-)Objekt in der Form von `Settings`. Prüft, übernimmt, schreibt die Datei.
/// Schlägt das Schreiben fehl, gilt der neue Stand trotzdem für die Sitzung; der Fehler wird gemeldet.
pub fn update(patch: &Value) -> Result<Settings, String> {
    let mut v = serde_json::to_value(current()).map_err(|e| e.to_string())?;
    merge(&mut v, patch);
    let mut s: Settings = serde_json::from_value(v).map_err(|e| format!("Einstellung nicht verständlich: {e}"))?;
    s.sanitize();
    store(s.clone());
    match settings_file() {
        Some(f) => save_to(&f, &s).map(|_| s.clone()).map_err(|e| format!("Einstellungen gelten bis zum Ende der Sitzung, gespeichert werden konnten sie nicht: {e}")),
        None => Ok(s),
    }
}

/// Nur für Tests: wieder die Vorgaben, ohne Datei.
pub fn reset_for_tests() {
    if in_scope(|sc| sc.settings = None).is_some() {
        crate::docs::projdata::replace_company_dir_here(None);
        return;
    }
    if let Ok(mut g) = CURRENT.write() {
        *g = None;
    }
    crate::docs::projdata::set_company_dir(None);
}

// ------------------------------------------------------------------ Zugriffe des Kerns

/// Rasterweite, die der Nutzer gewählt hat (`None`: die des Blatts).
pub fn grid_override() -> Option<f64> {
    with(|s| (s.sheet.grid > 0.0).then_some(s.sheet.grid))
}

/// Fangradius in Bildschirmpixeln (4 bis 30).
pub fn snap_radius_px() -> f64 {
    with(|s| s.sheet.snap_radius_px)
}

/// Fangen an Geräteanschlüssen.
pub fn pin_snap() -> bool {
    with(|s| s.sheet.pin_snap)
}

/// Verbindungspunkte beim Zeichnen von Leitungen automatisch setzen.
pub fn auto_dots() -> bool {
    with(|s| s.sheet.auto_dots)
}

/// Kopierte Geräte bekommen beim Einfügen neue Kennzeichen.
pub fn retag() -> bool {
    with(|s| s.sheet.retag)
}

/// Aufziehrahmen von rechts nach links wählt alles Berührte (`sheet.crossing_select`).
pub fn crossing_select() -> bool {
    with(|s| s.sheet.crossing_select)
}

/// Hilfslinien beim Setzen und Verschieben von Geräten (`sheet.align_guides`).
pub fn align_guides() -> bool {
    with(|s| s.sheet.align_guides)
}

/// Anschlusspunkte immer anzeigen (`sheet.pins_always`; Schalter A im alten Programm).
pub fn pins_always() -> bool {
    with(|s| s.sheet.pins_always)
}

/// Ein Anschlusspunkt für die Anzeige: frei = orange, belegt (Leitung oder Verbindung dran) = grün.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PinDot {
    pub pt: [f64; 2],
    pub connected: bool,
}

impl crate::workspace::Workspace {
    /// Alle Anschlusspunkte des Blatts, wenn „Anschlusspunkte immer anzeigen“ an ist (sonst leer). Punkte an derselben
    /// Stelle fallen zusammen (belegt, wenn einer belegt ist). Die Oberfläche zeichnet sie im Overlay.
    pub fn pin_overlay(&self, page: i64) -> Vec<PinDot> {
        if !pins_always() {
            return vec![];
        }
        self.pin_dots(page)
    }

    /// Wie `pin_overlay`, ohne auf die Einstellung zu achten (Tests, Oberflächen mit eigenem Schalter).
    pub fn pin_dots(&self, page: i64) -> Vec<PinDot> {
        let mut v: Vec<PinDot> = Vec::new();
        let mut at: HashMap<(i64, i64), usize> = HashMap::new();
        for (pt, connected) in self.pin_marks(page) {
            let key = ((pt[0] * 10.0).round() as i64, (pt[1] * 10.0).round() as i64);
            match at.get(&key) {
                Some(i) => v[*i].connected |= connected,
                None => {
                    at.insert(key, v.len());
                    v.push(PinDot { pt, connected });
                }
            }
        }
        v
    }
}

/// Die Einstellungen sind geladen (`init`) oder wurden geändert: erst dann merkt sich der Kern Wahlen wie F11 in der Datei.
/// Die Einstellungen sind in Gebrauch (Programm gestartet oder geändert); sonst schreiben Merk-Funktionen nichts.
pub(crate) fn started() -> bool {
    if let Some(here) = in_scope(|sc| sc.settings.is_some()) {
        return here;
    }
    CURRENT.read().map(|g| g.is_some()).unwrap_or(false)
}

/// F11: die Wahl der Fang-Spur in die Einstellungen schreiben (nur wenn die Einstellungen in Gebrauch sind).
pub fn remember_track(on: bool) {
    if started() && track() != on {
        let _ = update(&serde_json::json!({ "sheet": { "track": on } }));
    }
}

/// Fang-Spur beim Start (F11 schaltet sie um und merkt sich die Wahl).
pub fn track() -> bool {
    with(|s| s.sheet.track)
}

fn dir_of(v: &str) -> Option<PathBuf> {
    let v = v.trim();
    (!v.is_empty()).then(|| PathBuf::from(v))
}

/// Der Firmenordner: gewählt, sonst `%APPDATA%\SchemaGPT\Firma`.
pub fn company_dir() -> PathBuf {
    crate::docs::projdata::company_dir()
}

/// Katalog: gewählt, sonst `<Firma>/Katalog`.
pub fn catalog_dir() -> PathBuf {
    with(|s| dir_of(&s.paths.catalog_dir)).unwrap_or_else(|| company_dir().join("Katalog"))
}

/// Ordner der Medientabelle: gewählt, sonst der Firmenordner.
pub fn media_dir() -> PathBuf {
    with(|s| dir_of(&s.paths.media_dir)).unwrap_or_else(company_dir)
}

/// Gewählter Ordner, nur wenn es ihn gibt: ein umbenannter oder nicht verbundener Ordner gilt wie leer (dann die
/// Vorgabe), statt dass Formulare oder Artikeldaten ohne Meldung fehlen.
fn existing_dir_of(v: &str) -> Option<PathBuf> {
    dir_of(v).filter(|p| p.is_dir())
}

/// Gewählter Formularordner, wenn es ihn gibt (sonst: `Formulare` neben der Symbolbibliothek).
pub fn forms_dir() -> Option<PathBuf> {
    with(|s| existing_dir_of(&s.paths.forms_dir))
}

/// Gewählter Ordner der Artikeldaten, wenn es ihn gibt.
pub fn articles_dir() -> Option<PathBuf> {
    with(|s| existing_dir_of(&s.paths.articles_dir))
}

/// Gewählte Ordner, die es nicht gibt (so, wie sie in den Einstellungen stehen): das Einstellungsfenster zeigt sie rot.
pub fn missing_dirs(p: &PathSettings) -> Vec<String> {
    let mut v: Vec<&String> = p.libraries.iter().collect();
    v.extend([&p.forms_dir, &p.articles_dir, &p.template_project, &p.catalog_dir, &p.media_dir, &p.company_dir]);
    v.into_iter().filter(|d| dir_of(d).map(|p| !p.is_dir()).unwrap_or(false)).cloned().collect()
}

/// Gewählte Symbolbibliotheken (nur Ordner, die es gibt).
pub fn libraries() -> Vec<PathBuf> {
    with(|s| s.paths.libraries.iter().map(PathBuf::from).filter(|p| p.is_dir()).collect())
}

/// Was wirklich gilt, wenn ein Ordner leer (= Vorgabe) ist: für die Anzeige im Einstellungsfenster.
#[derive(Serialize, Clone, Debug)]
pub struct Resolved {
    /// die Einstellungsdatei
    pub file: String,
    pub company: String,
    pub catalog: String,
    pub media: String,
    pub forms: String,
    pub articles: String,
    /// Symbolbibliotheken, die der Kern wirklich benutzt (Einstellungen, dann Fund)
    pub libraries: Vec<String>,
    /// gewählte Ordner, die es nicht gibt (`missing_dirs`)
    pub missing: Vec<String>,
}

pub fn resolved() -> Resolved {
    let libs = crate::base::symbols::library_paths();
    let forms = forms_dir().or_else(|| libs.first().and_then(|l| l.parent()).map(|p| p.join("Formulare"))).map(|p| p.display().to_string()).unwrap_or_default();
    let articles = articles_dir().or_else(|| libs.first().and_then(|l| l.parent()).map(|p| p.join("Artikeldaten"))).map(|p| p.display().to_string()).unwrap_or_default();
    Resolved {
        file: settings_file().map(|f| f.display().to_string()).unwrap_or_default(),
        company: company_dir().display().to_string(),
        catalog: catalog_dir().display().to_string(),
        media: media_dir().display().to_string(),
        forms,
        articles,
        libraries: libs.iter().map(|l| l.display().to_string()).collect(),
        missing: with(|s| missing_dirs(&s.paths)),
    }
}

// ------------------------------------------------------------------ Befehl `app.settings`

fn truth(v: &str) -> Result<bool, String> {
    match v.trim().to_lowercase().as_str() {
        "1" | "ja" | "j" | "true" | "an" | "ein" | "yes" => Ok(true),
        "0" | "nein" | "n" | "false" | "aus" | "no" => Ok(false),
        other => Err(format!("„{other}“ ist weder ja noch nein.")),
    }
}

/// Schlüssel von `app.settings` auf einen Patch abbilden. Schlüssel: `theme` (system|hell|dunkel), `farbschema` (standard|feldbus|dracula), `blatt` (hell|dunkel|wie),
/// `scrollen` (fliessend|seite), `raster` (Punkte, 0 = Blatt), `rasterform` (punkte|kreuze|linien), `fadenkreuz` (klein|ganz|aus), `fangradius` (4 bis 30 Pixel), `rasterfleck` (ja/nein), `anschluesse`, `punkte`,
/// `spur`, `pfade`, `anschlusspunkte`, `kennzeichen`, `kreuzend`, `hilfslinien` (je ja/nein), `bibliothek` (Ordner anfügen), `formulare`, `katalog`, `medien`,
/// `firma`, `artikeldaten`, `vorlage` (Ordner, leer = Vorgabe).
pub fn args_to_patch(args: &[(String, String)]) -> Result<Value, String> {
    let mut ui = serde_json::Map::new();
    let mut sheet = serde_json::Map::new();
    let mut paths = serde_json::Map::new();
    for (k, v) in args {
        let v = v.trim();
        match k.as_str() {
            "theme" => {
                let n = match v.to_lowercase().as_str() {
                    "system" | "0" => 0,
                    "hell" | "light" | "1" => 1,
                    "dunkel" | "dark" | "2" => 2,
                    _ => return Err(format!("Theme „{v}“: system, hell oder dunkel.")),
                };
                ui.insert("theme_mode".into(), n.into());
            }
            "blatt" | "papier" => {
                let n = match v.to_lowercase().as_str() {
                    "hell" | "weiss" | "0" => 0,
                    "dunkel" | "1" => 1,
                    "wie" | "oberflaeche" | "oberfläche" | "2" => 2,
                    _ => return Err(format!("Blattfarbe „{v}“: hell, dunkel oder wie (Oberfläche).")),
                };
                ui.insert("paper".into(), n.into());
            }
            "farbschema" | "schema" => {
                let m = v.to_lowercase();
                if !SCHEMES.contains(&m.as_str()) {
                    return Err(format!("Farbschema „{v}“: standard, feldbus oder dracula."));
                }
                ui.insert("scheme".into(), m.into());
            }
            "scrollen" | "scroll" => {
                let m = v.to_lowercase();
                if !SCROLL_MODES.contains(&m.as_str()) {
                    return Err(format!("Scrollen „{v}“: fliessend oder seite."));
                }
                ui.insert("scroll".into(), m.into());
            }
            "raster" | "rasterweite" => {
                let g: f64 = v.replace(',', ".").parse().map_err(|_| format!("Rasterweite „{v}“ ist keine Zahl."))?;
                if !g.is_finite() || g < 0.0 || (g > 0.0 && g < 0.5) || g > 500.0 {
                    return Err("Rasterweite: 0 (wie das Blatt) oder 0,5 bis 500 Punkte.".into());
                }
                sheet.insert("grid".into(), g.into());
            }
            "rasterform" | "rasterstil" => {
                let m = v.to_lowercase();
                if !GRID_STYLES.contains(&m.as_str()) {
                    return Err(format!("Rasterform „{v}“: punkte, kreuze oder linien."));
                }
                sheet.insert("grid_style".into(), m.into());
            }
            "fadenkreuz" => {
                let m = v.to_lowercase();
                if !CROSSHAIRS.contains(&m.as_str()) {
                    return Err(format!("Fadenkreuz „{v}“: klein, ganz oder aus."));
                }
                sheet.insert("crosshair".into(), m.into());
            }
            "fangradius" => {
                let r: f64 = v.replace(',', ".").parse().map_err(|_| format!("Fangradius „{v}“ ist keine Zahl."))?;
                if !r.is_finite() || !(4.0..=30.0).contains(&r) {
                    return Err("Fangradius: 4 bis 30 Bildschirmpixel.".into());
                }
                sheet.insert("snap_radius_px".into(), r.into());
            }
            "rasterfleck" => {
                sheet.insert("local_grid".into(), truth(v)?.into());
            }
            "anschluesse" | "anschlüsse" | "fangen" => {
                sheet.insert("pin_snap".into(), truth(v)?.into());
            }
            "punkte" | "verbindungspunkte" => {
                sheet.insert("auto_dots".into(), truth(v)?.into());
            }
            "spur" => {
                sheet.insert("track".into(), truth(v)?.into());
            }
            "pfade" => {
                sheet.insert("show_paths".into(), truth(v)?.into());
            }
            "anschlusspunkte" => {
                sheet.insert("pins_always".into(), truth(v)?.into());
            }
            "kennzeichen" => {
                sheet.insert("retag".into(), truth(v)?.into());
            }
            "kreuzend" | "rahmen" => {
                sheet.insert("crossing_select".into(), truth(v)?.into());
            }
            "hilfslinien" | "ausrichten" => {
                sheet.insert("align_guides".into(), truth(v)?.into());
            }
            "formulare" => {
                paths.insert("forms_dir".into(), v.into());
            }
            "katalog" => {
                paths.insert("catalog_dir".into(), v.into());
            }
            "medien" => {
                paths.insert("media_dir".into(), v.into());
            }
            "firma" => {
                paths.insert("company_dir".into(), v.into());
            }
            "artikeldaten" => {
                paths.insert("articles_dir".into(), v.into());
            }
            "vorlage" => {
                paths.insert("template_project".into(), v.into());
            }
            "bibliothek" => {
                let mut libs = current().paths.libraries;
                if !v.is_empty() && !libs.iter().any(|l| l == v) {
                    libs.push(v.to_string());
                }
                paths.insert("libraries".into(), libs.into());
            }
            "" => {}
            other => return Err(format!("Einstellung „{other}“ gibt es nicht.")),
        }
    }
    let mut p = serde_json::Map::new();
    for (name, m) in [("ui", ui), ("sheet", sheet), ("paths", paths)] {
        if !m.is_empty() {
            p.insert(name.into(), Value::Object(m));
        }
    }
    Ok(Value::Object(p))
}

/// Ein Satz für die Meldung: der Stand in Kürze.
pub fn summary(s: &Settings) -> String {
    let theme = ["System", "hell", "dunkel"][s.ui.theme_mode.min(2) as usize];
    let grid = if s.sheet.grid > 0.0 { format!("{} pt", msformat::num::fmt_num(s.sheet.grid)) } else { "wie das Blatt".into() };
    format!(
        "Einstellungen: Theme {theme}, Scrollen {}, Raster {grid} ({}), Anschlüsse fangen {}, Verbindungspunkte automatisch {}.",
        s.ui.scroll,
        s.sheet.grid_style,
        if s.sheet.pin_snap { "ja" } else { "nein" },
        if s.sheet.auto_dots { "ja" } else { "nein" }
    )
}

/// Schlüssel von `app.settings`, deren Wert ein Pfad ist.
const PATH_KEYS: [&str; 7] = ["bibliothek", "formulare", "katalog", "medien", "firma", "artikeldaten", "vorlage"];

/// `app.settings`: ohne Argument den Stand melden, mit `schlüssel=wert;…` ändern (und speichern).
pub fn command(w: &crate::workspace::Workspace, arg: Option<&str>) -> CommandOut {
    let mk = |ok: bool, m: String| crate::out::out_plain(w, ok, m);
    let args = crate::base::args::parse_args(arg);
    if args.is_empty() {
        return mk(true, summary(&current()));
    }
    // Aufrufe der KI dürfen Ordner nur auf erlaubte Orte legen (Projektordner, %APPDATA%\SchemaGPT, Firma, Katalog)
    if crate::docs::projdata::ai_origin() {
        for (k, v) in &args {
            if PATH_KEYS.contains(&k.as_str()) && !v.trim().is_empty() {
                if let Err(e) = crate::docs::projdata::path_allowed(w, Path::new(v.trim())) {
                    return mk(false, e);
                }
            }
        }
    }
    match args_to_patch(&args).and_then(|p| update(&p)) {
        Ok(s) => mk(true, summary(&s)),
        Err(e) => mk(false, e),
    }
}

#[cfg(test)]
mod dir_tests {
    use super::*;

    #[test]
    fn missing_folders_are_reported_and_ignored() {
        let here = std::env::temp_dir().display().to_string();
        let gone = std::env::temp_dir().join("kloxy-gibt-es-nicht-4711").display().to_string();
        assert_eq!(existing_dir_of(&here), Some(PathBuf::from(&here)));
        assert_eq!(existing_dir_of(&gone), None);
        assert_eq!(existing_dir_of("  "), None);
        let p = PathSettings { libraries: vec![here.clone(), gone.clone()], forms_dir: gone.clone(), articles_dir: here.clone(), ..Default::default() };
        assert_eq!(missing_dirs(&p), vec![gone.clone(), gone]);
    }
}
