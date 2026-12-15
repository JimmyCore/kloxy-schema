//! Translation tables `Texte_xx.txt`: finding them, reading them and translating draw items.

use kxewf::session::tables::Translation;
use kxmodel::draw::{Item, Prim};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// A translation table `Texte_xx.txt`.
#[derive(Serialize, Clone, Debug)]
pub struct TransTable {
    /// short name from the file name: `en` for `Texte_en.txt`
    pub id: String,
    pub path: String,
    /// language as the file says, e.g. „Englisch“
    pub language: String,
    pub entries: usize,
}

/// Result of „Im Schema ersetzen“ for the dialog.
#[derive(Serialize, Clone, Debug)]
pub struct TransResult {
    pub replaced: usize,
    pub unknown: usize,
    /// the first unknown texts
    pub unknown_sample: Vec<String>,
}

impl TransResult {
    pub fn new(replaced: usize, unknown: Vec<String>) -> Self {
        TransResult { replaced, unknown: unknown.len(), unknown_sample: unknown.into_iter().take(5).collect() }
    }
}

fn table_of(path: &Path) -> Option<TransTable> {
    let t = Translation::load(path).ok()?;
    let name = path.file_stem()?.to_string_lossy().to_string();
    Some(TransTable { id: name.strip_prefix("Texte_").unwrap_or(&name).to_string(), path: path.display().to_string(), language: t.language.clone(), entries: t.pairs.len() })
}

/// Folders to search for tables: the company folder and the package folders above the symbol library.
pub fn table_roots(company: &Path, library: Option<&Path>) -> Vec<PathBuf> {
    let mut roots: Vec<PathBuf> = vec![company.to_path_buf()];
    if let Some(lib) = library {
        for anc in lib.ancestors().take(4) {
            roots.push(anc.join("MacSchema_Package"));
            roots.push(anc.join("MacSchema_Package").join("MacSchema_Pro"));
        }
    }
    roots
}

/// All tables `Texte_*.txt` in the folders, sorted by path.
pub fn tables_in(roots: &[PathBuf]) -> Vec<TransTable> {
    let mut files: Vec<PathBuf> = Vec::new();
    for r in roots {
        if let Ok(rd) = std::fs::read_dir(r) {
            for e in rd.flatten() {
                let p = e.path();
                let n = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                if n.starts_with("Texte_") && n.ends_with(".txt") && !files.contains(&p) {
                    files.push(p);
                }
            }
        }
    }
    files.sort();
    files.iter().filter_map(|p| table_of(p)).collect()
}

/// The table for an input: a file `path` the caller allows, otherwise by short name (`en`), file name or language.
pub fn find_table(query: &str, path: Option<&Path>, tables: &[TransTable]) -> Result<(TransTable, Translation), String> {
    let q = query.trim();
    let path = match path {
        Some(p) => p.to_path_buf(),
        None => {
            let ql = q.to_lowercase();
            let hit = tables
                .iter()
                .find(|t| t.id.to_lowercase() == ql || t.language.to_lowercase() == ql || Path::new(&t.path).file_name().map(|n| n.to_string_lossy().to_lowercase() == ql).unwrap_or(false));
            match hit {
                Some(t) => PathBuf::from(&t.path),
                None => {
                    let names: Vec<String> = tables.iter().map(|t| format!("{} ({})", t.id, t.language)).collect();
                    return Err(format!("Keine Übersetzungstabelle „{q}“. Vorhanden: {}.", if names.is_empty() { "keine".to_string() } else { names.join(", ") }));
                }
            }
        }
    };
    let t = Translation::load(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let info = table_of(&path).ok_or_else(|| format!("{}: nicht lesbar", path.display()))?;
    Ok((info, t))
}

/// What translating the free texts of a kloxy schematic does: the new text for each text the table knows, and the texts
/// it does not know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TransPlan {
    /// sheet, text, translation
    pub replace: Vec<(i64, kxmodel::ElementId, String)>,
    /// texts with letters the table has no translation for, in the order they are found
    pub unknown: Vec<String>,
}

/// Plans the translation of the free texts and the fixed texts of the form of `sheets` (number and model).
pub fn plan_translation<'a>(sheets: impl IntoIterator<Item = (i64, &'a kxmodel::Sheet)>, table: &Translation) -> TransPlan {
    let mut plan = TransPlan::default();
    for (page, sheet) in sheets {
        let fixed = sheet.form_items.iter().filter(|f| f.kind == kxmodel::FormKind::Other).filter_map(|f| Some((f.id, f.text.as_deref()?)));
        for (id, text) in sheet.texts.iter().map(|t| (t.id, t.text.as_str())).chain(fixed) {
            let text = text.replace('\n', " ");
            match table.get(&text) {
                Some(v) => plan.replace.push((page, id, v.to_string())),
                None => {
                    let text = text.trim().to_string();
                    if text.chars().any(|c| c.is_alphabetic()) && !plan.unknown.contains(&text) {
                        plan.unknown.push(text);
                    }
                }
            }
        }
    }
    plan
}

/// Draw items with the texts the table knows translated (for a translated PDF; the schema stays as it is).
pub fn translated_items(items: &[Item], table: &Translation) -> Vec<Item> {
    items
        .iter()
        .cloned()
        .map(|mut it| {
            if let Prim::Text { text, .. } = &mut it.prim {
                if let Some(t) = table.get(&text.replace('\n', " ")) {
                    *text = t.to_string();
                }
            }
            it
        })
        .collect()
}
