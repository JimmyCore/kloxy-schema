//! Symbol index of the libraries for the agents: symbol search, cache, index of all symbol files.

use kxmodel::kindcode::kind_of;
use kxmodel::library::{Library, ReadSymbol};
use kxmodel::symbol::SymbolDefinition;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// One symbol of the libraries as the agents (and the symbol palettes) see it.
#[derive(Clone, Debug)]
pub struct SymInfo {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub device: bool,
    pub frame: [f64; 4],
    pub pins: Vec<(String, [f64; 2])>,
    pub path: PathBuf,
    /// sector and group name, e.g. "Elektrotechnik Motoren"
    pub group: String,
}

/// Symbol by id from the libraries (the first library that has it).
pub fn find_symbol(libs: &[Library], read: ReadSymbol, id: &str) -> Option<SymbolDefinition> {
    libs.iter().find_map(|l| l.find(id.trim())).and_then(|p| read(&p).ok())
}

/// Symbol from a cache (read once per path; `None` = a file that does not read).
pub fn cached_symbol(cache: &mut HashMap<PathBuf, Option<Rc<SymbolDefinition>>>, read: ReadSymbol, p: &Path) -> Option<Rc<SymbolDefinition>> {
    cache.entry(p.to_path_buf()).or_insert_with(|| read(p).ok().map(Rc::new)).clone()
}

/// The entry of the index for the symbol `def` at `path`.
pub fn sym_info(id: String, def: &SymbolDefinition, path: PathBuf, group: String) -> SymInfo {
    SymInfo { id, name: def.name.clone(), kind: kind_of(def.role, &def.family), device: def.device, frame: def.frame, pins: def.pin_list(), path, group }
}

/// Index of all symbols of the libraries (reads every symbol once).
pub fn build_sym_index(libs: &[Library], read: ReadSymbol) -> Vec<SymInfo> {
    let mut v = Vec::new();
    for lib in libs {
        for sec in &lib.sectors {
            for g in &sec.groups {
                for item in &g.items {
                    let path = lib.path_of(&sec.code, &g.code, item);
                    if let Ok(def) = read(&path) {
                        v.push(sym_info(format!("{}{}{}", sec.code, g.code, item), &def, path, format!("{} {}", sec.name, g.name)));
                    }
                }
            }
        }
    }
    v
}

/// Cached symbol index: built on first use, `None` after the libraries changed.
pub fn sym_index(cache: &mut Option<Rc<Vec<SymInfo>>>, libs: &[Library], read: ReadSymbol) -> Rc<Vec<SymInfo>> {
    if let Some(i) = cache {
        return i.clone();
    }
    let rc = Rc::new(build_sym_index(libs, read));
    *cache = Some(rc.clone());
    rc
}
