//! The typicals of the company and what one gives for an aggregate of the project: from the catalog, from the company
//! files of the first format and the ones the program brings, with the placeholders filled from the engineering model.

#[path = "composition.rs"]
mod composition;
use crate::base::settings::company_dir;
use crate::plant::principle::catalog_dir;
use crate::workspace::Document;
use kxcatalog::typical::{builtin, find, id_from_name};
use kxcatalog::{
    repository::{TypicalEditor, TypicalRepository},
    Bind, PartKind, Typical, TypicalPart,
};
use kxkxp::drawing::Drawing;
use kxmodel::edit::{Book, EditError};
use kxmodel::ElementId;
use kxproject::typical::{propose, Covered, Filled, Proposal};
use kxproject::ObjectId;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Where a typical comes from; the first one wins when two have the same name.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TypicalSource {
    /// the company catalog (`Katalog/bausteine`)
    Catalog,
    /// a company file of the first format (`Typicals/*.json`)
    CompanyFile,
    /// brought by the program
    Builtin,
}

/// A typical to offer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypicalOut {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub source: TypicalSource,
    /// ids of the aggregate types it is meant for; empty: any
    pub aggregate_types: Vec<String>,
    /// options with their allowed values
    pub options: Vec<(String, Vec<String>)>,
    /// what it draws (`Motorabgang 3~`)
    pub parts: Vec<String>,
}

/// Folder of the company files of the first format: `<company>/Typicals`.
pub fn company_files_dir() -> std::path::PathBuf {
    company_dir().join("Typicals")
}

/// The typicals of the catalog, the company files in `files` and the ones the program brings. A company file that
/// cannot be read is skipped; the others of the folder still count.
pub fn typicals_in(cat: &dyn TypicalRepository<Typical = Typical>, files: &Path) -> Vec<(Typical, TypicalSource)> {
    with_recipes(cat, files, |_, _, _| {})
}

pub(super) fn with_recipes(cat: &dyn TypicalRepository<Typical = Typical>, files: &Path, mut gap: impl FnMut(&str, &str, String)) -> Vec<(Typical, TypicalSource)> {
    let mut all: Vec<(Typical, TypicalSource)> = cat.typicals().into_iter().map(|t| (t, TypicalSource::Catalog)).collect();
    let mut names: Vec<_> = std::fs::read_dir(files).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    names.sort();
    let from_files = names.iter().filter_map(|f| std::fs::read_to_string(f).ok()).filter_map(|t| Typical::from_legacy(&t).ok()).flatten().map(|t| (t, TypicalSource::CompanyFile));
    let brought = builtin().into_iter().map(|t| (t, TypicalSource::Builtin));
    for (t, source) in from_files.chain(brought) {
        if !all.iter().any(|(o, _)| o.name.eq_ignore_ascii_case(&t.name)) {
            all.push((t, source));
        }
    }
    for path in names.iter().filter(|p| p.to_string_lossy().ends_with(".composition.json")) {
        let Some(recipe) = std::fs::read(path).ok().and_then(|bytes| serde_json::from_slice::<composition::Recipe>(&bytes).ok()) else {
            continue;
        };
        match recipe.compose(&all) {
            Ok(Some(t)) => all.push((t, TypicalSource::CompanyFile)),
            Ok(None) => {}
            Err(e) => gap(&recipe.aggregate_type, &recipe.connection, e),
        }
    }
    all
}

impl Document {
    /// The typicals to offer, the catalog's first.
    pub fn engineering_typicals(&self) -> Vec<TypicalOut> {
        let cat = kxcatalog::store::company(&catalog_dir());
        typicals_in(&cat, &company_files_dir())
            .into_iter()
            .map(|(t, source)| TypicalOut {
                id: t.meta.id.clone(),
                aliases: t.aliases.clone(),
                description: t.description.clone(),
                source,
                aggregate_types: t.binds.iter().map(|b| b.aggregate_type.clone()).collect(),
                options: t.options.iter().map(|o| (o.key.clone(), o.choices.clone())).collect(),
                parts: t.parts.iter().map(|p| p.what.target().to_string()).collect(),
                name: t.name,
            })
            .collect()
    }

    /// What the typical `which` (name, alias or id) gives for `aggregate` with these options, filled from the model.
    pub fn engineering_typical_fill(&self, aggregate: ObjectId, which: &str, options: &BTreeMap<String, String>) -> Result<Filled, String> {
        let cat = kxcatalog::store::company(&catalog_dir());
        let all: Vec<Typical> = typicals_in(&cat, &company_files_dir()).into_iter().map(|(t, _)| t).collect();
        let typical = all.iter().find(|t| t.meta.id == which.trim()).or_else(|| find(&all, which)).ok_or_else(|| format!("Den Baustein «{}» gibt es nicht.", which.trim()))?;
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        project.fill_typical(&cat, typical, aggregate, options)
    }
}

