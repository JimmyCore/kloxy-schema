//! The symbol book: loaded libraries, index, cache, recent and use counts, library settings.

use super::paths::{company_symbols_dir, is_own_library};
use kxmodel::library::Library;
use kxmodel::symbol::SymbolDefinition;
use kxsdk::api::symbols::find::Prepared;
use kxsdk::api::symbols::groups::{Einordnung, Entry};
use kxsdk::api::symbols::libs::{self, Arranged, Lib, LibPref};
use kxsdk::api::tools::{sym_index, SymInfo};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Prepared index with the index (pointer) and state of the libraries it is valid for.
type PrepCache = (*const Vec<SymInfo>, u64, Rc<Vec<Prepared>>);

#[derive(Default)]
pub struct SymbolBook {
    pub(crate) libs: Vec<Library>,
    pub(crate) index: Option<Rc<Vec<SymInfo>>>,
    /// the symbols read, by path; `None` for a file that does not read
    pub(crate) cache: HashMap<PathBuf, Option<Rc<SymbolDefinition>>>,
    /// last placed symbol ids, newest first
    pub(super) recent: Vec<String>,
    /// company standard's choice per role (`Standard::symbol_roles`), read on first use
    pub(super) roles: Option<BTreeMap<String, String>>,
    /// index prepared for the search (trade group, own library, search words), valid for this index and state
    pub(super) prep: Option<PrepCache>,
    /// how often a symbol was placed (from the settings, read on first use)
    pub(super) uses: Option<HashMap<String, u32>>,
    /// setting of the libraries (order, name, on/off; show foreign ones with an own version), otherwise from the
    /// settings
    pub(super) lib_prefs: Option<(Vec<LibPref>, bool)>,
    /// Visible device symbols per normalised article group.
    pub(super) groups: Option<(u64, Rc<super::search::ArticleGroups>)>,
}

/// Counter of the changes to the libraries (reloaded, symbol saved, changed, deleted): the UI compares it and then
/// discards symbol tree, drawing lists and preview images.
static REV: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// State of the libraries (see `REV`).
pub fn rev() -> u64 {
    REV.load(std::sync::atomic::Ordering::Relaxed)
}

