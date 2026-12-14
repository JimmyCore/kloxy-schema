//! Company profile (branding): company texts, logo, standard form and
//! company macros – the same in every schema.
//!
//! Stored as `kloxy-firma.json` in a company folder (can be a network
//! share used by the whole team); macros are `.ewd` files in `Makros/`.
//! Everything reaches the schema with EWF's own means (logo drawing
//! in main.ewm, project header / free form fields, ordinary objects).

use crate::project::sidecar::{apply_attributes, Attribute, Target};
use kxewf::session::{canonical_png, Logo, Session, TextLogo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = crate::files::COMPANY_FILE;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CompanyProfile {
    pub version: u32,
    pub attributes: Vec<Attribute>,
    /// text logo, one line per entry (empty = keep the schema's logo)
    pub logo_lines: Vec<String>,
    pub logo_size: f64,
    pub logo_bold: bool,
    /// picture logo (PNG file name in the company folder); preferred over the text logo
    pub logo_image: Option<String>,
    /// standard form for new pages
    pub form: Option<PathBuf>,
    /// apply automatically when saving a schema
    pub auto_apply: bool,
    /// label templates (`None`: the starter templates of [`crate::symbols::labels::starter_templates`])
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<Vec<crate::symbols::labels::LabelTemplate>>,
    /// templates of the text groups at principle symbols (`None`: [`crate::principle::label::starter_templates`])
    #[serde(skip_serializing_if = "Option::is_none")]
    pub princ_templates: Option<Vec<crate::principle::label::PrincipleTemplate>>,
    /// the form and the document kind class of each type of sheet; a type not listed takes `form` and its usual class
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sheet_types: Vec<SheetTypeRule>,
}

/// The form and the document kind class (IEC 61355) a type of sheet takes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SheetTypeRule {
    pub sheet: kxmodel::form::SheetType,
    /// `None`: the standard form
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub form: Option<PathBuf>,
    /// empty: the usual class of the type
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub dcc: String,
}

impl Default for CompanyProfile {
    fn default() -> Self {
        CompanyProfile {
            version: 1,
            attributes: vec![
                Attribute { label: "Firma".into(), value: String::new(), target: Target::None },
                Attribute { label: "Adresse".into(), value: String::new(), target: Target::None },
                Attribute { label: "Telefon".into(), value: String::new(), target: Target::None },
                Attribute { label: "Web".into(), value: String::new(), target: Target::None },
            ],
            logo_lines: Vec::new(),
            logo_size: 24.0,
            logo_bold: true,
            logo_image: None,
            form: None,
            auto_apply: false,
            labels: None,
            princ_templates: None,
            sheet_types: Vec::new(),
        }
    }
}

impl CompanyProfile {
    /// The form a new sheet of type `sheet` takes: its own, else the standard form; `None` when neither is set.
    pub fn form_for(&self, sheet: kxmodel::form::SheetType) -> Option<&PathBuf> {
        self.sheet_types.iter().find(|r| r.sheet == sheet).and_then(|r| r.form.as_ref()).or(self.form.as_ref())
    }

    /// The document kind class of a sheet of type `sheet`: the company's, else the usual one.
    pub fn dcc_for(&self, sheet: kxmodel::form::SheetType) -> String {
        self.sheet_types.iter().find(|r| r.sheet == sheet).map(|r| r.dcc.trim()).filter(|d| !d.is_empty()).unwrap_or(sheet.usual_dcc()).to_string()
    }

    pub fn load(dir: &Path) -> Option<CompanyProfile> {
        let text = std::fs::read_to_string(crate::files::company_file(dir)).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let d = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, d)?;
        std::fs::rename(tmp, dir.join(FILE))
    }

    /// The logo the profile asks for: the picture when it has one (read from `dir`), else its text; `None` when it asks
    /// for neither.
    pub fn logo(&self, dir: &Path) -> std::io::Result<Option<Logo>> {
        if let Some(img) = &self.logo_image {
            return Ok(Some(Logo::Picture(canonical_png(&std::fs::read(dir.join(img))?)?)));
        }
        let lines: Vec<String> = self.logo_lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
        Ok((!lines.is_empty()).then_some(Logo::Text(TextLogo { lines, size: self.logo_size, bold: self.logo_bold })))
    }

    /// Writes logo and company texts into the schema. Returns changes.
    pub fn apply(&self, s: &mut Session, dir: &Path) -> std::io::Result<usize> {
        let mut n = apply_attributes(&self.attributes, s)?;
        if let Some(img) = &self.logo_image {
            let png = std::fs::read(dir.join(img))?;
            return Ok(n + s.set_image_logo(&png)?);
        }
        // no picture: where kloxy.ai placed one the text logo comes back, or no logo when the profile has none
        let removed = s.remove_image_logo()?;
        let had_picture = removed > 0;
        n += removed;
        let lines: Vec<String> = self.logo_lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
        if !lines.is_empty() {
            let logo = TextLogo { lines, size: self.logo_size, bold: self.logo_bold };
            if s.text_logo().as_ref() != Some(&logo) && s.set_text_logo(&logo) {
                n += 1;
            }
        } else if had_picture {
            n += s.clear_logo()?;
        }
        Ok(n)
    }
}

