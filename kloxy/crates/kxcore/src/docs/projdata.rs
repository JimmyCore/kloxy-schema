//! Projekt-Gruppe als Befehle und Kernfunktionen (Logik aus `msedit`: project/kproject.rs, project/firma.rs,
//! panels/evalui.rs; die Fachlogik liegt in `kxsdk::project::sidecar`, `kxsdk::standard::company`, `kxewf::session`):
//!
//! * `proj.data` (Projektdaten): Attribute des Projekts (Projektnummer, Kunde, Bearbeiter …) lesen und setzen,
//!   ins Schriftfeld des Schemas übernehmen.
//! * `proj.company` (Firmenprofil): Firmentexte, Logo, Standardformular im Firmenordner; auf das Schema anwenden.
//! * `proj.translate` (Übersetzen): feste Texte mit einer Tabelle `Texte_xx.txt` ersetzen (Datei `projtrans.rs`).
//! * `view.grid` (Raster): nur die Schaltlogik (`grid_toggle`); den Zustand hält der Aufrufer.
//! * Einstellungen des Projekts in `main.ewm` (Kopf: Norm, Kennzeichen-Format, Blattzahl, Optionen) lesen/schreiben.
//!
//! Die Pfadprüfung für Aufrufe der KI (`path_allowed`, `AiOrigin`) steht in `pathguard.rs`; sie und `projtrans.rs` gibt dieses
//! Modul unter den alten Pfaden (`kxcore::projdata::…`) weiter.
//!
//! Änderungen am Schema sind ein Rückgängig-Schritt; bewirkt ein Befehl nichts, wird der Schritt wieder weggenommen.
//! Sidecar (`<Name>.schemagpt.json`) und Firmenordner werden sofort gespeichert, ohne Schnappschuss. Parameter
//! kommen als Text in `arg`: `schlüssel=wert` getrennt durch `;`.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::plant::pages::FormInfo;
use crate::workspace::Workspace;
use kxsdk::project::sidecar::{sidecar_path, Attribute, KProject, Target, HEADER_NAMES};
use kxsdk::standard::company::{self, CompanyProfile};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

fn has_flag(args: &[(String, String)], keys: &[&str]) -> bool {
    args.iter().any(|(k, v)| (k.is_empty() && keys.contains(&v.to_lowercase().as_str())) || (keys.contains(&k.as_str()) && !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "false" | "aus")))
}

pub(crate) fn sidecar_save(w: &mut Workspace) -> Result<(), String> {
    let (Some(kp), Some(path)) = (w.kp.as_ref(), w.path.as_ref()) else { return Ok(()) };
    kp.save(&sidecar_path(path)).map_err(|e| format!("Projektdatei konnte nicht gespeichert werden: {e}"))
}

/// Das Anlagenmodell aus dem Sidecar; fehlt es, entsteht es aus den Vorgaben (wie im alten Programm beim Öffnen).
pub(crate) fn ensure_kp(w: &mut Workspace) -> Option<&mut KProject> {
    if w.kp.is_none() {
        let s = w.session.as_ref()?;
        let first = s.page_list().first().map(|p| p.0).unwrap_or(0);
        w.kp = Some(KProject::defaults(s, first));
    }
    w.kp.as_mut()
}

// ------------------------------------------------------------------ Projektdaten (proj.data)

/// Ein freies Formularfeld des Blatts, das ein Attribut als Ziel haben kann.
#[derive(Serialize, Clone, Debug)]
pub struct FieldChoice {
    pub rect: [f64; 4],
    pub label: String,
    pub text: String,
    /// Beschriftung für die Auswahl, z. B. „Feld neben „Bearb.“ (424/105)“
    pub describe: String,
}

/// Was der Dialog „Projektdaten“ braucht.
#[derive(Serialize, Clone, Debug)]
pub struct ProjectData {
    /// Projekt (.ewf) mit Projektkopf, sonst ein Einzelblatt (dann gibt es die Ziele „Projektkopf“ nicht)
    pub is_project: bool,
    /// Pfad der Datei `<Name>.schemagpt.json`
    pub sidecar: Option<String>,
    /// die Datei gibt es schon (sonst sind es die Vorgaben, gespeichert wird beim ersten Übernehmen)
    pub saved: bool,
    /// Projektkopf (Pro_0 … Pro_2) wie im Schema
    pub header: [String; 3],
    pub header_names: Vec<String>,
    pub attributes: Vec<Attribute>,
    /// Ziel je Attribut als Text
    pub target_texts: Vec<String>,
    /// freie Formularfelder des aktuellen Blatts (Auswahl für „Ziel im Schema“)
    pub fields: Vec<FieldChoice>,
    /// Hinweise, z. B. zwei Attribute mit demselben Feld
    pub warnings: Vec<String>,
}