/// The libraries have changed.
pub fn bump_rev() {
    REV.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

impl SymbolBook {
    pub fn load(paths: &[PathBuf]) -> SymbolBook {
        bump_rev();
        SymbolBook { libs: paths.iter().map(|p| Library::open(p)).collect(), ..Default::default() }
    }

    /// Loads other libraries; recent, count, roles and library settings stay.
    pub fn reload(&mut self, paths: &[PathBuf]) {
        let old = std::mem::take(self);
        *self = SymbolBook { recent: old.recent, roles: old.roles, uses: old.uses, lib_prefs: old.lib_prefs, ..SymbolBook::load(paths) };
    }

    pub fn libraries(&self) -> &[Library] {
        &self.libs
    }

    /// Finds a symbol by its id in these libraries, the first that has it; for a session or a kloxy project. A
    /// definition next to a library is used before its symbol file.
    pub fn lookup(&self) -> kxadapter::ewf::SymbolLookupFn {
        kxadapter::ewf::symbol_lookup(&self.libs)
    }

    /// Reads a symbol of the libraries.
    pub const READ: kxmodel::library::ReadSymbol = kxadapter::ewf::read_library_symbol;

    pub fn is_empty(&self) -> bool {
        self.libs.is_empty()
    }

    pub fn index(&mut self) -> Rc<Vec<SymInfo>> {
        sym_index(&mut self.index, &self.libs, Self::READ)
    }

    /// The symbol at `path`; `None` when it cannot be read or the model has no place for a part.
    pub fn symbol(&mut self, path: &Path) -> Option<Rc<SymbolDefinition>> {
        kxsdk::api::tools::cached_symbol(&mut self.cache, Self::READ, path)
    }

    /// Recheck a library entry before applying it to an existing device.
    pub(crate) fn current_definition(&self, path: &Path) -> Option<SymbolDefinition> {
        (Self::READ)(path).ok()
    }

    pub fn named_definition(&mut self, id: &str) -> Option<Rc<SymbolDefinition>> {
        use kxsdk::api::symbols::{SymbolLibrary, SymbolRef};
        self.definition(SymbolRef::Named(id))
    }

    pub fn find(&mut self, id: &str) -> Option<SymInfo> {
        self.index().iter().find(|s| s.id.eq_ignore_ascii_case(id)).cloned()
    }

    /// The symbol ids placed in this session, newest first (symbol explorer, node «Zuletzt verwendet»).
    pub fn recent(&self) -> &[String] {
        &self.recent
    }

    pub fn remember(&mut self, id: &str) {
        self.recent.retain(|r| r != id);
        self.recent.insert(0, id.to_string());
        self.recent.truncate(12);
        // count, for the ranking of the search. Into the settings (stays over a restart) only if they are in use (like
        // `remember_track`): otherwise writing would put them in use. An error while writing does not matter.
        let key = id.trim().to_uppercase();
        let uses = self.uses_mut();
        *uses.entry(key.clone()).or_default() += 1;
        let n = uses[&key];
        if crate::base::settings::started() {
            let mut all = crate::base::settings::SYMBOLS_USES.value();
            all.insert(key, n);
            let _ = crate::base::settings::SYMBOLS_USES.record(all);
        }
    }

    pub(super) fn uses_mut(&mut self) -> &mut HashMap<String, u32> {
        self.uses.get_or_insert_with(|| crate::base::settings::SYMBOLS_USES.value().into_iter().map(|(k, v)| (k.to_uppercase(), v)).collect())
    }

    /// Setting of the libraries: order, name and on/off per library, and whether foreign symbols with an own version are
    /// offered. Set (`set_library_prefs`) or from the settings.
    pub fn library_prefs(&self) -> (Vec<LibPref>, bool) {
        self.lib_prefs.clone().unwrap_or_else(|| (crate::base::settings::SYMBOLS_LIBRARIES.value(), crate::base::settings::SYMBOLS_SHOW_DUPLICATES.value()))
    }

    /// Sets the library setting for this session (after saving into the settings, in tests).
    pub fn set_library_prefs(&mut self, prefs: Vec<LibPref>, show_duplicates: bool) {
        self.lib_prefs = Some((prefs, show_duplicates));
        self.prep = None;
        bump_rev();
    }

    /// Order, name and on/off per loaded library (in the order of [`Self::libraries`]).
    pub fn arranged(&self) -> Vec<Arranged> {
        let libs: Vec<Lib> = self.libs.iter().map(|l| Lib { root: &l.root, own: is_own_library(&l.root) }).collect();
        libs::arrange(&libs, &self.library_prefs().0)
    }

    /// Principle symbol by the field of its library (settings › libraries; without a choice by the name of the group).
    pub fn principle_of(&self, s: &SymInfo) -> bool {
        let field = self.library_of(&s.path).and_then(|l| self.arranged().get(l).map(|a| a.field)).unwrap_or_default();
        kxsdk::api::symbols::groups::principle_in(s, field)
    }

    /// Position of the library of a symbol in [`Self::libraries`].
    pub fn library_of(&self, path: &Path) -> Option<usize> {
        self.libs.iter().position(|l| path.starts_with(&l.root))
    }

    /// Trade group and search words from the sidecar file of the company folder (`Symbole/einordnung.json`).
    pub fn einordnung(&self) -> Einordnung {
        Einordnung::load(&company_symbols_dir())
    }

    /// Writes the classification of a symbol (trade group, search words, family, variant; empty: from the symbol) into the
    /// sidecar file.
    pub fn set_einordnung(&mut self, id: &str, entry: &Entry) -> Result<(), String> {
        let dir = company_symbols_dir();
        let mut e = Einordnung::load(&dir);
        e.set(id, entry)?;
        e.save(&dir)?;
        self.prep = None;
        bump_rev();
        Ok(())
    }
}

impl kxsdk::api::symbols::SymbolLibrary for SymbolBook {
    fn placement_symbol(&mut self, id: &str) -> Option<kxsdk::api::symbols::PlacementSymbol> {
        let info = self.find(id)?;
        let variants = self.variants(&info.id).len();
        Some(kxsdk::api::symbols::PlacementSymbol { id: info.id, name: info.name, variants })
    }

    fn definition(&mut self, reference: kxsdk::api::symbols::SymbolRef<'_>) -> Option<Rc<SymbolDefinition>> {
        use kxsdk::api::symbols::SymbolRef;
        let info = match reference {
            SymbolRef::Role(key) => self.role(key),
            SymbolRef::Named(id) => self.find(id),
        }?;
        self.symbol(&info.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every loading of the libraries changes the state the UI compares.
    #[test]
    fn loading_libraries_changes_the_rev() {
        let before = rev();
        let _ = SymbolBook::load(&[]);
        assert!(rev() > before);
    }
}
