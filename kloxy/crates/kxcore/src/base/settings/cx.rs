//! What a setting is resolved against: the company folder and, when there is one, the open document.

use crate::workspace::{Document, Workspace};
use kxsdk::standard::company::CompanyProfile;
use kxsdk::standard::drawing::Standard;
use serde_json::Value;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// The company layer as the files hold it.
pub struct CompanyData {
    pub dir: PathBuf,
    pub standard: Option<Standard>,
    pub profile: Option<CompanyProfile>,
    /// why the standard cannot be read; its locks then cannot be known
    pub error: Option<String>,
}

impl CompanyData {
    pub fn load(dir: &Path) -> CompanyData {
        let (standard, error) = match Standard::try_load(dir) {
            Ok(s) => (s, None),
            Err(e) => (None, Some(format!("Der Firmenstandard ist nicht lesbar: {e}"))),
        };
        CompanyData { dir: dir.to_path_buf(), standard, profile: CompanyProfile::load(dir), error }
    }

    /// Does the company fix the setting for its projects?
    pub fn locks(&self, key: &str) -> bool {
        self.standard.as_ref().is_some_and(|s| s.locks.contains(key))
    }
}

/// The layers a setting is read through. The company files are read once, when a setting first needs them.
pub struct Cx<'a> {
    pub(super) doc: Option<&'a Document>,
    company: OnceCell<CompanyData>,
}

impl<'a> Cx<'a> {
    /// Without a project: the program, the user and the company.
    pub fn program() -> Cx<'static> {
        Cx { doc: None, company: OnceCell::new() }
    }

    /// With the project of an open document.
    pub fn of(doc: &'a Document) -> Cx<'a> {
        Cx { doc: Some(doc), company: OnceCell::new() }
    }

    pub fn company(&self) -> &CompanyData {
        self.company.get_or_init(|| CompanyData::load(&crate::docs::projdata::company_dir()))
    }
}

impl Document {
    /// The value of a setting of the project's own record, on either store.
    pub fn project_setting(&self, key: &str) -> Option<Value> {
        match (&self.session, &self.kloxy) {
            (None, Some(k)) => k.settings().get(key).cloned(),
            _ => self.kp.as_ref().and_then(|kp| kp.settings.get(key).cloned()),
        }
    }

    /// Does the open document have a record to keep project settings in?
    pub fn keeps_settings(&self) -> bool {
        self.kloxy.is_some() && self.session.is_none() || self.session.as_ref().is_some_and(|s| s.project().is_some())
    }

    /// Sets a value of the project's own record, or takes it away; returns whether that changed anything. Outside the undo
    /// steps (a setting is no drawing); the project counts as changed until it is saved.
    pub fn put_project_setting(&mut self, key: &str, value: Option<Value>) -> Result<bool, String> {
        if !self.keeps_settings() {
            return Err("Einstellungen des Projekts gibt es nur in einem geöffneten Projekt.".into());
        }
        if self.session.is_none() {
            let changed = self.kloxy.as_mut().map(|k| k.set_setting(key, value)).unwrap_or(false);
            if changed {
                self.kloxy_changed();
            }
            return Ok(changed);
        }
        let Some(kp) = self.ensure_kp() else { return Err("Das Projekt hat keine Projektdatei.".into()) };
        let changed = match value {
            Some(v) => kp.settings.insert(key.to_string(), v.clone()) != Some(v),
            None => kp.settings.remove(key).is_some(),
        };
        if changed {
            crate::docs::projdata::sidecar_changed(self);
        }
        Ok(changed)
    }
}

impl Workspace {
    /// The settings resolve against this workspace's open document.
    pub fn settings_cx(&self) -> Cx<'_> {
        Cx::of(&self.doc)
    }
}