/// Default company folder: `%APPDATA%\kloxy\Firma`.
pub fn default_dir() -> PathBuf {
    crate::files::user_dir().unwrap_or_else(|| std::env::temp_dir().join(crate::files::USER_DIR)).join("Firma")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kxsdk-firma-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn default_profile_has_the_four_company_texts() {
        let p = CompanyProfile::default();
        assert_eq!(p.attributes.iter().map(|a| a.label.as_str()).collect::<Vec<_>>(), ["Firma", "Adresse", "Telefon", "Web"]);
        assert!(p.attributes.iter().all(|a| a.target == Target::None));
        assert!(p.logo_image.is_none() && p.form.is_none() && !p.auto_apply);
        assert_eq!((p.logo_size, p.logo_bold), (24.0, true));
    }

    #[test]
    fn save_creates_the_folder_and_loads_back() {
        let d = temp("roundtrip").join("tief").join("Firma");
        let mut p = CompanyProfile::default();
        p.attributes[0].value = "Muster AG".into();
        p.logo_lines = vec!["Muster".into(), "Haustechnik".into()];
        p.logo_image = Some("logo.png".into());
        p.form = Some(PathBuf::from("Formulare/A3.ewd"));
        p.auto_apply = true;
        p.save(&d).unwrap();
        assert!(d.join(FILE).exists());
        assert!(!d.join(format!("{FILE}.tmp~")).exists());
        assert_eq!(CompanyProfile::load(&d), Some(p));
        let _ = std::fs::remove_dir_all(d.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn missing_folder_or_file_gives_none() {
        let d = temp("none");
        assert!(CompanyProfile::load(&d).is_none());
        assert!(CompanyProfile::load(&d.join("gibt-es-nicht")).is_none());
        std::fs::write(d.join(FILE), "kein json").unwrap();
        assert!(CompanyProfile::load(&d).is_none());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn partial_files_fill_missing_fields_with_defaults() {
        let d = temp("partial");
        std::fs::write(d.join(FILE), r#"{"logo_lines":["Muster AG"]}"#).unwrap();
        let p = CompanyProfile::load(&d).unwrap();
        assert_eq!(p.logo_lines, vec!["Muster AG".to_string()]);
        assert_eq!(p.attributes.len(), 4, "default attributes");
        assert_eq!(p.logo_size, 24.0);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn default_dir_is_below_appdata() {
        let d = default_dir();
        assert!(d.ends_with("Firma"), "{d:?}");
    }

    #[test]
    fn applying_writes_texts_and_text_logo_once() {
        let (_b, mut s) = crate::testutil::open_sample("firma_apply");
        let dir = temp("apply");
        let mut p = CompanyProfile { logo_lines: vec!["Muster AG".into(), "Haustechnik".into()], ..Default::default() };
        p.attributes.push(Attribute { label: "Zusatz".into(), value: "Test GmbH".into(), target: Target::Header(2) });
        let n = p.apply(&mut s, &dir).unwrap();
        assert!(n >= 1, "logo and header text are new: {n}");
        let logo = s.text_logo().expect("text logo present");
        assert_eq!(logo.lines, vec!["Muster AG".to_string(), "Haustechnik".to_string()]);
        assert_eq!(s.project_header()[2], "Test GmbH");
        // applying the same profile again changes nothing
        assert_eq!(p.apply(&mut s, &dir).unwrap(), 0);
        // a picture that does not exist is an error, not a silent skip
        p.logo_image = Some("fehlt.png".into());
        assert!(p.apply(&mut s, &dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
