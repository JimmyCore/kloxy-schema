//! The list definitions a project sees: the shipped ones, the company's (`<company folder>/listen/<id>.json`) and the
//! project's (`<project folder>/listen/<id>.json`). A project definition replaces a company or shipped one with the
//! same id, a company definition a shipped one. A definition that cannot run is listed with its problems, never left
//! out, so the planner sees what to fix.

use super::def::{shipped, ListDef};
use super::records::{list_subjects, ATTRIBUTE};
use kxproject::fields::{catalog, Subject};
use kxproject::{AttributeOf, Project};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder of list definitions inside a company or project folder.
pub const FOLDER: &str = "listen";

/// Where a definition comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Shipped,
    Company,
    Project,
}

impl Origin {
    /// German, for the UI.
    pub fn label(self) -> &'static str {
        match self {
            Origin::Shipped => "kloxy",
            Origin::Company => "Firma",
            Origin::Project => "Projekt",
        }
    }
}

/// A definition as the project sees it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DefEntry {
    pub def: ListDef,
    pub origin: Origin,
    /// the origin of the definition this one replaces
    pub replaces: Option<Origin>,
    /// why the definition cannot run as it is (German); empty when it can
    pub problems: Vec<String>,
}

/// The folders the definitions are read from; `None` when there is none (no company folder, a new schematic).
#[derive(Clone, Debug, Default)]
pub struct DefDirs {
    pub company: Option<PathBuf>,
    pub project: Option<PathBuf>,
}

impl DefDirs {
    /// The folders below a company folder and a project folder.
    pub fn below(company: Option<&Path>, project: Option<&Path>) -> DefDirs {
        DefDirs { company: company.map(|d| d.join(FOLDER)), project: project.map(|d| d.join(FOLDER)) }
    }

    /// The folder of an origin; none for shipped definitions.
    pub fn of(&self, origin: Origin) -> Option<&Path> {
        match origin {
            Origin::Shipped => None,
            Origin::Company => self.company.as_deref(),
            Origin::Project => self.project.as_deref(),
        }
    }
}

/// Why a definition cannot run. Company attributes (`attr.…`) are checked against a project ([`unknown_attributes`]).
pub fn problems(def: &ListDef) -> Vec<String> {
    let mut out: Vec<String> = def.unresolved().iter().filter(|e| !matches!(e, super::def::DefError::Path(p, _) if p.starts_with(ATTRIBUTE))).map(ToString::to_string).collect();
    if let Ok(s) = def.subject() {
        if !list_subjects().contains(&s) {
            out.push(format!("Listen über «{}» gibt es noch nicht.", s.label()));
        }
    }
    if def.columns.is_empty() {
        out.push("Die Liste hat keine Spalten.".into());
    }
    out
}

/// The definitions in a folder, by file name; a file that cannot be read gives an entry with its id and the reason.
fn read_dir(dir: &Path, origin: Origin) -> Vec<DefEntry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    files.sort();
    files
        .into_iter()
        .map(|p| {
            let id = p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str::<ListDef>(&t).map_err(|e| e.to_string())) {
                Ok(mut def) => {
                    // the file name is the id: a copied file does not shadow the list it was copied from
                    def.id = id;
                    let problems = problems(&def);
                    DefEntry { def, origin, replaces: None, problems }
                }
                Err(e) => DefEntry {
                    def: ListDef {
                        id: id.clone(),
                        title: id,
                        subject: String::new(),
                        project_articles: false,
                        filter: vec![],
                        group: vec![],
                        sort: vec![],
                        columns: vec![],
                        subtotal: None,
                        output: None,
                    },
                    origin,
                    replaces: None,
                    problems: vec![format!("{}: lässt sich nicht lesen ({e}).", p.display())],
                },
            }
        })
        .collect()
}

/// Every definition the project sees, in the order shipped, company, project; a replacing one takes the place of the
/// one it replaces.
pub fn entries(dirs: &DefDirs) -> Vec<DefEntry> {
    let mut out: Vec<DefEntry> = shipped().iter().map(|d| DefEntry { def: d.clone(), origin: Origin::Shipped, replaces: None, problems: Vec::new() }).collect();
    for origin in [Origin::Company, Origin::Project] {
        let Some(dir) = dirs.of(origin) else { continue };
        for mut e in read_dir(dir, origin) {
            match out.iter_mut().find(|x| x.def.id == e.def.id) {
                Some(x) => {
                    e.replaces = Some(x.origin);
                    *x = e;
                }
                None => out.push(e),
            }
        }
    }
    out
}

/// The definition of `id` as the project sees it.
pub fn entry(dirs: &DefDirs, id: &str) -> Option<DefEntry> {
    entries(dirs).into_iter().find(|e| e.def.id == id.trim())
}