/// What saving a drawing as a typical made.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SavedTypical {
    pub typical: String,
    /// the drawing file in the company's macro folder
    pub file: String,
    pub objects: usize,
    /// texts of the drawing that now carry placeholders
    pub proposals: Vec<Proposal>,
}

/// The file name a typical's drawing gets.
fn drawing_name(name: &str) -> String {
    name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) || c.is_control() { '_' } else { c }).collect::<String>().trim_matches(['.', ' ']).to_string()
}

fn macro_folder() -> std::path::PathBuf {
    company_dir().join("Makros")
}

pub(crate) fn load_drawing(file: &str) -> Result<Drawing, String> {
    if file.is_empty() || file.contains(['/', '\\', ':']) || matches!(file, "." | "..") {
        return Err("Ungültiger Zeichnungsname.".into());
    }
    let path = ["kxd", "ewd"].iter().map(|e| macro_folder().join(format!("{file}.{e}"))).find(|p| p.is_file()).ok_or_else(|| format!("Die Zeichnung «{file}» gibt es im Makroordner nicht."))?;
    if path.extension().is_some_and(|e| e == "kxd") {
        Drawing::load(&path)
    } else {
        kxadapter::ewf::macro_drawing(&path)
    }
}

impl Document {
    /// Saves the elements `ids` of sheet `page` as a typical: the drawing goes into the company's macro folder and the
    /// typical, one part that draws it, into the catalog. With the aggregate the group was drawn for, the texts that say
    /// what the model knows about it (tag, name, power, article …) become placeholders. A typical of the same name is
    /// replaced.
    pub fn engineering_typical_save(&mut self, page: i64, ids: &[ElementId], name: &str, aggregate: Option<ObjectId>) -> Result<SavedTypical, String> {
        self.capture_typical(page, ids, name, aggregate, None)
    }