fn target_text(t: &Target) -> String {
    t.describe()
}

fn duplicate_targets(attrs: &[Attribute]) -> Vec<String> {
    let mut seen: Vec<[f64; 4]> = Vec::new();
    let mut out = Vec::new();
    for a in attrs {
        if let Target::Field { rect, .. } = &a.target {
            if seen.iter().any(|r| kxewf::session::same_rect(r, rect)) {
                out.push(format!("„{}“ hat dasselbe Feld wie ein anderes Attribut.", a.label));
            }
            seen.push(*rect);
        }
    }
    out
}

fn alias_label(key: &str) -> Option<&'static str> {
    Some(match key {
        "nummer" | "projektnr" | "projektnummer" => "projektnummer",
        "name" | "projekt" | "projektname" => "projektname",
        "zusatz" | "web" => "zusatz / web",
        "geprüft" | "geprueft" | "prüfer" | "pruefer" => "geprüft",
        _ => return None,
    })
}

fn find_attr(attrs: &[Attribute], key: &str) -> Option<usize> {
    let k = key.trim().to_lowercase();
    let want = alias_label(&k).unwrap_or(k.as_str()).to_string();
    attrs.iter().position(|a| a.label.trim().to_lowercase() == want).or_else(|| attrs.iter().position(|a| a.label.trim().to_lowercase().starts_with(&want)))
}

impl Workspace {
    /// Projektdaten für den Dialog: Attribute aus dem Sidecar (oder die Vorgaben, gefüllt aus dem Schema).
    pub fn project_data(&self) -> ProjectData {
        let Some(s) = self.session.as_ref() else {
            return ProjectData {
                is_project: false,
                sidecar: None,
                saved: false,
                header: Default::default(),
                header_names: HEADER_NAMES.iter().map(|s| s.to_string()).collect(),
                attributes: vec![],
                target_texts: vec![],
                fields: vec![],
                warnings: vec![],
            };
        };
        let sidecar = self.path.as_ref().map(|p| sidecar_path(p));
        let attributes = match &self.kp {
            Some(k) => k.attributes.clone(),
            None => KProject::defaults(s, s.page_list().first().map(|p| p.0).unwrap_or(0)).attributes,
        };
        let page = if self.sel_page > 0 { self.sel_page } else { s.page_list().first().map(|p| p.0).unwrap_or(0) };
        let fields: Vec<FieldChoice> = s
            .free_fields(page)
            .into_iter()
            .map(|f| {
                let t = Target::Field { rect: f.rect, label: f.label.clone() };
                let describe = if f.text.is_empty() { t.describe() } else { format!("{}  = „{}“", t.describe(), f.text) };
                FieldChoice { rect: f.rect, label: f.label, text: f.text, describe }
            })
            .collect();
        ProjectData {
            is_project: s.project().is_some(),
            saved: sidecar.as_ref().map(|p| p.is_file()).unwrap_or(false),
            sidecar: sidecar.map(|p| p.display().to_string()),
            header: s.project_header(),
            header_names: HEADER_NAMES.iter().map(|s| s.to_string()).collect(),
            target_texts: attributes.iter().map(|a| target_text(&a.target)).collect(),
            warnings: duplicate_targets(&attributes),
            attributes,
            fields,
        }
    }