/// Whether `id` can name a file: lower case letters, digits, `-` and `_`.
pub fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 60 && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// An id from a title that none of `taken` has (`Kabel mit Aderfarben` → `kabel_mit_aderfarben`).
pub fn new_id(title: &str, taken: &[&str]) -> String {
    let mut base = String::new();
    for c in title.trim().to_lowercase().chars() {
        let c = match c {
            'ä' => "ae".to_string(),
            'ö' => "oe".to_string(),
            'ü' => "ue".to_string(),
            c if c.is_ascii_alphanumeric() => c.to_string(),
            _ => "_".to_string(),
        };
        if !(c == "_" && (base.is_empty() || base.ends_with('_'))) {
            base.push_str(&c);
        }
    }
    let base: String = base.trim_end_matches('_').chars().take(40).collect();
    let base = if base.is_empty() { "liste".to_string() } else { base };
    if !taken.contains(&base.as_str()) {
        return base;
    }
    (2..).map(|n| format!("{base}_{n}")).find(|id| !taken.contains(&id.as_str())).expect("a free id exists")
}

/// Writes a definition into `dir` as `<id>.json` (through a temporary file). Refuses a definition without id, title
/// or columns; unknown fields are kept and flagged when read.
pub fn save(dir: &Path, def: &ListDef) -> Result<PathBuf, String> {
    if !valid_id(&def.id) {
        return Err(format!("«{}» taugt nicht als Kennung: nur Kleinbuchstaben, Ziffern, - und _.", def.id));
    }
    if def.title.trim().is_empty() {
        return Err("Die Liste braucht einen Titel.".into());
    }
    if def.columns.is_empty() {
        return Err("Die Liste braucht mindestens eine Spalte.".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.json", def.id));
    let tmp = dir.join(format!("{}.json.tmp", def.id));
    let text = serde_json::to_string_pretty(def).map_err(|e| e.to_string())?;
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// Removes the definition `id` from `dir`; false when there was none.
pub fn remove(dir: &Path, id: &str) -> Result<bool, String> {
    if !valid_id(id) {
        return Ok(false);
    }
    let path = dir.join(format!("{id}.json"));
    if !path.exists() {
        return Ok(false);
    }
    std::fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(true)
}

/// Starting points for a new list: lists after a standard and examples of computed columns (`presets.json`).
pub fn presets() -> &'static [ListDef] {
    static PRESETS: OnceLock<Vec<ListDef>> = OnceLock::new();
    PRESETS.get_or_init(|| serde_json::from_str(include_str!("presets.json")).expect("the list presets are valid"))
}

/// A field a column can show.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct FieldChoice {
    pub path: String,
    /// German: the relations it follows and the field (`Kabel: Kennzeichen`)
    pub label: String,
}

/// A subject a list can show, with its fields.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SubjectChoice {
    pub key: &'static str,
    pub label: &'static str,
    pub fields: Vec<FieldChoice>,
}

/// The fields of `subject` and of the objects it leads to over single relations, two steps deep.
pub fn fields_of(subject: Subject) -> Vec<FieldChoice> {
    let c = catalog();
    let mut out = Vec::new();
    let mut walk = vec![(subject, String::new(), String::new(), 0)];
    while let Some((s, path, label, depth)) = walk.pop() {
        for f in c.fields_of(s) {
            out.push(FieldChoice { path: format!("{path}{}", f.key), label: format!("{label}{}", f.label) });
        }
        if depth < 2 {
            for r in c.relations_of(s).filter(|r| !r.many) {
                walk.push((r.to, format!("{path}{}.", r.key), format!("{label}{}: ", r.label), depth + 1));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| seen.insert(f.path.clone()));
    out.sort_by(|a, b| a.path.matches('.').count().cmp(&b.path.matches('.').count()).then_with(|| a.label.cmp(&b.label)));
    out
}

/// The subjects a list can show, with their fields and the attributes the project defines on them.
pub fn subjects(project: Option<&Project>) -> Vec<SubjectChoice> {
    list_subjects()
        .into_iter()
        .map(|s| {
            let mut fields = fields_of(s);
            fields.extend(attributes_of(s, project).into_iter().map(|(key, label)| FieldChoice { path: format!("{ATTRIBUTE}{key}"), label: format!("Merkmal: {label}") }));
            SubjectChoice { key: s.key(), label: s.label(), fields }
        })
        .collect()
}

/// The company attributes the project defines on the objects of `subject`: key and label.
fn attributes_of(subject: Subject, project: Option<&Project>) -> Vec<(String, String)> {
    let (Subject::Object(kind), Some(p)) = (subject, project) else { return Vec::new() };
    p.objects().attributes.iter().filter(|(_, a)| a.applies_to == AttributeOf::Objects(kind)).map(|(_, a)| (a.key.clone(), kxproject::Linked::name(a))).collect()
}

/// The attribute paths of `def` the project does not define (German); none without a project.
pub fn unknown_attributes(def: &ListDef, project: Option<&Project>) -> Vec<String> {
    let Some(p) = project else { return Vec::new() };
    let Ok(subject) = def.subject() else { return Vec::new() };
    let known: Vec<String> = attributes_of(subject, Some(p)).into_iter().map(|(k, _)| format!("{ATTRIBUTE}{k}")).collect();
    let mut out: Vec<String> = Vec::new();
    for path in def.paths().into_iter().filter(|x| x.starts_with(ATTRIBUTE)) {
        let msg = format!("{path}: das Merkmal ist im Projekt für «{}» nicht festgelegt.", subject.label());
        if !known.iter().any(|k| k == path) && !out.contains(&msg) {
            out.push(msg);
        }
    }
    out
}
