//! Setting up a new company: a few answers make a company folder with sensible Swiss defaults, version 1 of its standard.
//!
//! The folder gets the company profile (name, address, logo, standard form), a form for the chosen paper in two title
//! block variants, three sheet templates, three list definitions, the pipeline of the profile `iec-basis`, and the standard
//! with the letter profile and the conductor colours chosen. The person who sets it up is the first author in its change log.

use super::super::cx::CompanyData;
use super::{changes, files};
use crate::check::norm_rules::ColourRule;
use kxadapter::ewf::build_form as build_preset;
use kxkxp::file::SheetKind;
use kxkxp::template::SheetTemplate;
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::Standard;
use kxsdk::api::standard::forms::{preset_file_name, Paper, Preset, TitleStyle};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// Which table of letters for the tags a company starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Letters {
    Iec2009,
    Iec2020,
    Din40719,
}

impl Letters {
    fn profile(self) -> kxmodel::designation::Profile {
        match self {
            Letters::Iec2009 => kxmodel::designation::Profile::Iec81346_2009,
            Letters::Iec2020 => kxmodel::designation::Profile::Iec81346_2020,
            Letters::Din40719 => kxmodel::designation::Profile::Din40719,
        }
    }
}

/// Which colours the conductors have.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Colours {
    /// as in Switzerland (NIV, SN 411000): L1 brown, L2 black, L3 grey, N light blue, PE green-yellow
    Ch,
    /// as machines are wired after EN 60204-1: the phase conductors black, N blue, PE green-yellow
    En60204,
}

impl Colours {
    /// The rows of the setting.
    pub fn rules(self) -> Vec<ColourRule> {
        let rows: [(&str, &str); 6] = match self {
            Colours::Ch => [("L1", "BN"), ("L2", "BK"), ("L3", "GY"), ("N", "BU"), ("PE", "GNYE"), ("PEN", "GNYE")],
            Colours::En60204 => [("L1", "BK"), ("L2", "BK"), ("L3", "BK"), ("N", "BU"), ("PE", "GNYE"), ("PEN", "GNYE")],
        };
        rows.into_iter().map(|(p, c)| ColourRule { potential: p.into(), colour: c.into() }).collect()
    }
}

/// The answers of the assistant.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct NewCompany {
    /// the company folder to make; it may exist but must hold no standard yet
    pub dir: PathBuf,
    pub name: String,
    #[serde(default)]
    pub address: String,
    /// a PNG; without one the name is the logo
    #[serde(default)]
    pub logo: Option<PathBuf>,
    /// the person who maintains the standard: the first author of its log
    pub manager: String,
    pub letters: Letters,
    pub colours: Colours,
    pub paper: Paper,
}

/// What the assistant made.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Created {
    pub dir: String,
    pub version: u32,
    pub forms: Vec<String>,
    pub templates: Vec<String>,
    pub lists: Vec<String>,
}

/// The sheet templates a new company starts with: title and kind.
const TEMPLATES: [(&str, SheetKind); 3] = [("Stromlaufplan", SheetKind::Electrical), ("Prinzipschema", SheetKind::Principle), ("Liste", SheetKind::List)];

/// The list definitions a new company starts with, by id.
const LISTS: [&str; 3] = ["stueckliste_iec62027", "kabel_aderfarben", "geraete_artikel"];

fn check(c: &NewCompany) -> Result<(), String> {
    if c.name.trim().is_empty() {
        return Err("Der Firmenname fehlt.".into());
    }
    if c.manager.trim().is_empty() {
        return Err("Der Name der Person fehlt, die den Standard pflegt.".into());
    }
    if c.dir.as_os_str().is_empty() {
        return Err("Der Ordner der Firma fehlt.".into());
    }
    if c.dir.is_file() {
        return Err(format!("{} ist eine Datei, kein Ordner.", c.dir.display()));
    }
    if super::super::company::standard_in(&c.dir).is_some() || kxsdk::api::standard::drawing::standard_dir(&c.dir).join(kxsdk::api::standard::drawing::FILE).exists() {
        return Err(format!("In {} gibt es schon einen Firmenstandard.", c.dir.display()));
    }
    Ok(())
}

/// Makes the company folder from the answers.
pub fn create(c: &NewCompany) -> Result<Created, String> {
    check(c)?;
    let dir = c.dir.as_path();
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // forms: the chosen paper, band and block, the band is the standard
    let mut forms = Vec::new();
    for title in [TitleStyle::Band, TitleStyle::Block] {
        let preset = Preset { paper: c.paper, title, first: 0, count: 10 };
        let name = preset_file_name(&preset);
        let path = dir.join("Formulare").join(&name);
        std::fs::create_dir_all(path.parent().expect("a folder")).map_err(|e| e.to_string())?;
        std::fs::write(&path, build_preset(&preset).to_bytes()).map_err(|e| format!("{}: {e}", path.display()))?;
        forms.push(name);
    }
    // sheet templates
    let mut templates = Vec::new();
    for (title, kind) in TEMPLATES {
        let t = SheetTemplate { title: title.into(), kind: Some(kind), ..Default::default() };
        let path = dir.join("Vorlagen").join(format!("{title}.{}", kxkxp::template::EXTENSION));
        std::fs::create_dir_all(path.parent().expect("a folder")).map_err(|e| e.to_string())?;
        t.save(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        templates.push(title.to_string());
    }
    // list definitions
    let mut lists = Vec::new();
    for def in kxdocs::lists::presets().iter().filter(|d| LISTS.contains(&d.id.as_str())) {
        kxdocs::lists::save(&dir.join(kxdocs::lists::FOLDER), def)?;
        lists.push(def.id.clone());
    }
    crate::check::layers::start_company(dir, "iec-basis")?;
    // the profile, then the logo (which enters itself in the profile)
    let mut profile = CompanyProfile::default();
    for a in &mut profile.attributes {
        match a.label.as_str() {
            "Firma" => a.value = c.name.trim().to_string(),
            "Adresse" => a.value = c.address.trim().to_string(),
            _ => {}
        }
    }
    profile.logo_lines = vec![c.name.trim().to_string()];
    profile.form = Some(dir.join("Formulare").join(&forms[0]));
    super::super::company::save_profile(&profile, dir)?;
    if let Some(png) = &c.logo {
        super::super::company::set_logo(png, dir)?;
    }
    // the standard: version 1, with what the answers chose
    let mut standard = Standard { name: format!("Firmenstandard {}", c.name.trim()), tag_profile: c.letters.profile().id().into(), ..Default::default() };
    standard.values.insert("norm.conductor_colours".into(), serde_json::to_value(c.colours.rules()).map_err(|e| e.to_string())?);
    standard.files = files::tracked(dir);
    let after = CompanyData { dir: dir.to_path_buf(), standard: Some(standard.clone()), profile: CompanyProfile::load(dir), error: None };
    let before = CompanyData { dir: dir.to_path_buf(), standard: None, profile: None, error: None };
    let version = standard.save_logged(dir, 0, "Firma eingerichtet", &kxmodel::form::today(), c.manager.trim(), changes::between(&before, &after)).map_err(|e| e.to_string())?;
    Ok(Created { dir: dir.display().to_string(), version, forms, templates, lists })
}