    /// Attribute ersetzen (der Dialog „Projektdaten“ schickt die ganze Tabelle), im Sidecar speichern und, mit
    /// `apply`, ins Schema schreiben (ein Rückgängig-Schritt; „nichts geändert“ legt keinen Schritt an).
    pub fn project_data_set(&mut self, attributes: Vec<Attribute>, apply: bool) -> CommandOut {
        if self.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        let had_project = self.session.as_ref().map(|s| s.project().is_some()).unwrap_or(false);
        // Ziel „Projektkopf“ gibt es nur im Projekt
        if !had_project {
            if let Some(a) = attributes.iter().find(|a| matches!(a.target, Target::Header(_))) {
                return out(self, false, format!("„{}“: den Projektkopf gibt es nur in Projekten (.ewf).", a.label), vec![]);
            }
        }
        if let Some(a) = attributes.iter().find(|a| matches!(&a.target, Target::Header(i) if *i >= HEADER_NAMES.len())) {
            return out(self, false, format!("„{}“: der Projektkopf hat nur drei Texte.", a.label), vec![]);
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
        self.checkpoint();
        let r = {
            let kp = self.kp.clone().unwrap_or_default();
            kp.apply(self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"))
        };
        match r {
            Ok(0) => {
                self.drop_checkpoint();
                out(self, true, "Projektdaten gespeichert; im Schema stand schon alles so.", vec![])
            }
            Ok(n) => {
                self.touch_all();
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

/// `proj.data` (Projektdaten). Ohne Argument (oder `lesen`): die Attribute als Meldung. Sonst `Attribut=Wert;…`
/// (Bezeichnung wie im Dialog, Groß-/Kleinschreibung egal, auch ein Anfang genügt; Kurznamen `nummer`, `name`,
/// `web`; `+Neues Attribut=Wert` legt ein Attribut ohne Ziel an), danach ins Schema schreiben (`anwenden=nein`
/// speichert nur im Sidecar). Die Ziele (Projektkopf, Formularfeld) bleiben, wie sie sind; ändert man sie, geht das
/// über `Workspace::project_data_set`.
pub fn proj_data(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let apply = get(&args, &["anwenden", "übernehmen", "uebernehmen"]).map(|v| !matches!(v.to_lowercase().as_str(), "nein" | "n" | "0" | "aus" | "false")).unwrap_or(true);
    let sets: Vec<&(String, String)> = args.iter().filter(|(k, _)| !k.is_empty() && !["anwenden", "übernehmen", "uebernehmen"].contains(&k.as_str())).collect();
    let d = w.project_data();
    if sets.is_empty() {
        let list: Vec<String> = d.attributes.iter().map(|a| format!("{} = {}", a.label, if a.value.trim().is_empty() { "–" } else { a.value.trim() })).collect();
        return out(w, true, format!("Projektdaten: {}", list.join("; ")), vec![]);
    }
    let mut attrs = d.attributes;
    let mut added: Vec<String> = Vec::new();
    for (k, v) in sets {
        if let Some(name) = k.strip_prefix('+') {
            let label = name.trim();
            if label.is_empty() || attrs.iter().any(|a| a.label.trim().eq_ignore_ascii_case(label)) {
                return out(w, false, format!("„{label}“ gibt es schon oder hat keinen Namen."), vec![]);
            }
            // Groß-/Kleinschreibung der Eingabe bleibt: der Schlüssel ist klein geschrieben, das Original steht in `arg`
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
        match find_attr(&attrs, k) {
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

// ------------------------------------------------------------------ Firmenprofil (proj.company)

static COMPANY_DIR: Mutex<Option<PathBuf>> = Mutex::new(None);

thread_local! {
    static COMPANY_DIR_HERE: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// Firmenordner dauerhaft wechseln, für das ganze Programm (die Oberfläche merkt ihn in ihren Einstellungen und ruft
/// das beim Start). `None`: wieder der Standardordner.
pub fn set_company_dir(dir: Option<PathBuf>) {
    if let Ok(mut g) = COMPANY_DIR.lock() {
        *g = dir;
    }
}

/// Der Firmenordner: der des Threads ([`CompanyDirHere`]), sonst der gesetzte, sonst `%APPDATA%\SchemaGPT\Firma`
/// (`kxsdk::standard::company::default_dir`).
pub fn company_dir() -> PathBuf {
    COMPANY_DIR_HERE.with(|c| c.borrow().clone()).or_else(|| COMPANY_DIR.lock().ok().and_then(|g| g.clone())).unwrap_or_else(company::default_dir)
}

/// Eigener Firmenordner für diesen Thread, solange die Marke lebt; danach gilt wieder der vorige. Der Kern läuft auf
/// einem Thread, also sieht jeder Befehl auf diesem Thread den Ordner (wie [`AiOrigin`]). So arbeiten Tests mit je
/// eigenem Firmenordner gleichzeitig, statt über den programmweiten Ordner nacheinander laufen zu müssen.
///
/// ```ignore
/// let _firma = kxcore::projdata::CompanyDirHere::enter(temp.join("Firma"));
/// kxcore::plc::ensure_symbols_now(&mut w); // schreibt nach temp/Firma
/// ```
pub struct CompanyDirHere(Option<PathBuf>);

impl CompanyDirHere {
    pub fn enter(dir: impl Into<PathBuf>) -> CompanyDirHere {
        CompanyDirHere(COMPANY_DIR_HERE.with(|c| c.replace(Some(dir.into()))))
    }
}

/// Firmenordner des Threads setzen und den vorigen liefern (für [`crate::settings::SettingsHere`]).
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

/// Was der Dialog „Firmenprofil“ braucht.
#[derive(Serialize, Clone, Debug)]
pub struct CompanyInfo {
    pub dir: String,
    /// im Ordner liegt schon ein Profil (sonst sind es die Vorgaben)
    pub exists: bool,
    pub profile: CompanyProfile,
    /// vollständiger Pfad des Logobilds, wenn eines gewählt ist
    pub logo_path: Option<String>,
    /// Formulare zur Auswahl (Ordner „Formulare“ der Bibliothek)
    pub forms: Vec<FormInfo>,
    /// Firmenmakros (`<Firma>/Makros/*.ewd`), Namen ohne Endung
    pub macros: Vec<String>,
    /// Ziele für die Firmentexte: Projektkopf 1–3
    pub header_names: Vec<String>,
}

fn load_company(dir: &Path) -> (CompanyProfile, bool) {
    match CompanyProfile::load(dir) {
        Some(p) => (p, true),
        None => (CompanyProfile::default(), false),
    }
}

impl Workspace {
    /// Firmenprofil des Firmenordners (`dir`, sonst der gesetzte) für den Dialog.
    pub fn company_info(&self, dir: Option<&Path>) -> CompanyInfo {
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (profile, exists) = load_company(&dir);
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

    /// Profil im Firmenordner speichern (sofort, kein Rückgängig-Schritt).
    pub fn company_save(&mut self, profile: &CompanyProfile, dir: Option<&Path>) -> Result<(), String> {
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        profile.save(&dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden ({}): {e}", dir.display()))
    }

    /// Ein PNG als Firmenlogo in den Firmenordner kopieren (`Logo.png`) und im Profil eintragen. Liefert den Dateinamen.
    pub fn company_set_logo(&mut self, png: &Path, dir: Option<&Path>) -> Result<String, String> {
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let data = std::fs::read(png).map_err(|e| format!("{}: {e}", png.display()))?;
        kxewf::image::decode_png(&data).map_err(|e| format!("Bild kann nicht gelesen werden: {e}"))?;
        std::fs::create_dir_all(&dir).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", dir.display()))?;
        std::fs::write(dir.join("Logo.png"), data).map_err(|e| format!("Logo konnte nicht kopiert werden: {e}"))?;
        let (mut p, _) = load_company(&dir);
        p.logo_image = Some("Logo.png".into());
        p.save(&dir).map_err(|e| format!("Firmenprofil konnte nicht gespeichert werden: {e}"))?;
        Ok("Logo.png".into())
    }

    /// Firmenprofil auf das Schema anwenden: Logo und Firmentexte ins Schema (ein Rückgängig-Schritt).
    pub fn company_apply(&mut self, dir: Option<&Path>) -> CommandOut {
        if self.session.is_none() {
            return out(self, false, "Kein Schema geöffnet.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        let dir = dir.map(Path::to_path_buf).unwrap_or_else(company_dir);
        let (cp, _) = load_company(&dir);
        self.checkpoint();
        match cp.apply(self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"), &dir) {
            Ok(0) => {
                self.drop_checkpoint();
                out(self, true, "Firmenprofil: im Schema stand schon alles so.", vec![])
            }
            Ok(n) => {
                self.touch_all();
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

/// `proj.company` (Firmenprofil). `arg` (alles optional, ohne Argument zeigt die Meldung das Profil):
/// `ordner=<Pfad>` (nur für diesen Aufruf), `firmenordner=<Pfad>` (wechselt den Firmenordner dauerhaft, leer = Standard),
/// `<Text-Bezeichnung>=<Wert>` für die Firmentexte (`firma`, `adresse`, `telefon`, `web` oder eigene; `+Neu=Wert` legt
/// einen an), `logo=Zeile1|Zeile2` (Text-Logo, leer = Logo des Schemas behalten), `logogroesse=24`, `logofett=ja`,
/// `logobild=<PNG-Pfad>` (kopiert nach `Logo.png` im Firmenordner; `logobild=kein` entfernt es),
/// `formular=<Pfad>` (leer = aus dem Formular-Ordner), `auto=ja` (beim Speichern anwenden), `anwenden` (danach auf das
/// offene Schema anwenden, ein Rückgängig-Schritt). Das Profil wird sofort im Firmenordner gespeichert.
pub fn proj_company(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // Aufrufe der KI: jeder Pfad (Ordner, Logo, Formular) muss in einem erlaubten Ordner liegen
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
    let (mut cp, _) = load_company(&dir);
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
                    // Bild in den Firmenordner kopieren; das Profil wird unten mit allem anderen gespeichert
                    let png = PathBuf::from(v);
                    let data = match std::fs::read(&png)
                        .map_err(|e| format!("{}: {e}", png.display()))
                        .and_then(|d| kxewf::image::decode_png(&d).map(|_| d).map_err(|e| format!("Bild kann nicht gelesen werden: {e}")))
                    {
                        Ok(d) => d,
                        Err(e) => return out(w, false, e, vec![]),
                    };
                    if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(dir.join("Logo.png"), data)) {
                        return out(w, false, format!("Logo konnte nicht kopiert werden: {e}"), vec![]);
                    }
                    cp.logo_image = Some("Logo.png".into());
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
                    match find_attr(&cp.attributes, other) {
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
        let texts: Vec<String> = cp.attributes.iter().map(|a| format!("{} = {}", a.label, if a.value.trim().is_empty() { "–" } else { a.value.trim() })).collect();
        let logo = match (&cp.logo_image, cp.logo_lines.is_empty()) {
            (Some(f), _) => format!("Logo: Bild {f}"),
            (None, false) => format!("Logo: Text „{}“", cp.logo_lines.join(" / ")),
            (None, true) => "Logo: das des Schemas".to_string(),
        };
        msg = format!("Firmenprofil ({}): {}; {logo}", dir.display(), texts.join("; "));
    } else {
        msg = "Firmenprofil: nichts geändert.".into();
    }
    if has_flag(&args, &["anwenden"]) {
        if w.session.is_none() {
            return out(w, false, format!("{msg} Zum Anwenden fehlt ein geöffnetes Schema."), vec![]);
        }
        let mut r = w.company_apply(Some(&dir));
        r.message = format!("{msg} {}", r.message);
        return r;
    }
    out(w, true, msg, vec![])
}

pub use crate::docs::projtrans::*;

// ------------------------------------------------------------------ Raster (view.grid)

/// Schaltlogik von `view.grid`: `current` ist der Zustand jetzt, `arg` `an`/`aus` (sonst umschalten).
/// Liefert den neuen Zustand und die Meldung. Der Zustand (`ToolState.show_grid`) liegt beim Aufrufer.
pub fn grid_toggle(current: bool, arg: Option<&str>) -> (bool, String) {
    let on = match arg.map(|a| a.trim().to_lowercase()).as_deref() {
        Some("an" | "ein" | "1" | "ja" | "true") => true,
        Some("aus" | "0" | "nein" | "false") => false,
        _ => !current,
    };
    (on, format!("Raster: {}", if on { "an" } else { "aus" }))
}

// ------------------------------------------------------------------ Einstellungen (main.ewm)

/// Wörter der Zeile `option` im Projektkopf von `main.ewm` (Ansicht-Optionen von EWF).
pub const OPTION_WORDS: [&str; 7] = ["snap", "grid", "lines", "trace", "color", "frame", "memos"];

/// Projekt-Einstellungen aus dem Kopf von `main.ewm` (und das Kennzeichen-Profil aus dem Sidecar).
#[derive(Serialize, Clone, Debug)]
pub struct ProjectSettings {
    pub is_project: bool,
    pub created: String,
    pub modified: String,
    /// Projektkopf 1–3 (Pro_0 … Pro_2); gehört zu den Projektdaten, steht hier der Vollständigkeit halber
    pub header: [String; 3],
    /// Norm, z. B. „DIN 40719-2“
    pub norm: String,
    /// Kennzeichen-Format roh (`bmk`), z. B. „knn_pre_anl_upr_din“
    pub tag_format: String,
    /// Nummerierung der Kennzeichen: `man` von Hand, `knn` fortlaufend, `nrm` je Anlage
    pub tag_mode: String,
    pub tag_prefix: bool,
    pub tag_upper: bool,
    pub tag_per_anl: bool,
    /// höchste Blattnummer (`pages`)
    pub max_pages: i64,
    /// eingeschaltete Optionen aus `OPTION_WORDS`
    pub options: Vec<String>,
    /// alle möglichen Optionen
    pub option_words: Vec<&'static str>,
    pub hide: String,
    /// Logo-Kennung (`logo`), ändert man mit dem Firmenprofil
    pub logo: String,
    /// Kennzeichen-Buchstaben (Sidecar): `din40719`, `81346-2009`, `81346-2020`
    pub tag_profile: String,
    pub tag_profiles: Vec<(String, String)>,
    /// Pfadregel (bei `bks`/`kbs`): eigenes Muster (leer = nach Kopf), Index neu ordnen, Leisten aufteilen, Kabel fortlaufend
    pub tag_pattern: String,
    pub tag_reorder: bool,
    pub tag_split_strips: bool,
    pub tag_cables_serial: bool,
}

impl Workspace {
    /// Einstellungen des Projekts (Kopf von `main.ewm`). Einzelblätter haben keine: dann ist alles leer.
    pub fn project_settings(&self) -> ProjectSettings {
        let profiles = kxewf::session::designation::Profile::ALL.iter().map(|p| (p.id().to_string(), p.name().to_string())).collect();
        let Some(s) = self.session.as_ref() else {
            return ProjectSettings {
                is_project: false,
                created: String::new(),
                modified: String::new(),
                header: Default::default(),
                norm: String::new(),
                tag_format: String::new(),
                tag_mode: String::new(),
                tag_prefix: false,
                tag_upper: false,
                tag_per_anl: false,
                max_pages: 0,
                options: vec![],
                option_words: OPTION_WORDS.to_vec(),
                hide: String::new(),
                logo: String::new(),
                tag_profile: String::new(),
                tag_profiles: profiles,
                tag_pattern: String::new(),
                tag_reorder: false,
                tag_split_strips: false,
                tag_cables_serial: false,
            };
        };
        let p = s.project();
        let h = |k: &str| p.and_then(|p| p.header(k)).unwrap_or_default().trim().to_string();
        let f = s.tag_format();
        ProjectSettings {
            is_project: p.is_some(),
            created: h("create"),
            modified: h("modify"),
            header: s.project_header(),
            norm: h("norm"),
            tag_format: h("bmk"),
            tag_mode: f.mode,
            tag_prefix: f.prefix,
            tag_upper: f.upper,
            tag_per_anl: f.per_anl,
            max_pages: h("pages").parse().unwrap_or(0),
            options: h("option").split_whitespace().map(str::to_string).collect(),
            option_words: OPTION_WORDS.to_vec(),
            hide: h("hide"),
            logo: h("logo"),
            tag_profile: self.kp.as_ref().map(|k| k.tag_profile.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| s.tag_profile.id().to_string()),
            tag_profiles: profiles,
            tag_pattern: self.kp.as_ref().map(|k| k.tag_pattern.clone()).unwrap_or_default(),
            tag_reorder: self.kp.as_ref().is_some_and(|k| k.tag_reorder),
            tag_split_strips: self.kp.as_ref().is_some_and(|k| k.tag_split_strips),
            tag_cables_serial: self.kp.as_ref().is_some_and(|k| k.tag_cables_serial),
        }
    }

    /// Einstellungen setzen: Paare (Schlüssel, Wert), Schlüssel `norm`, `kennzeichen` (oder `bmk`), `blattzahl` (oder
    /// `pages`), `optionen` (Wörter aus `OPTION_WORDS`, durch Leerzeichen oder Komma getrennt), `hide`, `profil`
    /// (Kennzeichen-Buchstaben, im Sidecar). Alles zusammen ist ein Rückgängig-Schritt; ändert sich nichts, keiner.
    pub fn project_settings_set(&mut self, changes: &[(String, String)]) -> CommandOut {
        let Some(s) = self.session.as_ref() else { return out(self, false, "Kein Schema geöffnet.", vec![]) };
        if s.project().is_none() {
            return out(self, false, "Die Einstellungen stehen im Projekt (main.ewm); ein Einzelblatt hat keine.", vec![]);
        }
        if self.proposal_open() {
            return out(self, false, "Erst den Vorschlag der KI übernehmen oder verwerfen.", vec![]);
        }
        // erst prüfen, dann ändern: eine falsche Eingabe lässt alles wie es war
        let mut header: Vec<(&'static str, String)> = Vec::new();
        let mut profile: Option<String> = None;
        let mut pattern: Option<String> = None;
        let mut opts: Vec<(u8, bool)> = Vec::new();
        for (k, v) in changes {
            let v = v.trim();
            match k.trim().to_lowercase().as_str() {
                "norm" => header.push(("norm", v.to_string())),
                "kennzeichen" | "bmk" | "kennzeichenformat" => {
                    if v.is_empty() || v.contains(char::is_whitespace) {
                        return out(self, false, format!("Kennzeichen-Format „{v}“: Teile mit „_“ verbunden, ohne Leerzeichen (z. B. knn_pre_upr_din)."), vec![]);
                    }
                    if !matches!(v.split('_').next(), Some("man" | "knn" | "nrm" | "bks" | "kbs")) {
                        return out(
                            self,
                            false,
                            format!("Kennzeichen-Format „{v}“ muss mit man, knn, nrm, bks oder kbs beginnen (von Hand, fortlaufend, je Anlage, nach Blatt und Pfad 101M2, nach Pfad M1012)."),
                            vec![],
                        );
                    }
                    header.push(("bmk", v.to_string()));
                }
                "blattzahl" | "pages" | "seiten" => match v.parse::<i64>() {
                    Ok(n) if (1..=9999).contains(&n) => header.push(("pages", n.to_string())),
                    _ => return out(self, false, format!("Blattzahl „{v}“: eine Zahl von 1 bis 9999."), vec![]),
                },
                "optionen" | "option" => {
                    let words: Vec<String> = v.split([' ', ',', ';']).map(str::trim).filter(|w| !w.is_empty()).map(str::to_lowercase).collect();
                    if let Some(bad) = words.iter().find(|w| !OPTION_WORDS.contains(&w.as_str())) {
                        return out(self, false, format!("Option „{bad}“ gibt es nicht. Möglich: {}.", OPTION_WORDS.join(", ")), vec![]);
                    }
                    // Reihenfolge wie EWF sie schreibt
                    let ordered: Vec<&str> = OPTION_WORDS.iter().copied().filter(|o| words.iter().any(|w| w == o)).collect();
                    header.push(("option", ordered.join(" ")));
                }
                "hide" => header.push(("hide", v.to_string())),
                "muster" => {
                    let std = kxewf::session::pathtags::DEFAULT_PATTERN;
                    let val = if v == std { "" } else { v };
                    if !val.is_empty() {
                        if let Err(e) = kxewf::session::pathtags::check_pattern(val) {
                            return out(self, false, e, vec![]);
                        }
                    }
                    pattern = Some(val.to_string());
                }
                "index" | "leisten" | "kabel" => {
                    let on = match (k.trim().to_lowercase().as_str(), v.to_lowercase().as_str()) {
                        ("index", "stabil") | ("leisten", "ganz") | ("kabel", "pfad") => false,
                        ("index", "neu") | ("leisten", "aufteilen") | ("kabel", "fortlaufend") => true,
                        _ => return out(self, false, format!("„{k}={v}“ unbekannt: index=stabil|neu, leisten=ganz|aufteilen, kabel=pfad|fortlaufend."), vec![]),
                    };
                    let field = match k.trim().to_lowercase().as_str() {
                        "index" => 0,
                        "leisten" => 1,
                        _ => 2,
                    };
                    opts.push((field, on));
                }
                "profil" | "kennzeichenprofil" => {
                    let id = kxewf::session::designation::Profile::ALL.iter().find(|p| p.id() == v || p.name().eq_ignore_ascii_case(v)).map(|p| p.id());
                    match id {
                        Some(id) => profile = Some(id.to_string()),
                        None => {
                            return out(
                                self,
                                false,
                                format!("Profil „{v}“ gibt es nicht. Möglich: {}.", kxewf::session::designation::Profile::ALL.iter().map(|p| p.id()).collect::<Vec<_>>().join(", ")),
                                vec![],
                            )
                        }
                    }
                }
                other => {
                    return out(self, false, format!("Einstellung „{other}“ gibt es nicht. Möglich: norm, kennzeichen, blattzahl, optionen, hide, profil, muster, index, leisten, kabel."), vec![])
                }
            }
        }
        // ändert sich im Kopf etwas?
        let differs = {
            let p = self.session.as_ref().and_then(|s| s.project()).expect("Projekt offen: weiter oben in dieser Funktion geprüft");
            header.iter().any(|(k, v)| p.header(k).unwrap_or_default().trim() != v.trim())
        };
        let profile_differs = profile
            .as_ref()
            .map(|id| self.session.as_ref().map(|s| s.tag_profile.id() != id.as_str()).unwrap_or(false) || self.kp.as_ref().map(|k| k.tag_profile != *id).unwrap_or(true))
            .unwrap_or(false);
        let kp_flags = |k: &kxsdk::project::sidecar::KProject| [k.tag_reorder, k.tag_split_strips, k.tag_cables_serial];
        let rule_differs = pattern.as_ref().is_some_and(|p| self.kp.as_ref().map(|k| k.tag_pattern != *p).unwrap_or(!p.is_empty()))
            || opts.iter().any(|(f, on)| self.kp.as_ref().map(|k| kp_flags(k)[*f as usize]).unwrap_or(false) != *on);
        if !differs && !profile_differs && !rule_differs {
            return out(self, true, "Einstellungen: nichts zu ändern.", vec![]);
        }
        let rule_before = (self.tag_rule_on(), self.tag_options());
        if differs || rule_differs {
            self.checkpoint();
        }
        if rule_differs || (differs && header.iter().any(|(k, _)| *k == "bmk")) {
            // Pfadregel-Teile im Sidecar gehören zum selben Schritt
            ensure_kp(self);
            self.mark_side();
            if let Some(kp) = self.kp.as_mut() {
                if let Some(p) = &pattern {
                    kp.tag_pattern = p.clone();
                }
                for (f, on) in &opts {
                    match f {
                        0 => kp.tag_reorder = *on,
                        1 => kp.tag_split_strips = *on,
                        _ => kp.tag_cables_serial = *on,
                    }
                }
            }
        }
        if differs {
            let p = self.session.as_mut().and_then(|s| s.project_mut()).expect("Projekt offen: weiter oben in dieser Funktion geprüft");
            if let Some(h) = p.main_mut().section_mut("HEADER") {
                for (k, v) in &header {
                    h.set(k, v);
                }
            }
            p.mark_modified();
            self.touch_all();
        }
        // Kopf `bmk` und Schalter der Pfadregel stimmen überein; ändert sich die Regel, gilt sie gleich
        let mut renamed = 0;
        if differs || rule_differs {
            // ein eigenes Muster bestimmt, welche Art im Kopf steht (Buchstabe vorne = kbs), damit EWF dasselbe liest
            if let Some(p) = pattern.as_ref().filter(|p| !p.is_empty()) {
                if kxewf::session::pathtags::mode_pattern(&self.tag_mode()).is_some() {
                    crate::commands::set_tag_mode_header(self, if p.starts_with("{bk}") { "kbs" } else { "bks" });
                }
            }
            let on = kxewf::session::pathtags::mode_pattern(&self.tag_mode()).is_some();
            if let Some(kp) = self.kp.as_mut() {
                if header.iter().any(|(k, _)| *k == "bmk") {
                    kp.tag_rule = if on { "pfad".into() } else { String::new() };
                }
            }
            if (self.tag_rule_on(), self.tag_options()) != rule_before {
                if let Some(rep) = self.apply_tag_rule() {
                    renamed = rep.renamed.len();
                }
                self.touch_all();
            }
            if self.kp.is_some() {
                if let Err(e) = sidecar_save(self) {
                    return out(self, false, e, vec![]);
                }
            }
        }
        if let Some(id) = profile {
            if let Some(s) = self.session.as_mut() {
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
        let mut names: Vec<String> = header.iter().map(|(k, v)| format!("{k} = {}", if v.is_empty() { "–" } else { v })).collect();
        if rule_differs {
            names.push(format!("Pfadregel {}", self.tag_pattern()));
        }
        let more = if renamed > 0 { format!(" {renamed} Kennzeichen umbenannt, Rückgängig mit Strg+Z.") } else { String::new() };
        out(self, true, format!("Einstellungen gesetzt: {}.{more}", names.join(", ")), ch)
    }
}

/// Einstellungen als Befehl (die Befehlszeile und die KI rufen es auf; kein Menüband-Befehl). Ohne Argument die
/// Werte als Meldung, sonst `norm=DIN EN 61346;kennzeichen=knn_pre_upr_din;blattzahl=999;optionen=snap grid;hide=;profil=81346-2009`.
pub fn proj_settings(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if w.session.is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    if args.is_empty() {
        let s = w.project_settings();
        let tag = match s.tag_mode.as_str() {
            "knn" => "fortlaufend",
            "nrm" => "je Anlage",
            "bks" | "kbs" => "nach Blatt und Pfad",
            _ => "von Hand",
        };
        return out(
            w,
            true,
            format!(
                "Einstellungen: Norm {}, Kennzeichen {} ({tag}), höchstes Blatt {}, Optionen {}, Buchstaben {}",
                if s.norm.is_empty() { "–" } else { &s.norm },
                s.tag_format,
                s.max_pages,
                s.options.join(" "),
                s.tag_profile
            ),
            vec![],
        );
    }
    if let Some((k, _)) = args.iter().find(|(k, _)| k.is_empty()) {
        let _ = k;
        return out(w, false, "Einstellungen: Angaben als „schlüssel=wert“, durch „;“ getrennt.", vec![]);
    }
    w.project_settings_set(&args)
}
