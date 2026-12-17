//! A project and the company standard: which version it follows, what the folder has newer, and taking it over.
//!
//! The project holds a pin of the standard (`pin.rs`). When the folder has a newer version the project says so with the
//! differences, setting by setting and file by file, and its owner takes the version over as one undo step, or keeps the old one.

use super::super::cx::{CompanyData, Cx};
use super::super::def::{Scope, Touch};
use super::super::effect::{EffectPreview, Existing};
use super::super::view::find;
use super::{changes, files, Pin, PIN_KEY};
use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::{Workspace, PROPOSAL_OPEN};
use kxsdk::api::standard::drawing::{ChangeKind, Standard};
use serde::Serialize;
use serde_json::Value;

/// Which version of the company standard the open project follows and what the folder has.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct StandardStatus {
    /// a project that can follow a version is open
    pub project: bool,
    /// the company folder has a standard
    pub exists: bool,
    /// the version in the folder
    pub version: u32,
    /// the version the project follows; none: it follows none and reads the folder
    pub followed: Option<u32>,
    /// the newest version the project chose not to follow
    pub declined: Option<u32>,
    /// the folder has a newer version than the project follows
    pub newer: bool,
    /// newer, and the person has not declined it
    pub offered: bool,
    /// one line for the notice; empty when there is nothing to say
    pub text: String,
    /// why the standard could not be read
    pub error: Option<String>,
}

/// One thing that differs between the version a project follows and the folder.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Difference {
    /// the key of the setting, or the path of the file
    pub key: String,
    pub label: String,
    /// the area of the window it is in; for a file its kind
    pub area: String,
    pub kind: ChangeKind,
    pub old: Option<Value>,
    pub new: Option<Value>,
    /// the project's own value of the setting
    pub project: Option<Value>,
    /// the project has its own value and keeps it
    pub overridden: bool,
    /// the company fixed the value now, so the project's own value no longer counts
    pub masked: bool,
    /// what taking the version over does to the sheets that exist, for a setting that touches them
    pub touches: Option<Touch>,
    pub effect: Option<EffectPreview>,
}

/// What taking the folder's version over changes in the open project.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct StandardDiff {
    pub status: StandardStatus,
    pub items: Vec<Difference>,
}

fn text_of(version: u32, followed: Option<u32>) -> String {
    match followed {
        Some(f) if f < version => format!("Firmenstandard {version} verfügbar (Projekt folgt {f})"),
        Some(_) => String::new(),
        None => format!("Firmenstandard {version}, das Projekt folgt keiner Version"),
    }
}

impl Workspace {
    /// The standard the open project follows and the newest the folder has. Files someone changed outside the program are
    /// noted as a version first (when the folder allows writing).
    pub fn standard_status(&self) -> StandardStatus {
        if self.doc.kloxy.is_none() {
            return StandardStatus::default();
        }
        let dir = crate::docs::projdata::company_dir();
        let _ = files::sync(&dir);
        let standard = match Standard::try_load(&dir) {
            Ok(s) => s,
            Err(e) => return StandardStatus { project: true, error: Some(format!("Der Firmenstandard ist nicht lesbar: {e}")), ..Default::default() },
        };
        let version = standard.as_ref().map_or(0, |s| s.version);
        let pin = self.doc.standard_pin();
        let followed = pin.as_ref().map(|p| p.version);
        let newer = followed.is_some_and(|f| f < version);
        let declined = pin.as_ref().map(|p| p.declined).filter(|d| *d > 0);
        let text = if standard.is_some() { text_of(version, followed) } else { String::new() };
        StandardStatus { project: true, exists: standard.is_some(), version, followed, declined, newer, offered: newer && declined != Some(version), text, error: None }
    }

    /// What differs between the version the project follows and the folder, with what the project holds of its own.
    /// Nothing is changed.
    pub fn standard_diff(&mut self) -> Result<StandardDiff, String> {
        let status = self.standard_status();
        if let Some(e) = status.error.clone() {
            return Err(e);
        }
        let dir = crate::docs::projdata::company_dir();
        let live = CompanyData::load(&dir);
        let Some(pin) = self.doc.standard_pin().filter(|_| status.project) else { return Ok(StandardDiff { status, items: vec![] }) };
        let old = CompanyData { dir: dir.clone(), standard: Some(pin.standard.clone()), profile: pin.profile.clone(), error: None };
        let mut changes = changes::between(&old, &live);
        changes.extend(files::between(&pin.files, &files::tracked(&dir)));
        let (old_cx, project_cx) = (Cx::over(old), Cx::of(&self.doc));
        let mut items = Vec::new();
        for c in changes {
            let Some(d) = find(&c.key).filter(|_| c.kind != ChangeKind::File) else {
                let (label, area) = if c.kind == ChangeKind::File { (c.key.clone(), "Dateien".to_string()) } else { (c.key.clone(), "Weitere".to_string()) };
                items.push(Difference { key: c.key, label, area, kind: c.kind, old: c.old, new: c.new, project: None, overridden: false, masked: false, touches: None, effect: None });
                continue;
            };
            let project = d.has_scope(Scope::Project).then(|| d.layer_json(Scope::Project, &project_cx)).flatten();
            let was = d.layer_json(Scope::Company, &old_cx).unwrap_or_else(|| d.default_json());
            let chosen = project.as_ref().is_some_and(|p| d.project_value_is_chosen() || *p != was);
            let masked = c.kind == ChangeKind::Lock && c.new == Some(Value::Bool(true)) && project.as_ref().is_some_and(|p| Some(p) != c.new.as_ref());
            items.push(Difference {
                key: c.key,
                label: d.meta().label.to_string(),
                area: d.meta().area.label().to_string(),
                kind: c.kind,
                old: c.old,
                new: c.new,
                project,
                overridden: chosen && c.kind == ChangeKind::Value,
                masked: chosen && masked,
                touches: d.meta().touches,
                effect: None,
            });
        }
        for i in &mut items {
            if i.kind == ChangeKind::Value && !i.overridden && i.touches.is_some() {
                // the project follows the company on a value that changes its sheets: say what it would do
                let value = i.new.clone().or_else(|| find(&i.key).map(|d| d.default_json()));
                i.effect = self.setting_effect(&i.key, value).ok().flatten().filter(|e| e.count > 0);
            }
        }
        Ok(StandardDiff { status, items })
    }

