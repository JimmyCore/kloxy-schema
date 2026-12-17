//! What a setting is resolved against: the company folder and, when there is one, the open document.

use crate::workspace::{Document, Workspace};
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::Standard;
use serde_json::Value;
use std::cell::OnceCell;
use std::path::{Path, PathBuf};

/// The company layer as the files hold it.
#[derive(Clone)]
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

    /// The company layer of a pin: what the standard was when a project took it over, not what the folder holds now.
    pub(super) fn pinned(pin: super::admin::Pin) -> CompanyData {
        CompanyData { dir: crate::docs::projdata::company_dir(), standard: Some(pin.standard), profile: pin.profile, error: None }
    }

    /// Does the company fix the setting for its projects?
    pub fn locks(&self, key: &str) -> bool {
        self.standard.as_ref().is_some_and(|s| s.locks.contains(key))
    }
}

/// The layers a setting is read through. The company files are read once, when a setting first needs them.
pub struct Cx<'a> {
    pub(super) doc: Option<&'a Document>,
    /// the standard the project follows, when it follows a version
    pinned: OnceCell<Option<CompanyData>>,
    /// the company folder as it is now
    live: OnceCell<CompanyData>,
}

impl<'a> Cx<'a> {
    /// Without a project: the program, the user and the company.
    pub fn program() -> Cx<'static> {
        Cx { doc: None, pinned: OnceCell::new(), live: OnceCell::new() }
    }

    /// With the project of an open document. A project that follows a version of the company standard resolves against it.
    pub fn of(doc: &'a Document) -> Cx<'a> {
        Cx { doc: Some(doc), pinned: OnceCell::new(), live: OnceCell::new() }
    }

    /// Over company files that are not the folder's: what a version of the standard held, to compare it with another.
    pub(super) fn over(company: CompanyData) -> Cx<'static> {
        Cx { doc: None, pinned: OnceCell::new(), live: OnceCell::from(company) }
    }

    /// The company layer the values resolve against.
    pub fn company(&self) -> &CompanyData {
        self.pinned.get_or_init(|| self.doc.and_then(|d| d.standard_pin()).map(CompanyData::pinned)).as_ref().unwrap_or_else(|| self.live())
    }

    /// The company folder as it is now, whatever version a project follows: what the company's own window edits.
    pub fn live(&self) -> &CompanyData {
        self.live.get_or_init(|| CompanyData::load(&crate::docs::projdata::company_dir()))
    }
}

impl Document {
    /// The value of a setting of the project's own record, on either store.
    pub fn project_setting(&self, key: &str) -> Option<Value> {
        self.kloxy.as_ref().and_then(|k| k.settings().get(key).cloned())
    }

    /// Does the open document have a record to keep project settings in?
    pub fn keeps_settings(&self) -> bool {
        self.kloxy.is_some()
    }

    /// Sets a value of the project's own record, or takes it away; returns whether that changed anything. Outside the undo
    /// steps (a setting is no drawing); the project counts as changed until it is saved.
    pub fn put_project_setting(&mut self, key: &str, value: Option<Value>) -> Result<bool, String> {
        if !self.keeps_settings() {
            return Err("Einstellungen des Projekts gibt es nur in einem geöffneten Projekt.".into());
        }
        let changed = self.kloxy.as_mut().map(|k| k.set_setting(key, value)).unwrap_or(false);
        if changed {
            self.kloxy_changed();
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
