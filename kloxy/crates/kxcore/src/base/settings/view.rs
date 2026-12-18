//! Looking the settings up and handing them to the window as data.

use super::catalog::ALL;
use super::cx::Cx;
use super::def::{Kind, Level, Meta, Scope};
use super::resolver::Origin;
use super::setting::Def;
use serde::Serialize;
use serde_json::Value;

/// The setting with this key.
pub fn find(key: &str) -> Option<&'static dyn Def> {
    super::host::registered().find(|d| d.meta().key == key)
}

/// The settings the window shows. With a level only that one: the simple mode shows `Basis` and nothing else.
pub fn definitions(level: Option<Level>) -> Vec<&'static dyn Def> {
    super::host::registered().filter(|d| d.meta().shown && level.is_none_or(|l| d.meta().level == l)).collect()
}

/// Search over everything, whatever the level: label, synonyms, key and help.
pub fn search(query: &str) -> Vec<&'static dyn Def> {
    super::host::registered().filter(|d| d.meta().shown && d.meta().matches(query)).collect()
}

/// A setting with its value, for the window.
#[derive(Serialize)]
pub struct SettingView {
    #[serde(flatten)]
    pub meta: &'static Meta,
    /// the page as the tree of the window names it, and its place there (the group comes with `meta.section`)
    pub area_label: &'static str,
    pub area_rank: u8,
    /// a folder setting: the folder that applies when the value is empty, and whether the chosen folder is missing
    pub effective: Option<String>,
    pub missing: bool,
    pub kind: &'static Kind,
    pub default: Value,
    /// what applies, and where it comes from
    pub value: Value,
    pub origin: Origin,
    pub profile: Option<String>,
    pub locked: bool,
    /// what the company layer holds on its own now; none: it leaves the value to the program
    pub company: Option<Value>,
    /// what the company layer holds for the open project: the version of the standard it follows, else the same as `company`
    pub followed: Option<Value>,
    /// what the project layer holds on its own
    pub project: Option<Value>,
}

/// The settings as the window shows them in the layers of `cx`. `level` limits to one level, `query` searches over all.
pub fn view(cx: &Cx, level: Option<Level>, query: &str) -> Vec<SettingView> {
    let defs = if query.trim().is_empty() { definitions(level) } else { search(query) };
    let folders = super::resolved();
    let live = Cx::over(cx.live().clone());
    defs.into_iter()
        .map(|d| {
            let r = d.resolve_json(cx);
            let is_folder = matches!(d.kind(), Kind::Path { folder: true });
            let missing = is_folder && r.value.as_str().is_some_and(|v| folders.missing.iter().any(|m| m == v));
            SettingView {
                meta: d.meta(),
                area_label: d.meta().area.label(),
                area_rank: d.meta().area.rank(),
                effective: is_folder.then(|| folders.folder_of(d.meta().key).map(str::to_string)).flatten(),
                missing,
                kind: d.kind(),
                default: d.default_json(),
                value: r.value,
                origin: r.origin,
                profile: matches!(r.origin, Origin::ClientProfile | Origin::StandardProfile).then(|| super::profiles::layer(cx, d.meta().key, false).map(|(_, _, name)| name)).flatten(),
                locked: r.locked,
                company: d.has_scope(Scope::Company).then(|| d.layer_json(Scope::Company, &live)).flatten(),
                followed: d.has_scope(Scope::Company).then(|| d.layer_json(Scope::Company, cx)).flatten(),
                project: d.has_scope(Scope::Project).then(|| d.layer_json(Scope::Project, cx)).flatten(),
            }
        })
        .collect()
}

/// The values of the user's layer shaped like the settings file (`{"sheet": {"grid": 5}}`): what the window reads.
pub fn user_values() -> Value {
    let s = super::current();
    let mut root = serde_json::Map::new();
    root.insert("format".into(), super::FORMAT.into());
    for d in ALL.iter().filter(|d| d.has_scope(Scope::User)) {
        let (group, field) = d.meta().key.split_once('.').expect("settings of the user are group.field");
        if let Some(v) = d.user_json(&s) {
            root.entry(group).or_insert_with(|| Value::Object(Default::default())).as_object_mut().expect("object").insert(field.into(), v);
        }
    }
    Value::Object(root)
}
