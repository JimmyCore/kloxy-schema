//! Company folder and company profile (`proj.company`): the folder in use, the dialog data and the commands.

use super::pathguard::{ai_origin, path_allowed};
use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::{Document, Workspace, PROPOSAL_OPEN};
use kxdocs::project as pd;
use kxewf::session::Logo;
use kxplant::structure::FormInfo;
use kxsdk::project::sidecar::{Attribute, Target, HEADER_NAMES};
use kxsdk::standard::company::{self, CompanyProfile};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn has_flag(args: &[(String, String)], keys: &[&str]) -> bool {
    args.iter().any(|(k, v)| (k.is_empty() && keys.contains(&v.to_lowercase().as_str())) || (keys.contains(&k.as_str()) && !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "false" | "aus")))
}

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

/// The company folder: the thread's ([`CompanyDirHere`]), otherwise the one set, otherwise `%APPDATA%\kloxy\Firma`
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
    /// the types of sheets, with their name and usual document kind class, for the table of forms
    pub sheet_types: Vec<(kxmodel::form::SheetType, &'static str, &'static str)>,
}

impl Workspace {
    /// Applies the company profile to the schema: logo and company texts (one undo step).
    pub fn company_apply(&mut self, dir: Option<&Path>) -> CommandOut {
        if !self.doc.is_open() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.doc.proposal.is_open() {
            return out(self, false, PROPOSAL_OPEN, vec![]);
        }
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (cp, _) = crate::base::settings::company::profile_for_edit(&dir);
        if self.doc.kloxy.is_some() {
            return self.company_apply_kloxy(&cp, &dir);
        }
        self.doc.checkpoint();
        match cp.apply(self.doc.session.as_mut().expect("schema open: checked above in this function"), &dir) {
            Ok(0) => {
                self.doc.drop_checkpoint();
                out(self, true, "Firmenprofil: im Schema stand schon alles so.", vec![])
            }
            Ok(n) => {
                self.doc.touch_all();
                let ch = self.doc.page_nums();
                out(self, true, format!("Firmenprofil angewendet ({n} Änderungen). Mit Speichern ins Schema schreiben."), ch)
            }
            Err(e) => {
                self.rollback();
                out(self, false, format!("Firmenprofil konnte nicht angewendet werden: {e}"), vec![])
            }
        }
    }
}

impl Workspace {
    /// [`Workspace::company_apply`] on a kloxy schematic: the company texts that go to the project head become its
    /// project texts and those that go to a free field of the forms are written there, and the logo of the company
    /// becomes the logo of the forms, one undo step.
    fn company_apply_kloxy(&mut self, cp: &CompanyProfile, dir: &Path) -> CommandOut {
        let Some(k) = self.doc.kloxy.as_ref() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        let mut texts = k.project_texts().clone();
        for a in &cp.attributes {
            if let Target::Header(i) = a.target {
                if let Some(t) = texts.get_mut(i) {
                    *t = a.value.trim().to_string();
                }
            }
        }
        let fields: Vec<([f64; 4], String)> = cp
            .attributes
            .iter()
            .filter_map(|a| match &a.target {
                Target::Field { rect, .. } => Some((*rect, a.value.trim().to_string())),
                _ => None,
            })
            .collect();
        let wanted = match cp.logo(dir) {
            Ok(l) => l,
            Err(e) => return out(self, false, format!("Das Logo liess sich nicht lesen: {e}"), vec![]),
        };
        let page = self.doc.page_nums().first().copied().unwrap_or(0);
        // what changed, counted as EWF counts it: every text that differs, the fields written, the logo
        let done = self.doc.edit_kloxy(page, false, |k| {
            let logo = set_logo(k, wanted.as_ref());
            let changed_texts = texts.iter().zip(k.project_texts().iter()).filter(|(a, b)| a != b).count();
            let head = k.set_project_texts(texts)?;
            let written = crate::docs::projdata::write_fields(k, &fields)?;
            Ok(if head { changed_texts } else { 0 } + usize::from(written) + usize::from(logo))
        });
        match done {
            Ok(e) if e.value > 0 => {
                let ch = self.doc.page_nums();
                out(self, true, format!("Firmenprofil angewendet ({} Änderungen). Mit Speichern ins Schema schreiben.", e.value), ch)
            }
            Ok(_) => out(self, true, "Firmenprofil: im Schema stand schon alles so.", vec![]),
            Err(e) => out(self, false, format!("Firmenprofil konnte nicht angewendet werden: {e}"), vec![]),
        }
    }
}

