//! Import sources: read a package, an `.ewl` folder, a single `.ews` or the symbols of the open project.

use super::export::{lib_name, select, ExportScope};
use super::package::{PackageManifest, MANIFEST, PACKAGE_EXT};
use crate::edit::symbol_edit::valid_group;
use crate::workspace::Workspace;
use kxewf::library::{Library, SymbolFile};
use kxewf::symio;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Where the symbols come from.
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum ImportSource {
    /// Package `.kloxysym`, folder `.ewl` or symbol file `.ews`
    Datei { path: String },
    /// the drawings of the devices in the open project
    Projekt,
}

/// A symbol of the source.
pub(super) struct Incoming {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) kind: String,
    pub(super) sector: (String, String),
    pub(super) group: (String, String),
    /// Number in the group; empty: the next free one
    pub(super) item: String,
    pub(super) bytes: Vec<u8>,
}

/// Content of a source: name (for a new library), symbols, unreadable files.
pub(super) struct Source {
    pub(super) name: String,
    pub(super) symbols: Vec<Incoming>,
    pub(super) unreadable: Vec<String>,
}

fn code_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= 8 && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn index_rows(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("name "))
        .map(|n| n.split_once(' ').map(|(c, n)| (c.to_string(), n.trim().to_string())).unwrap_or((n.trim().to_string(), String::new())))
        .filter(|(c, _)| !c.is_empty())
        .collect()
}

fn incoming(bytes: Vec<u8>, sector: (String, String), group: (String, String), item: String) -> Result<Incoming, String> {
    let sym = SymbolFile::parse(&bytes).map_err(|e| e.to_string())?;
    let id = if item.is_empty() { sym.id() } else { format!("{}{}{item}", sector.0, group.0) };
    Ok(Incoming { id, name: sym.name(), kind: sym.kind(), sector, group, item, bytes })
}

/// `ETM017` → (`ET`, `M`, `017`), if the id looks like that (sector two characters, number three digits).
fn split_symbol_id(id: &str) -> Option<(String, String, String)> {
    let id = id.trim();
    if !id.is_ascii() || id.len() < 6 {
        return None;
    }
    let (sec, rest) = id.split_at(2);
    let (grp, item) = rest.split_at(rest.len() - 3);
    (code_ok(sec) && valid_group(grp) && item.chars().all(|c| c.is_ascii_digit())).then(|| (sec.to_string(), grp.to_string(), item.to_string()))
}

fn read_package(path: &Path) -> Result<Source, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let zip = kxcatalog::zip::Archive::open(&bytes, "kein Symbolpaket (.kloxysym)")?;
    let names: Vec<String> = zip.names().map(String::from).collect();
    let manifest: Option<PackageManifest> = zip.bytes(MANIFEST)?.and_then(|b| serde_json::from_slice(&b).ok());
    let mut src = Source { name: manifest.as_ref().map(|m| m.library.clone()).unwrap_or_default(), symbols: Vec::new(), unreadable: Vec::new() };
    let mut sector_names: BTreeMap<(String, String), String> = BTreeMap::new();
    let mut group_names: BTreeMap<(String, String, String), String> = BTreeMap::new();
    for n in names.iter().filter(|n| n.ends_with("/_index.txt")) {
        let parts: Vec<&str> = n.split('/').collect();
        let text = zip.text(n)?.unwrap_or_default();
        match parts.as_slice() {
            [lib, "_index.txt"] => {
                for (c, name) in index_rows(&text) {
                    sector_names.insert((lib.to_string(), c), name);
                }
            }
            [lib, sec, "_index.txt"] => {
                for (c, name) in index_rows(&text) {
                    group_names.insert((lib.to_string(), sec.to_string(), c), name);
                }
            }
            _ => {}
        }
    }
    for n in names.iter().filter(|n| n.to_ascii_lowercase().ends_with(".ews")) {
        let parts: Vec<&str> = n.split('/').collect();
        let [lib, sec, grp, file] = parts.as_slice() else {
            src.unreadable.push(n.clone());
            continue;
        };
        let item = &file[..file.len() - 4];
        if !lib.to_ascii_lowercase().ends_with(".ewl") || !code_ok(sec) || !valid_group(grp) || !code_ok(item) {
            src.unreadable.push(n.clone());
            continue;
        }
        if src.name.is_empty() {
            src.name = lib[..lib.len() - 4].to_string();
        }
        let data = zip.bytes(n)?.unwrap_or_default();
        if let Some(p) = manifest.as_ref().and_then(|m| m.symbols.iter().find(|s| s.file == *n)) {
            if p.crc != format!("{:08x}", kxcatalog::zip::crc32(&data)) {
                src.unreadable.push(format!("{n} (Prüfsumme falsch)"));
                continue;
            }
        }
        let sector = (sec.to_string(), sector_names.get(&(lib.to_string(), sec.to_string())).cloned().unwrap_or_default());
        let group = (grp.to_string(), group_names.get(&(lib.to_string(), sec.to_string(), grp.to_string())).cloned().unwrap_or_default());
        match incoming(data, sector, group, item.to_string()) {
            Ok(i) => src.symbols.push(i),
            Err(_) => src.unreadable.push(n.clone()),
        }
    }
    Ok(src)
}

