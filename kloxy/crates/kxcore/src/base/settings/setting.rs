//! A typed setting: its definition and where each layer keeps its value.
//!
//! The layers keep their values in the files they always had (the settings file of the user, the standard and the
//! profile of the company, the project file); a setting names the field it lives in. A setting without a field of its own
//! is kept by key in the `values` of the standard (company) or the `settings` of the project file (project).

use super::company::edit_company;
use super::cx::Cx;
use super::def::{Kind, Meta, Scope};
use super::resolver::{resolve, CompanyValue, Origin, ResolvedValue};
use super::Settings;
use crate::workspace::{Document, Workspace};
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::Standard;
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::path::Path;

/// What a setting may hold: it is written to the files as JSON.
pub trait Val: Clone + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static {}
impl<T: Clone + PartialEq + Serialize + DeserializeOwned + Send + Sync + 'static> Val for T {}

fn to_json<T: Serialize>(v: &T) -> Value {
    serde_json::to_value(v).unwrap_or(Value::Null)
}

fn from_json<T: DeserializeOwned>(v: &Value) -> Option<T> {
    serde_json::from_value(v.clone()).ok()
}

/// The field of the user's settings file.
pub struct UserField<T: 'static> {
    pub get: fn(&Settings) -> T,
    pub set: fn(&mut Settings, T),
}

/// Where the company layer keeps a value.
pub enum CompanyField<T: 'static> {
    /// a field of the company standard; `None` while the standard does not say
    Standard { get: fn(&Standard) -> Option<T>, set: fn(&mut Standard, Option<T>) },
    /// a field of the company profile
    Profile { get: fn(&CompanyProfile) -> Option<T>, set: fn(&mut CompanyProfile, Option<T>) },
    /// by key in the `values` of the standard
    Own,
}

/// Where the project layer keeps a value.
pub enum ProjectField<T: 'static> {
    /// by key in the project's own settings record
    Own,
    /// a value the project keeps elsewhere, with its own way to change it
    Doc { get: fn(&Document) -> Option<T>, set: fn(&mut Workspace, Option<T>) -> Result<String, String> },
}

pub struct Setting<T: 'static> {
    pub meta: Meta,
    pub kind: Kind,
    pub default: fn() -> T,
    pub user: Option<UserField<T>>,
    pub company: Option<CompanyField<T>>,
    pub project: Option<ProjectField<T>>,
}

impl<T: Val> Setting<T> {
    pub fn default_value(&self) -> T {
        (self.default)()
    }

    /// The value and where it comes from.
    pub fn resolve(&self, cx: &Cx) -> ResolvedValue<T> {
        let default = self.default_value();
        if let Some(u) = &self.user {
            let value = super::with(|s| (u.get)(s));
            let origin = if value == default { Origin::Default } else { Origin::User };
            return ResolvedValue { value, origin, locked: false };
        }
        let company = self.company_layer(cx);
        let project = self.project_layer(cx);
        let locked = company.as_ref().is_some_and(|c| c.locked);
        let confirmed = locked && company.as_ref().is_some_and(|c| super::profiles::confirmed(cx, self.meta.key, &to_json(&c.value)));
        if !locked || confirmed {
            if let Some((origin, json, _)) = super::profiles::layer(cx, self.meta.key, company.is_some()) {
                if let Some(value) = from_json::<T>(&json) {
                    if confirmed || project.is_none() || (self.meta.key == "standard.tag_profile" && project.as_ref() == Some(&value)) {
                        return ResolvedValue { value, origin, locked };
                    }
                }
            }
        }
        resolve(default, company, project)
    }

    /// The value without a project.
    pub fn value(&self) -> T {
        self.resolve(&Cx::program()).value
    }

    /// The value for the project of `doc`.
    pub fn value_in(&self, doc: &Document) -> T {
        self.resolve(&Cx::of(doc)).value
    }

