//! Project commands in the workspace; the dialogs read and plan through `kxdocs::project`, the domain logic is in
//! `kxsdk::project::sidecar`, `kxsdk::standard::company` and `kxewf::session`:
//!
//! * `proj.data` (project data): read and set the attributes of the project (number, customer, author …) and write
//!   them into the title block of the schema.
//! * `proj.company` (company profile): company texts, logo, default form in the company folder; apply to the schema.
//! * `proj.translate` (translate): replace fixed texts with a table `Texte_xx.txt` (in `projtrans.rs`).
//! * `view.grid` (grid): only the switch (`grid_toggle`); the caller holds the state.
//! * settings of the project in `main.ewm` (header: standard, tag format, sheet count, options).
//!
//! The path check for AI calls (`path_allowed`, `AiOrigin`) is in `pathguard.rs`; this module passes it and
//! `projtrans.rs` on as `kxcore::projdata::…`.
//!
//! Changes to the schema are one undo step; when a command changes nothing, the step is taken away again.
//! Sidecar (`<name>.schemagpt.json`) and company folder are saved at once, without a snapshot. Parameters come as
//! text in `arg`: `key=value` separated by `;`.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::workspace::{Document, Workspace};
use kxdocs::project::{self as pd, ProjectData, ProjectSettings};
use kxplant::structure::FormInfo;
use kxsdk::project::sidecar::{sidecar_path, Attribute, KProject, Target, HEADER_NAMES};
use kxsdk::standard::company::{self, CompanyProfile};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn has_flag(args: &[(String, String)], keys: &[&str]) -> bool {
    args.iter().any(|(k, v)| (k.is_empty() && keys.contains(&v.to_lowercase().as_str())) || (keys.contains(&k.as_str()) && !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "false" | "aus")))
}

pub(crate) fn sidecar_save(w: &mut Workspace) -> Result<(), String> {
    let (Some(kp), Some(path)) = (w.doc.kp.as_ref(), w.doc.path.as_ref()) else { return Ok(()) };
    kp.save(&sidecar_path(path)).map_err(|e| format!("Projektdatei konnte nicht gespeichert werden: {e}"))
}

/// The plant model of the sidecar; when it is missing, it is made from the defaults.
pub(crate) fn ensure_kp(w: &mut Workspace) -> Option<&mut KProject> {
    if w.doc.kp.is_none() {
        let s = w.doc.session.as_ref()?;
        let first = s.page_list().first().map(|p| p.0).unwrap_or(0);
        w.doc.kp = Some(KProject::defaults(s, first));
    }
    w.doc.kp.as_mut()
}

// ------------------------------------------------------------------ project data (proj.data)

impl Workspace {
    /// Project data for the dialog: attributes of the sidecar (or the defaults, filled from the schema).
    pub fn project_data(&self) -> ProjectData {
        pd::project_data(self.doc.session.as_ref(), self.doc.kp.as_ref(), self.doc.path.as_deref(), self.view.sel_page())
    }