fn read_folder(root: &Path) -> Source {
    let lib = Library::open(root);
    let mut src = Source { name: lib_name(root), symbols: Vec::new(), unreadable: Vec::new() };
    for p in select(&lib, &ExportScope::default()) {
        match std::fs::read(&p.path).map_err(|e| e.to_string()).and_then(|b| incoming(b, p.sector.clone(), p.group.clone(), p.item.clone())) {
            Ok(i) => src.symbols.push(i),
            Err(_) => src.unreadable.push(p.path.display().to_string()),
        }
    }
    src
}

fn read_symbol_file(path: &Path) -> Result<Source, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{} nicht lesbar: {e}", path.display()))?;
    let sym = SymbolFile::parse(&bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    let (sector, group, item) = split_symbol_id(&sym.id()).unwrap_or(("SY".into(), "I".into(), String::new()));
    let mut i = incoming(bytes, (sector, String::new()), (group.clone(), group), item)?;
    if i.id.is_empty() {
        i.id = path.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    }
    Ok(Source { name: "Import".into(), symbols: vec![i], unreadable: vec![] })
}

/// Keeps the symbol `id` of the project with its drawing `bytes`, or notes it as unreadable.
fn keep(seen: &mut BTreeMap<String, Incoming>, unreadable: &mut Vec<String>, id: String, bytes: Option<Vec<u8>>) {
    let Some(bytes) = bytes else {
        if !unreadable.contains(&id) {
            unreadable.push(id);
        }
        return;
    };
    let (sec, grp, item) = split_symbol_id(&id).unwrap_or(("SY".into(), "I".into(), String::new()));
    if let Ok(mut i) = incoming(bytes, (sec, String::new()), (grp.clone(), String::new()), item) {
        i.id = id.clone();
        seen.insert(id, i);
    }
}

/// The symbols of the open project: on an EWF project per library id the drawing of the first device, on a kloxy project
/// the definitions it keeps.
fn read_project(w: &mut Workspace) -> Result<Source, String> {
    let name = w.doc.project_path().and_then(|p| p.file_stem().map(|n| n.to_string_lossy().to_string())).unwrap_or_else(|| "Projekt".into());
    let mut seen: BTreeMap<String, Incoming> = BTreeMap::new();
    let mut unreadable = Vec::new();
    if let Some(k) = w.doc.kloxy.as_ref() {
        for rec in &k.folder.data.symbols {
            let bytes = match (&rec.definition, rec.ewf_bytes()) {
                (Some(d), _) => Some(kxadapter::ewf::write_symbol(d)),
                (None, bytes) => bytes,
            };
            keep(&mut seen, &mut unreadable, rec.name.clone(), bytes);
        }
    } else {
        let pages = w.doc.page_nums();
        let s = w.doc.session.as_mut().ok_or("Kein Projekt offen.")?;
        for page in pages {
            if s.ensure_loaded(page).is_err() {
                continue;
            }
            let Some(m) = s.model(page) else { continue };
            let Some(doc) = s.doc(page) else { continue };
            for d in &m.devices {
                let Some((id, _)) = symio::device_symbol(doc, d) else { continue };
                if seen.contains_key(&id) {
                    continue;
                }
                keep(&mut seen, &mut unreadable, id, symio::symbol_from_device(doc, d));
            }
        }
    }
    Ok(Source { name: format!("{name} Symbole"), symbols: seen.into_values().collect(), unreadable })
}

pub(super) fn read_source(w: &mut Workspace, source: &ImportSource) -> Result<Source, String> {
    match source {
        ImportSource::Projekt => read_project(w),
        ImportSource::Datei { path } => {
            let p = PathBuf::from(path.trim());
            if p.is_dir() {
                if !p.join("_index.txt").is_file() && !p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewl")) {
                    return Err(format!("{} ist kein Bibliotheksordner (.ewl).", p.display()));
                }
                Ok(read_folder(&p))
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case(PACKAGE_EXT) || e.eq_ignore_ascii_case("zip")) {
                read_package(&p)
            } else if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("ews")) {
                read_symbol_file(&p)
            } else {
                Err(format!("{}: Symbolpaket (.kloxysym), Bibliotheksordner (.ewl) oder Symbol (.ews) wählen.", p.display()))
            }
        }
    }
}