    /// The first page of the project, for the step that records the version.
    fn first_page(&self) -> Result<i64, String> {
        self.doc.page_nums().first().copied().ok_or_else(|| "Kein Schema geöffnet.".to_string())
    }

    fn standard_guard(&self) -> Result<(), String> {
        if self.doc.kloxy.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.doc.proposal.is_open() {
            return Err(PROPOSAL_OPEN.into());
        }
        if crate::docs::projdata::ai_origin() {
            return Err("Die KI nimmt keinen Firmenstandard für ein Projekt an; das entscheidet die Person.".into());
        }
        Ok(())
    }

    /// The project takes over the version the folder has now, as one undo step. A setting that touches the sheets (the
    /// letter profile) follows with `Follow`, with `Keep` only what is made from now on does. Without a version so far this
    /// fixes the project to the one in the folder.
    pub fn standard_update(&mut self, existing: Existing) -> CommandOut {
        if let Err(e) = self.standard_guard() {
            return no(self, e);
        }
        let diff = match self.standard_diff() {
            Ok(d) => d,
            Err(e) => return no(self, e),
        };
        if !diff.status.exists {
            return no(self, "In der Firma gibt es noch keinen Standard, dem das Projekt folgen könnte.");
        }
        if diff.status.followed == Some(diff.status.version) && diff.items.is_empty() {
            return out(self, true, "Das Projekt folgt schon dem neuesten Firmenstandard.", vec![]);
        }
        let dir = crate::docs::projdata::company_dir();
        let pin = Pin::of(&CompanyData::load(&dir), files::tracked(&dir));
        let letters =
            diff.items.iter().find(|i| i.touches == Some(Touch::Letters) && i.kind == ChangeKind::Value && !i.overridden).and_then(|i| i.new.as_ref().and_then(Value::as_str).map(str::to_string));
        let page = match self.first_page() {
            Ok(p) => p,
            Err(e) => return no(self, e),
        };
        let version = pin.version;
        let json = pin.to_json();
        let done = self.doc.edit_kloxy(page, false, |k| {
            let mut renamed = 0;
            if let Some(id) = &letters {
                let profile = kxmodel::designation::Profile::from_id(id);
                if existing == Existing::Follow {
                    renamed = kxsdk::api::plant::designation::apply_profile(k, profile, false)?;
                }
                k.set_tag_profile(profile.id());
            }
            k.set_setting(PIN_KEY, Some(json));
            Ok(renamed)
        });
        match done {
            Ok(e) => {
                self.doc.refresh_numbering();
                self.doc.touch_all();
                let more = if e.value > 0 { format!(", {} Kennzeichen umbenannt", e.value) } else { String::new() };
                let changed = self.doc.page_nums();
                out(self, true, format!("Firmenstandard {version} übernommen{more}. Rückgängig mit Strg+Z."), changed)
            }
            Err(e) => no(self, format!("Der Firmenstandard liess sich nicht übernehmen: {e}")),
        }
    }

    /// The project keeps the version it follows and is not offered the version in the folder again; a newer one is.
    pub fn standard_decline(&mut self) -> CommandOut {
        if let Err(e) = self.standard_guard() {
            return no(self, e);
        }
        let status = self.standard_status();
        let Some(mut pin) = self.doc.standard_pin().filter(|_| status.newer) else { return no(self, "Es gibt keinen neueren Firmenstandard, den das Projekt ablehnen könnte.") };
        pin.declined = status.version;
        let page = match self.first_page() {
            Ok(p) => p,
            Err(e) => return no(self, e),
        };
        let json = pin.to_json();
        match self.doc.edit_kloxy(page, false, |k| Ok(k.set_setting(PIN_KEY, Some(json)))) {
            Ok(_) => out(self, true, format!("Das Projekt bleibt bei Firmenstandard {}.", pin.version), vec![]),
            Err(e) => no(self, e.to_string()),
        }
    }

    /// The sentence the project says when it opens and the folder has a newer version it was not asked about.
    pub fn standard_notice(&self) -> String {
        let s = self.standard_status();
        if s.offered {
            s.text
        } else {
            String::new()
        }
    }
}