    fn company_layer(&self, cx: &Cx) -> Option<CompanyValue<T>> {
        let field = self.company.as_ref()?;
        let data = cx.company();
        let locked = self.meta.lockable && data.locks(self.meta.key);
        let value = match field {
            CompanyField::Standard { get, .. } => data.standard.as_ref().and_then(get),
            CompanyField::Profile { get, .. } => data.profile.as_ref().and_then(get),
            CompanyField::Own => data.standard.as_ref().and_then(|s| s.values.get(self.meta.key)).and_then(from_json),
        };
        match value {
            Some(value) => Some(CompanyValue { value, locked }),
            None if locked => Some(CompanyValue { value: self.default_value(), locked }),
            None => None,
        }
    }

    fn project_layer(&self, cx: &Cx) -> Option<T> {
        let doc = cx.doc?;
        match self.project.as_ref()? {
            ProjectField::Own => doc.project_setting(self.meta.key).as_ref().and_then(from_json),
            ProjectField::Doc { get, .. } => get(doc),
        }
    }

    /// Checks a value against the kind of the setting.
    pub fn checked(&self, v: T) -> Result<T, String> {
        let json = self.kind.check(self.meta.label, &to_json(&v))?;
        from_json(&json).ok_or_else(|| format!("{}: Wert nicht passend.", self.meta.label))
    }

    /// Sets the value of the user's layer and saves the file.
    pub fn set(&self, v: T) -> Result<(), String> {
        self.write_user(v, true)
    }

    /// [`Setting::set`] for what the program keeps by itself while working: the folders of the settings do not apply
    /// again, so a thread's own company folder stays.
    pub fn record(&self, v: T) -> Result<(), String> {
        self.write_user(v, false)
    }

    fn write_user(&self, v: T, folders: bool) -> Result<(), String> {
        let u = self.user.as_ref().ok_or_else(|| format!("{} gehört nicht zu den Einstellungen des Benutzers.", self.meta.label))?;
        let v = self.checked(v)?;
        super::mutate(|s| (u.set)(s, v), folders).map(|_| ())
    }

    /// Sets the value of the company layer, or takes it away (`None`: the program's default applies). Writes a new version of
    /// the standard with `note`.
    pub fn set_company(&self, dir: &Path, v: Option<T>, note: &str) -> Result<(), String> {
        let field = self.company.as_ref().ok_or_else(|| format!("{} gehört nicht zu den Einstellungen der Firma.", self.meta.label))?;
        let v = v.map(|v| self.checked(v)).transpose()?;
        edit_company(dir, note, |std, profile| {
            match field {
                CompanyField::Standard { set, .. } => set(std, v),
                CompanyField::Profile { set, .. } => set(profile, v),
                CompanyField::Own => match &v {
                    Some(v) => drop(std.values.insert(self.meta.key.to_string(), to_json(v))),
                    None => drop(std.values.remove(self.meta.key)),
                },
            }
            Ok(())
        })
    }
}

/// A setting without its type: what the window, the search, the command line and the AI work with.
pub trait Def: Sync {
    fn meta(&self) -> &Meta;
    fn kind(&self) -> &Kind;
    fn default_json(&self) -> Value;
    fn validate_value(&self, v: &Value) -> Result<Value, String>;
    fn resolve_json(&self, cx: &Cx) -> ResolvedValue<Value>;
    /// What one layer holds on its own, `None` when it leaves the value to the level above.
    fn layer_json(&self, scope: Scope, cx: &Cx) -> Option<Value>;
    /// Brings the value in a settings struct into what the kind allows.
    fn clean_user(&self, s: &mut Settings);
    /// The value of a settings struct.
    fn user_json(&self, s: &Settings) -> Option<Value>;
    /// Sets the value in a settings struct after checking it.
    fn set_user_json(&self, s: &mut Settings, v: &Value) -> Result<(), String>;
    fn set_company_json(&self, dir: &Path, v: Option<&Value>, note: &str) -> Result<(), String>;
    fn set_project_json(&self, w: &mut Workspace, v: Option<&Value>) -> Result<String, String>;
    /// Locks or unlocks the value for the company's projects.
    fn lock_company(&self, dir: &Path, on: bool, note: &str) -> Result<(), String>;
    /// The project keeps its own value in its settings record, so a value there is one the project chose; else the project
    /// shows a value it holds anyway (the letter profile) and only a different one is its own.
    fn project_value_is_chosen(&self) -> bool;
    fn parse_text(&self, input: &str) -> Result<Value, String> {
        self.kind().parse_text(self.meta().label, input)
    }
    fn has_scope(&self, scope: Scope) -> bool {
        self.meta().scopes.contains(&scope)
    }
}