/// Makes the logo of the forms the one the profile asks for, as `CompanyProfile::apply` does on EWF: the picture or the
/// text, and where it asks for none a picture logo goes and nothing else changes. Returns whether that changed anything.
fn set_logo(k: &mut kxkxp::store::Project, wanted: Option<&Logo>) -> bool {
    let now = k.logo().and_then(kxadapter::ewf::logo_of);
    match wanted {
        Some(w) if now.as_ref().is_some_and(|n| n.same(w)) => false,
        Some(w) => k.set_logo(Some(kxadapter::ewf::logo_rec(w))),
        None if matches!(now, Some(Logo::Picture(_))) => k.set_logo(None),
        None => false,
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
        w.doc.refresh_numbering();
    }
    let dir = get(&args, &["ordner", "dir"]).filter(|d| !d.trim().is_empty()).map(PathBuf::from).unwrap_or_else(company_dir);
    let (mut cp, _) = crate::base::settings::company::profile_for_edit(&dir);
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
        if let Err(e) = crate::base::settings::company::save_profile(&cp, &dir) {
            return out(w, false, e, vec![]);
        }
        msg = format!("Firmenprofil gespeichert in {}.", dir.display());
    } else if args.iter().all(|(k, _)| matches!(k.as_str(), "ordner" | "dir" | "firmenordner" | "anwenden") || k.is_empty()) {
        msg = pd::company_summary(&cp, &dir);
    } else {
        msg = "Firmenprofil: nichts geändert.".into();
    }
    if has_flag(&args, &["anwenden"]) {
        if !w.doc.is_open() {
            return out(w, false, format!("{msg} Zum Anwenden fehlt ein geöffnetes Schema."), vec![]);
        }
        let mut r = w.company_apply(Some(&dir));
        r.message = format!("{msg} {}", r.message);
        return r;
    }
    out(w, true, msg, vec![])
}

impl Document {
    /// Company profile of the company folder (`dir`, otherwise the one set) for the dialog.
    pub fn company_info(&self, dir: Option<&Path>) -> CompanyInfo {
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (profile, exists) = crate::base::settings::company::profile_for_edit(&dir);
        let macros = crate::draw::insert::ewd_files(&dir.join("Makros")).iter().filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string())).collect();
        CompanyInfo {
            logo_path: profile.logo_image.as_ref().map(|f| dir.join(f).display().to_string()),
            forms: crate::plant::pages::forms(),
            macros,
            header_names: HEADER_NAMES.iter().map(|s| s.to_string()).collect(),
            sheet_types: kxmodel::form::SheetType::ALL.iter().map(|t| (*t, t.label(), t.usual_dcc())).collect(),
            dir: dir.display().to_string(),
            exists,
            profile,
        }
    }
}

/// Copies a PNG as the company logo into the company folder (`Logo.png`) and enters it in the profile. Returns the file name.
pub fn company_set_logo(png: &Path, dir: Option<&Path>) -> Result<String, String> {
    crate::base::settings::company::set_logo(png, &dir.map(Path::to_path_buf).unwrap_or_else(company_dir))
}

/// Saves the profile in the company folder (at once, no undo step).
pub fn company_save(profile: &CompanyProfile, dir: Option<&Path>) -> Result<(), String> {
    crate::base::settings::company::save_profile(profile, &dir.map(Path::to_path_buf).unwrap_or_else(company_dir))
}
