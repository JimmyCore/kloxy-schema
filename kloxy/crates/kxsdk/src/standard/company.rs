//! Company profile (branding): company texts, logo, standard form and
//! company macros – the same in every schema.
//!
//! Stored as `schemagpt-firma.json` (formerly `kloxy-firma.json`) in a company folder (can be a network
//! share used by the whole team); macros are `.ewd` files in `Makros/`.
//! Everything reaches the schema with EWF's own means (logo drawing
//! in main.ewm, project header / free form fields, ordinary objects).

use crate::project::sidecar::{apply_attributes, Attribute, Target};
use kxewf::session::{Session, TextLogo};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const FILE: &str = "schemagpt-firma.json";
/// file name before the rename (still read)
pub const OLD_FILE: &str = "kloxy-firma.json";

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
        }
    }
}

impl CompanyProfile {
    pub fn load(dir: &Path) -> Option<CompanyProfile> {
        let text = std::fs::read_to_string(dir.join(FILE)).or_else(|_| std::fs::read_to_string(dir.join(OLD_FILE))).ok()?;
        serde_json::from_str(&text).ok()
    }

    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let d = serde_json::to_string_pretty(self).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{FILE}.tmp~"));
        std::fs::write(&tmp, d)?;
        std::fs::rename(tmp, dir.join(FILE))
    }

    /// Writes logo and company texts into the schema. Returns changes.
    pub fn apply(&self, s: &mut Session, dir: &Path) -> std::io::Result<usize> {
        let mut n = apply_attributes(&self.attributes, s)?;
        if let Some(img) = &self.logo_image {
            let png = std::fs::read(dir.join(img))?;
            return Ok(n + s.set_image_logo(&png)?);
        }
        // no picture: put back the text logo where kloxy.ai placed a picture
        n += s.remove_image_logo()?;
        let lines: Vec<String> = self.logo_lines.iter().filter(|l| !l.trim().is_empty()).cloned().collect();
        if !lines.is_empty() {
            let logo = TextLogo { lines, size: self.logo_size, bold: self.logo_bold };
            if s.text_logo().as_ref() != Some(&logo) && s.set_text_logo(&logo) {
                n += 1;
            }
        }
        Ok(n)
    }
}

/// Default company folder: %APPDATA%\SchemaGPT\Firma (the former
/// %APPDATA%\kloxy\Firma is used while it exists and the new one does not).
pub fn default_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir);
    let new = base.join("SchemaGPT").join("Firma");
    let old = base.join("kloxy").join("Firma");
    if !new.exists() && old.exists() {
        old
    } else {
        new
    }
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
    fn the_file_of_the_former_name_is_still_read() {
        let d = temp("oldname");
        let mut p = CompanyProfile::default();
        p.attributes[1].value = "Bahnhofstrasse 1".into();
        std::fs::write(d.join(OLD_FILE), serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(CompanyProfile::load(&d), Some(p));
        // a file in the new place wins
        let mut q = CompanyProfile::default();
        q.attributes[1].value = "Neu".into();
        q.save(&d).unwrap();
        assert_eq!(CompanyProfile::load(&d).unwrap().attributes[1].value, "Neu");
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