    /// Replaces the attributes (the dialog „Projektdaten“ sends the whole table), saves them in the sidecar and, with
    /// `apply`, writes them into the schema (one undo step; „nothing changed“ makes no step).
    pub fn project_data_set(&mut self, attributes: Vec<Attribute>, apply: bool) -> CommandOut {
        if self.doc.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        let is_project = self.doc.session.as_ref().is_some_and(|s| s.project().is_some());
        if let Err(e) = pd::check_targets(is_project, &attributes) {
            return out(self, false, e, vec![]);
        }
        let Some(kp) = ensure_kp(self) else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        let changed_kp = kp.attributes != attributes;
        kp.attributes = attributes;
        if let Err(e) = sidecar_save(self) {
            return out(self, false, e, vec![]);
        }
        if !apply {
            return out(self, true, if changed_kp { "Projektdaten gespeichert (noch nicht ins Schema geschrieben)." } else { "Projektdaten unverändert." }, vec![]);
        }
        self.doc.checkpoint();
        let r = {
            let kp = self.doc.kp.clone().unwrap_or_default();
            kp.apply(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"))
        };
        match r {
            Ok(0) => {
                self.doc.drop_checkpoint();
                out(self, true, "Projektdaten gespeichert; im Schema stand schon alles so.", vec![])
            }
            Ok(n) => {
                self.doc.touch_all();
                let ch = all_pages(self);
                out(self, true, format!("Projektdaten übernommen ({n} Texte geändert). Mit Speichern ins Schema schreiben."), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Projektdaten konnten nicht übernommen werden: {e}"), vec![])
            }
        }
    }
}

/// `proj.data` (project data). Without an argument (or `lesen`): the attributes as a message. Otherwise
/// `attribute=value;…` (label as in the dialog, case ignored, a beginning is enough; short names `nummer`, `name`,
/// `web`; `+New attribute=value` adds an attribute without a target), then written into the schema (`anwenden=nein`
/// saves only in the sidecar). The targets (project header, form field) stay as they are; changing them goes through
/// `Workspace::project_data_set`.
pub fn proj_data(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let apply = get(&args, &["anwenden", "übernehmen", "uebernehmen"]).map(|v| !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "aus" | "false")).unwrap_or(true);
    let sets: Vec<&(String, String)> = args.iter().filter(|(k, _)| !k.is_empty() && !["anwenden", "übernehmen", "uebernehmen"].contains(&k.as_str())).collect();
    let d = w.project_data();
    if sets.is_empty() {
        return out(w, true, format!("Projektdaten: {}", pd::attribute_list(&d.attributes)), vec![]);
    }
    let mut attrs = d.attributes;
    let mut added: Vec<String> = Vec::new();
    for (k, v) in sets {
        if let Some(name) = k.strip_prefix('+') {
            let label = name.trim();
            if label.is_empty() || attrs.iter().any(|a| a.label.trim().eq_ignore_ascii_case(label)) {
                return out(w, false, format!("„{label}“ gibt es schon oder hat keinen Namen."), vec![]);
            }
            // the case of the input stays: the key is lower case, the original is in `arg`
            let orig = arg
                .unwrap_or("")
                .split(';')
                .map(str::trim)
                .find_map(|t| t.split_once('=').filter(|(kk, _)| kk.trim().to_lowercase() == *k).map(|(kk, _)| kk.trim().trim_start_matches('+').to_string()))
                .unwrap_or_else(|| label.to_string());
            attrs.push(Attribute { label: orig.clone(), value: v.clone(), target: Target::None });
            added.push(orig);
            continue;
        }
        match pd::find_attr(&attrs, k) {
            Some(i) => attrs[i].value = v.clone(),
            None => {
                let names: Vec<&str> = attrs.iter().map(|a| a.label.trim()).collect();
                return out(w, false, format!("Attribut „{k}“ gibt es nicht. Vorhanden: {}. Neues mit „+{k}=Wert“.", names.join(", ")), vec![]);
            }
        }
    }
    let mut r = w.project_data_set(attrs, apply);
    if r.ok && !added.is_empty() {
        r.message = format!("{} Neu: {}.", r.message, added.join(", "));
    }
    r
}

// ------------------------------------------------------------------ company profile (proj.company)

static COMPANY_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

thread_local! {
    static COMPANY_DIR_HERE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Changes the company folder for the whole program (the UI remembers it in its settings and calls this on
/// start). `None`: the default folder again.
pub fn set_company_dir(dir: Option<PathBuf>) {
    if let Ok(mut g) = COMPANY_DIR.lock() {
        *g = dir;
    }
}

/// The company folder: the thread's ([`CompanyDirHere`]), otherwise the one set, otherwise `%APPDATA%\SchemaGPT\Firma`
/// (`kxsdk::standard::company::default_dir`).
pub fn company_dir() -> PathBuf {
    COMPANY_DIR_HERE.with(|c| c.borrow().clone()).or_else(|| COMPANY_DIR.lock().ok().and_then(|g| g.clone())).unwrap_or_else(company::default_dir)
}

/// Own company folder for this thread while the marker lives; afterwards the previous one applies again. The core runs
/// on one thread, so every command on it sees the folder (like [`AiOrigin`]). Tests with their own company folders
/// run at the same time instead of one after the other through the program-wide folder.
/// ```ignore
/// let _firma = kxcore::projdata::CompanyDirHere::enter(temp.join("Firma"));
/// kxcore::plc::ensure_symbols_now(&mut w); // writes to temp/Firma
/// ```
pub struct CompanyDirHere(Option<PathBuf>);

impl CompanyDirHere {
    pub fn enter(dir: impl Into<PathBuf>) -> CompanyDirHere {
        CompanyDirHere(COMPANY_DIR_HERE.with(|c| c.replace(Some(dir.into()))))
    }
}

/// Sets the thread's company folder and returns the previous one (for [`crate::settings::SettingsHere`]).
pub(crate) fn replace_company_dir_here(dir: Option<PathBuf>) -> Option<PathBuf> {
    COMPANY_DIR_HERE.with(|c| c.replace(dir))
}

impl Drop for CompanyDirHere {
    fn drop(&mut self) {
        let prev = self.0.take();
        COMPANY_DIR_HERE.with(|c| *c.borrow_mut() = prev);
    }
}

pub use crate::docs::pathguard::*;

/// What the dialog „Firmenprofil“ needs.
#[derive(Serialize, Clone, Debug)]
pub struct CompanyInfo {
    pub dir: String,
    /// the folder has a profile already (otherwise these are the defaults)
    pub exists: bool,
    pub profile: CompanyProfile,
    /// full path of the logo picture, when one is chosen
    pub logo_path: Option<String>,
    /// forms to choose (folder „Formulare“ of the library)
    pub forms: Vec<FormInfo>,
    /// company macros (`<company>/Makros/*.ewd`), names without extension
    pub macros: Vec<String>,
    /// targets for the company texts: project header 1–3
    pub header_names: Vec<String>,
}

impl Workspace {
    /// Company profile of the company folder (`dir`, otherwise the one set) for the dialog.
    pub fn company_info(&self, dir: Option<&Path>) -> CompanyInfo {
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (profile, exists) = pd::load_company(&dir);
        let macros = crate::draw::insert::ewd_files(&dir.join("Makros")).iter().filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).collect();
        CompanyInfo {
            logo_path: profile.logo_image.as_ref().map(|f| dir.join(f).display().to_string()),
            forms: self.forms(),
            macros,
            header_names: HEADER_NAMES.iter().map(|s| s.to_string()).collect(),
            dir: dir.display().to_string(),
            exists,
            profile,
        }
    }

    /// Saves the profile in the company folder (at once, no undo step).
    pub fn company_save(&mut self, profile: &CompanyProfile, dir: Option<&Path>) -> Result<(), String> {
        pd::save_company(profile, &dir.map(Path::to_path_buf).unwrap_or_else(company_dir))
    }

    /// Copies a PNG as the company logo into the company folder (`Logo.png`) and enters it in the profile. Returns the file name.
    pub fn company_set_logo(&mut self, png: &Path, dir: Option<&Path>) -> Result<String, String> {
        pd::set_logo(png, &dir.map(Path::to_path_buf).unwrap_or_else(company_dir))
    }

    /// Applies the company profile to the schema: logo and company texts (one undo step).
    pub fn company_apply(&mut self, dir: Option<&Path>) -> CommandOut {
        if self.doc.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (cp, _) = pd::load_company(&dir);
        self.doc.checkpoint();
        match cp.apply(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"), &dir) {
            Ok(0) => {
                self.doc.drop_checkpoint();
                out(self, true, "Firmenprofil: im Schema stand schon alles so.", vec![])
            }
            Ok(n) => {
                self.doc.touch_all();
                let ch = all_pages(self);
                out(self, true, format!("Firmenprofil angewendet ({n} Änderungen). Mit Speichern ins Schema schreiben."), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Firmenprofil konnte nicht angewendet werden: {e}"), vec![])
            }
        }
    }
}

/// `proj.company` (company profile). `arg` (all optional, without an argument the message shows the profile):
/// `ordner=<path>` (only for this call), `firmenordner=<path>` (changes the company folder for good, empty = default),
/// `<text label>=<value>` for the company texts (`firma`, `adresse`, `telefon`, `web` or own ones; `+New=value` adds
/// one), `logo=line1|line2` (text logo, empty = keep the logo of the schema), `logogroesse=24`, `logofett=ja`,
/// `logobild=<PNG path>` (copied to `Logo.png` in the company folder; `logobild=kein` removes it),
/// `formular=<path>` (empty = from the forms folder), `auto=ja` (apply on saving), `anwenden` (then apply to the open
/// schema, one undo step). The profile is saved in the company folder at once.
pub fn proj_company(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // AI calls: every path (folder, logo, form) must be in an allowed folder
    if ai_origin() {
        for (k, v) in &args {
            let is_path = match k.as_str() {
                "firmenordner" | "ordner" | "dir" | "formular" | "form" => !v.trim().is_empty(),
                "logobild" => !(v.is_empty() || matches!(v.to_lowercase().as_str(), "kein" | "keins" | "keines" | "entfernen")),
                _ => false,
            };
            if is_path {
                if let Err(e) = path_allowed(w, Path::new(v.trim())) {
                    return out(w, false, e, vec![]);
                }
            }
        }
    }
    if let Some(d) = get(&args, &["firmenordner"]) {
        set_company_dir(if d.trim().is_empty() { None } else { Some(PathBuf::from(d.trim())) });
    }
    let dir = get(&args, &["ordner", "dir"]).filter(|d| !d.trim().is_empty()).map(PathBuf::from).unwrap_or_else(company_dir);
    let (mut cp, _) = pd::load_company(&dir);
    let before = cp.clone();
    let mut notes: Vec<String> = Vec::new();
    for (k, v) in &args {
        match k.as_str() {
            "" | "ordner" | "dir" | "firmenordner" | "anwenden" => {}
            "logo" => cp.logo_lines = v.split('|').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect(),
            "logogroesse" | "logogrösse" | "logosize" => match v.replace(',', ".").parse::<f64>() {
                Ok(x) if (6.0..=72.0).contains(&x) => cp.logo_size = x,
                _ => return out(w, false, format!("Logo-Grösse „{v}“: eine Zahl von 6 bis 72 Punkt."), vec![]),
            },
            "logofett" | "logobold" => cp.logo_bold = yes(v),
            "logobild" => {
                if v.is_empty() || matches!(v.to_lowercase().as_str(), "kein" | "keins" | "keines" | "entfernen") {
                    cp.logo_image = None;
                } else {
                    // copy the picture into the company folder; the profile is saved below with everything else
                    match pd::copy_logo(Path::new(v), &dir) {
                        Ok(name) => cp.logo_image = Some(name),
                        Err(e) => return out(w, false, e, vec![]),
                    }
                }
            }
            "formular" | "form" => cp.form = if v.is_empty() { None } else { Some(PathBuf::from(v)) },
            "auto" | "automatisch" => cp.auto_apply = yes(v),
            other => {
                if let Some(name) = other.strip_prefix('+') {
                    let orig = arg
                        .unwrap_or("")
                        .split(';')
                        .map(str::trim)
                        .find_map(|t| t.split_once('=').filter(|(kk, _)| kk.trim().to_lowercase() == other).map(|(kk, _)| kk.trim().trim_start_matches('+').to_string()))
                        .unwrap_or_else(|| name.to_string());
                    if orig.is_empty() || cp.attributes.iter().any(|a| a.label.trim().eq_ignore_ascii_case(&orig)) {
                        return out(w, false, format!("„{orig}“ gibt es schon oder hat keinen Namen."), vec![]);
                    }
                    cp.attributes.push(Attribute { label: orig.clone(), value: v.clone(), target: Target::None });
                    notes.push(format!("neu {orig}"));
                } else {
                    match pd::find_attr(&cp.attributes, other) {
                        Some(i) => cp.attributes[i].value = v.clone(),
                        None => {
                            let names: Vec<&str> = cp.attributes.iter().map(|a| a.label.trim()).collect();
                            return out(
                                w,
                                false,
                                format!(
                                    "„{other}“ ist kein Firmentext. Vorhanden: {}; dazu logo, logogroesse, logofett, logobild, formular, auto, anwenden. Neuer Text: „+{other}=Wert“.",
                                    names.join(", ")
                                ),
                                vec![],
                            );
                        }
                    }
                }
            }
        }
    }
    let msg: String;
    if cp != before {
        if let Err(e) = cp.save(&dir) {
            return out(w, false, format!("Firmenprofil konnte nicht gespeichert werden: {e}"), vec![]);
        }
        msg = format!("Firmenprofil gespeichert in {}.", dir.display());
    } else if args.iter().all(|(k, _)| matches!(k.as_str(), "ordner" | "dir" | "firmenordner" | "anwenden") || k.is_empty()) {
        msg = pd::company_summary(&cp, &dir);
    } else {
        msg = "Firmenprofil: nichts geändert.".into();
    }
    if has_flag(&args, &["anwenden"]) {
        if w.doc.session.is_none() {
            return out(w, false, format!("{msg} Zum Anwenden fehlt ein geöffnetes Schema."), vec![]);
        }
        let mut r = w.company_apply(Some(&dir));
        r.message = format!("{msg} {}", r.message);
        return r;
    }
    out(w, true, msg, vec![])
}

pub use crate::docs::projtrans::*;

// ------------------------------------------------------------------ grid (view.grid)

/// Switch of `view.grid`: `current` is the state now, `arg` `an`/`aus` (otherwise toggle).
/// Returns the new state and the message. The state (`ToolState.show_grid`) is the caller's.
pub fn grid_toggle(current: bool, arg: Option<&str>) -> (bool, String) {
    let on = match arg.map(|a| a.trim().to_lowercase()).as_deref() {
        Some("an" | "ein" | "1" | "ja" | "true") => true,
        Some("aus" | "0" | "nein" | "false") => false,
        _ => !current,
    };
    (on, format!("Raster: {}", if on { "an" } else { "aus" }))
}

// ------------------------------------------------------------------ settings (main.ewm)

impl Workspace {
    /// Sets settings: pairs (key, value) as `kxdocs::project::plan_settings` checks them. Together they are one undo
    /// step; when nothing changes, none.
    pub fn project_settings_set(&mut self, changes: &[(String, String)]) -> CommandOut {
        let Some(s) = self.doc.session.as_ref() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        if s.project().is_none() {
            return out(self, false, "Die Einstellungen stehen im Projekt (main.ewm); ein Einzelblatt hat keine.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        // check first, then change: a wrong input leaves everything as it was
        let plan = match pd::plan_settings(changes) {
            Ok(p) => p,
            Err(e) => return out(self, false, e, vec![]),
        };
        let s = self.doc.session.as_ref().expect("schema open: checked above");
        let differs = plan.header_differs(s.project().expect("project open: checked above"));
        let profile_differs = plan.profile_differs(s, self.doc.kp.as_ref());
        let rule_differs = plan.rule_differs(self.doc.kp.as_ref());
        if !differs && !profile_differs && !rule_differs {
            return out(self, true, "Einstellungen: nichts zu ändern.", vec![]);
        }
        let rule_before = (self.doc.tag_rule_on(), self.tag_options());
        if differs || rule_differs {
            self.doc.checkpoint();
        }
        if rule_differs || (differs && plan.sets_format()) {
            // parts of the path rule in the sidecar belong to the same step
            ensure_kp(self);
            self.doc.mark_side();
            if let Some(kp) = self.doc.kp.as_mut() {
                plan.apply_rule(kp);
            }
        }
        if differs {
            plan.apply_header(self.doc.session.as_mut().and_then(|s| s.project_mut()).expect("project open: checked above"));
            self.doc.touch_all();
        }
        // header `bmk` and the switch of the path rule agree; when the rule changes, it applies at once
        let mut renamed = 0;
        if differs || rule_differs {
            // an own pattern decides the kind in the header (letter first = kbs), so EWF reads the same
            if let Some(p) = plan.pattern.as_ref().filter(|p| !p.is_empty()) {
                if kxewf::session::pathtags::mode_pattern(&self.doc.tag_mode()).is_some() {
                    crate::commands::set_tag_mode_header(self, if p.starts_with("{bk}") { "kbs" } else { "bks" });
                }
            }
            let on = kxewf::session::pathtags::mode_pattern(&self.doc.tag_mode()).is_some();
            if let Some(kp) = self.doc.kp.as_mut() {
                if plan.sets_format() {
                    kp.tag_rule = if on { "pfad".into() } else { String::new() };
                }
            }
            if (self.doc.tag_rule_on(), self.tag_options()) != rule_before {
                if let Some(rep) = self.apply_tag_rule() {
                    renamed = rep.renamed.len();
                }
                self.doc.touch_all();
            }
            if self.doc.kp.is_some() {
                if let Err(e) = sidecar_save(self) {
                    return out(self, false, e, vec![]);
                }
            }
        }
        if let Some(id) = plan.profile.clone() {
            if let Some(s) = self.doc.session.as_mut() {
                s.tag_profile = kxewf::session::designation::Profile::from_id(&id);
            }
            if let Some(kp) = ensure_kp(self) {
                kp.tag_profile = id;
            }
            if let Err(e) = sidecar_save(self) {
                return out(self, false, e, vec![]);
            }
        }
        let ch = if differs || rule_differs { all_pages(self) } else { vec![] };
        let mut names = plan.names();
        if rule_differs {
            names.push(format!("Pfadregel {}", self.tag_pattern()));
        }
        let more = if renamed > 0 { format!(" {renamed} Kennzeichen umbenannt, Rückgängig mit Strg+Z.") } else { String::new() };
        out(self, true, format!("Einstellungen gesetzt: {}.{more}", names.join(", ")), ch)
    }
}

impl Document {
    /// Settings of the project (header of `main.ewm`). Single sheets have none: then everything is empty.
    pub fn project_settings(&self) -> ProjectSettings {
        pd::settings(self.session.as_ref(), self.kp.as_ref())
    }
}

/// Settings as a command (the command line and the AI call it; no ribbon command). Without an argument the values
/// as a message, otherwise `norm=DIN EN 61346;kennzeichen=knn_pre_upr_din;blattzahl=999;optionen=snap grid;hide=;profil=81346-2009`.
pub fn proj_settings(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.doc.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    if args.is_empty() {
        let s = w.doc.project_settings();
        return out(w, true, pd::settings_summary(&s), vec![]);
    }
    if args.iter().any(|(k, _)| k.is_empty()) {
        return out(w, false, "Einstellungen: Angaben als „schlüssel=wert“, durch „;“ getrennt.", vec![]);
    }
    w.project_settings_set(&args)
}