impl<T: Val> Def for Setting<T> {
    fn validate_value(&self, v: &Value) -> Result<Value, String> {
        let clean = self.kind.check(self.meta.label, v)?;
        let typed = from_json::<T>(&clean).ok_or_else(|| format!("{}: Wert nicht passend.", self.meta.label))?;
        Ok(to_json(&typed))
    }
    fn meta(&self) -> &Meta {
        &self.meta
    }

    fn kind(&self) -> &Kind {
        &self.kind
    }

    fn default_json(&self) -> Value {
        to_json(&self.default_value())
    }

    fn resolve_json(&self, cx: &Cx) -> ResolvedValue<Value> {
        let r = self.resolve(cx);
        ResolvedValue { value: to_json(&r.value), origin: r.origin, locked: r.locked }
    }

    fn layer_json(&self, scope: Scope, cx: &Cx) -> Option<Value> {
        match scope {
            Scope::User => self.user.as_ref().map(|u| to_json(&super::with(|s| (u.get)(s)))),
            Scope::Company => self.company_layer(cx).map(|c| to_json(&c.value)),
            Scope::Project => self.project_layer(cx).map(|v| to_json(&v)),
        }
    }

    fn clean_user(&self, s: &mut Settings) {
        let Some(u) = &self.user else { return };
        let now = (u.get)(s);
        let clean = self.kind.clean(&to_json(&now)).and_then(|v| from_json::<T>(&v)).unwrap_or_else(|| self.default_value());
        if clean != now {
            (u.set)(s, clean);
        }
    }

    fn user_json(&self, s: &Settings) -> Option<Value> {
        self.user.as_ref().map(|u| to_json(&(u.get)(s)))
    }

    fn set_user_json(&self, s: &mut Settings, v: &Value) -> Result<(), String> {
        let u = self.user.as_ref().ok_or_else(|| format!("{} gehört nicht zu den Einstellungen des Benutzers.", self.meta.label))?;
        let v = self.kind.check(self.meta.label, v)?;
        let v = from_json::<T>(&v).ok_or_else(|| format!("{}: Wert nicht passend.", self.meta.label))?;
        (u.set)(s, v);
        Ok(())
    }

    fn set_company_json(&self, dir: &Path, v: Option<&Value>, note: &str) -> Result<(), String> {
        let v = v.map(|v| self.kind.check(self.meta.label, v).and_then(|v| from_json::<T>(&v).ok_or_else(|| format!("{}: Wert nicht passend.", self.meta.label)))).transpose()?;
        self.set_company(dir, v, note)
    }

    fn set_project_json(&self, w: &mut Workspace, v: Option<&Value>) -> Result<String, String> {
        let field = self.project.as_ref().ok_or_else(|| format!("{} gehört nicht zu den Einstellungen des Projekts.", self.meta.label))?;
        let v = v.map(|v| self.kind.check(self.meta.label, v).and_then(|v| from_json::<T>(&v).ok_or_else(|| format!("{}: Wert nicht passend.", self.meta.label)))).transpose()?;
        match field {
            ProjectField::Own => {
                let changed = w.doc.put_project_setting(self.meta.key, v.as_ref().map(to_json))?;
                Ok(if changed { format!("{} im Projekt gesetzt.", self.meta.label) } else { format!("{} ist schon so eingestellt.", self.meta.label) })
            }
            ProjectField::Doc { set, .. } => set(w, v),
        }
    }

    fn project_value_is_chosen(&self) -> bool {
        matches!(self.project, Some(ProjectField::Own))
    }

    fn lock_company(&self, dir: &Path, on: bool, note: &str) -> Result<(), String> {
        if !self.meta.lockable || self.company.is_none() {
            return Err(format!("{} lässt sich nicht für die Projekte festlegen.", self.meta.label));
        }
        edit_company(dir, note, |std, _| {
            if on {
                std.locks.insert(self.meta.key.to_string());
            } else {
                std.locks.remove(self.meta.key);
            }
            Ok(())
        })
    }
}