    pub fn capture_typical(&mut self, page: i64, ids: &[ElementId], name: &str, aggregate: Option<ObjectId>, review: Option<&str>) -> Result<SavedTypical, String> {
        let file = drawing_name(name);
        if file.is_empty() || file.chars().count() > 100 {
            return Err("Der Name des Bausteins fehlt oder ist als Dateiname nicht möglich.".into());
        }
        if ids.is_empty() {
            return Err("Erst die Objekte wählen, die als Baustein gespeichert werden sollen.".into());
        }
        let drawing = {
            let k = self.kloxy.as_mut().ok_or("Kein Schema geöffnet.")?;
            k.open_sheet(page).and_then(|sheet| Drawing::capture(k, sheet, ids)).ok_or("Das Blatt gibt es nicht.")?
        };
        if drawing.items.is_empty() {
            return Err("In der Auswahl ist nichts, was sich als Baustein speichern lässt.".into());
        }
        let cat = kxcatalog::store::company(&catalog_dir());
        let (proposals, binds) = match aggregate {
            Some(a) => {
                let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
                let values = project.typical_values(&cat, a)?;
                let texts: Vec<(String, String)> = drawing.texts().into_iter().map(|t| (t.key, t.text)).collect();
                let ty = project.get(a).and_then(|o| if let kxproject::ObjectRef::Aggregate(x) = o { Some(x.aggregate_type.clone()) } else { None }).unwrap_or_default();
                (propose(&values, &texts), if ty.is_empty() { Vec::new() } else { vec![Bind { aggregate_type: ty, variant: String::new() }] })
            }
            None => (Vec::new(), Vec::new()),
        };
        let folder = macro_folder();
        let signature = kxsdk::api::plant::regenerate::fnv_hex(&format!("{name} {aggregate:?} {} {}", serde_json::to_string(&proposals).map_err(|e| e.to_string())?, drawing.to_text()));
        if let Some(expected) = review {
            if expected.is_empty() {
                return Ok(SavedTypical { typical: signature, file: file.clone(), objects: drawing.items.len(), proposals });
            }
            if expected != signature {
                return Err("Die Auswahl hat sich geändert. Vorschau erneuern.".into());
            }
            if !crate::users::may(crate::users::Role::Catalog) {
                return Err("Keine Berechtigung für die Katalogpflege.".into());
            }
            if cat.typical(&id_from_name(name)).is_some() || folder.join(format!("{file}.{}", kxkxp::drawing::EXTENSION)).exists() {
                return Err("Der Baustein existiert bereits. Einen neuen Namen wählen.".into());
            }
        }
        std::fs::create_dir_all(&folder).map_err(|e| format!("Der Ordner {} lässt sich nicht anlegen: {e}", folder.display()))?;
        let path = folder.join(format!("{file}.{}", kxkxp::drawing::EXTENSION));
        let previous = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(e.to_string()),
        };
        if review.is_some() && previous.is_some() {
            return Err("Der Baustein existiert bereits.".into());
        }
        kxmodel::files::write_atomic(&path, drawing.to_text().as_bytes()).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))?;

        let mut part =
            TypicalPart { key: "drawn".into(), what: PartKind::Macro { file: file.clone() }, when: None, texts: Default::default(), article: String::new(), channel: None, signal: String::new() };
        part.texts = proposals.iter().map(|p| (p.key.clone(), p.template.clone())).collect();
        let id = id_from_name(name);
        let mut cat = cat;
        let old = cat.typical(&id).cloned();
        let typical = Typical {
            meta: old.as_ref().map(|o| o.meta.clone()).unwrap_or_else(|| kxcatalog::Meta::new(&id)),
            name: name.trim().into(),
            aliases: old.as_ref().map(|o| o.aliases.clone()).unwrap_or_default(),
            description: old.as_ref().map(|o| o.description.clone()).unwrap_or_default(),
            binds,
            options: Vec::new(),
            parts: vec![part],
            pipes: Vec::new(),
            notes: Vec::new(),
            note: String::new(),
        };
        if let Err(e) = cat.save_typical(typical, old.map(|o| o.meta.version), &crate::edit::catalog_edit::author(), "Baustein aus Zeichnung") {
            let restored = match previous {
                Some(bytes) => kxmodel::files::write_atomic(&path, &bytes),
                None => std::fs::remove_file(&path),
            };
            if let Err(r) = restored {
                return Err(format!("{e} · Wiederherstellen von {} fehlgeschlagen: {r}", path.display()));
            }
            return Err(e.to_string());
        }
        Ok(SavedTypical { typical: id, file: path.display().to_string(), objects: drawing.items.len(), proposals })
    }

    /// Draws the typical `which` for `aggregate` on sheet `page`, its lower left corner at `at` (rounded to the grid). The
    /// parts that draw a saved drawing are placed with the texts the model gives; the texts it cannot fill stay as they were
    /// drawn and are reported. One undo step. Gives what was placed.
    pub fn engineering_typical_place(&mut self, page: i64, which: &str, aggregate: ObjectId, at: [f64; 2], options: &BTreeMap<String, String>) -> Result<(Vec<ElementId>, Filled), String> {
        let filled = self.engineering_typical_fill(aggregate, which, options)?;
        let mut drawings: Vec<Drawing> = Vec::new();
        for part in &filled.parts {
            match &part.what {
                PartKind::Macro { file } => {
                    let mut d = load_drawing(file)?;
                    for (key, text) in &part.texts {
                        d.set_text(key, text);
                    }
                    drawings.push(d);
                }
                other => return Err(format!("Der Teil «{}» ({}) lässt sich hier noch nicht setzen: nur gespeicherte Zeichnungen.", part.key, other.target())),
            }
        }
        let (grid, _) = self.grid_of(page);
        let g = grid.max(1.0);
        let snap = |v: f64| (v / g).round() * g;
        let mut placed: Vec<ElementId> = Vec::new();
        let edited = self.edit(page, |s| {
            let sheet = s.open_sheet(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht.")))?;
            let mut x = snap(at[0]);
            for d in &drawings {
                let Some(b) = d.bbox() else { continue };
                let by = [x - b[0], snap(at[1]) - b[1]];
                placed.extend(kxsdk::api::wiring::drawing::place_drawing(s, sheet, d, by).objects);
                x += b[2] - b[0] + g * 2.0;
            }
            Ok(())
        });
        edited.map_err(|e| e.to_string())?;
        if placed.is_empty() {
            return Err("Es wurde nichts gesetzt.".into());
        }
        Ok((placed, filled))
    }

    /// Which typical draws each aggregate, and which are drawn by hand.
    pub fn engineering_typical_coverage(&self) -> Result<Vec<Covered>, String> {
        let cat = kxcatalog::store::company(&catalog_dir());
        let all: Vec<Typical> = typicals_in(&cat, &company_files_dir()).into_iter().map(|(t, _)| t).collect();
        let p = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        Ok(p.typical_coverage(&all))
    }
}

impl crate::Workspace {
    pub fn capture_selection(&mut self, name: &str, aggregate: Option<ObjectId>, signature: &str) -> Result<SavedTypical, String> {
        let page = self.view.sel_page();
        let ids = self.view.selection().to_vec();
        self.doc.capture_typical(page, &ids, name, aggregate, Some(signature))
    }
}
