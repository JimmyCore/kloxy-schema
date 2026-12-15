//! Symbol index of the libraries for the agents: symbol search, cache, index of all symbol files.

use kxewf::library::SymbolFile;

use kxmodel::library::Library;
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
pub fn find_symbol(libs: &[Library], id: &str) -> Option<SymbolFile> {
    libs.iter().find_map(|l| l.find(id.trim())).and_then(|p| SymbolFile::load(&p).ok())
}

/// Symbol file from a cache (loaded once per path; `None` = defective file).
pub fn cached_symbol(cache: &mut HashMap<PathBuf, Option<Rc<SymbolFile>>>, p: &Path) -> Option<Rc<SymbolFile>> {
    cache.entry(p.to_path_buf()).or_insert_with(|| SymbolFile::load(p).ok().map(Rc::new)).clone()
}

/// Index of all symbols of the libraries (loads every symbol file once).
pub fn build_sym_index(libs: &[Library]) -> Vec<SymInfo> {
    let mut v = Vec::new();
    for lib in libs {
        for sec in &lib.sectors {
            for g in &sec.groups {
                for item in &g.items {
                    let path = lib.path_of(&sec.code, &g.code, item);
                    if let Ok(sf) = SymbolFile::load(&path) {
                        v.push(SymInfo {
                            id: format!("{}{}{}", sec.code, g.code, item),
                            name: sf.name(),
                            kind: sf.kind(),
                            device: sf.is_device(),
                            frame: sf.frame(),
                            pins: sf.pins(),
                            path,
                            group: format!("{} {}", sec.name, g.name),
                        });
                    }
                }
            }
        }
    }
    v
}

/// Cached symbol index: built on first use, `None` after the libraries changed.
pub fn sym_index(cache: &mut Option<Rc<Vec<SymInfo>>>, libs: &[Library]) -> Rc<Vec<SymInfo>> {
    if let Some(i) = cache {
        return i.clone();
    }
    let rc = Rc::new(build_sym_index(libs));
    *cache = Some(rc.clone());
    rc
}
