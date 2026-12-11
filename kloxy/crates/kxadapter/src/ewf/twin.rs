//! The kloxy twin of an EWF project: `<Name>.kxs` beside `<Name>.ewf`. A record in the twin, [`EwfLink`], says which EWF
//! project it belongs to, what every EWF file was at the last sync and which element is which in the two stores.
//! [`open_twin`] makes the twin when there is none and finds out whether the EWF project changed since; [`write_back`]
//! syncs the twin into the EWF project and saves it as EWF saves.

use kxewf::session::{Session, SymbolLookupFn};
use kxkxp::io;
use kxkxp::store::Project;
use kxmodel::edit::{FormDef, SymbolDef};
use kxsdk::sync::{sync, IdMap, Options};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The file of the link in the folder of the twin.
pub const LINK_FILE: &str = "ewf-link.json";

const LINK_FORMAT: &str = "kloxy-ewf-link";
const LINK_VERSION: u32 = 1;

/// What ties a twin to its EWF project.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EwfLink {
    pub format: String,
    pub version: u32,
    /// the EWF project, relative to the folder the twin lies in
    pub ewf: String,
    /// every EWF file (name relative to the project, `main.ewm`, `0102.ewd` …) as it was at the last sync
    pub hashes: BTreeMap<String, String>,
    /// the elements of the twin (source) and of the EWF project (target) in pairs
    pub ids: IdMap,
    /// the EWF project was copied before the first write; later writes make no copy
    #[serde(default)]
    pub backed_up: bool,
}

/// Where the twin of the EWF project at `ewf` lies.
pub fn twin_path(ewf: &Path) -> PathBuf {
    ewf.with_extension("kxs")
}

/// A short hash of bytes (FNV-1a with the length), enough to tell that a file changed.
fn hash(bytes: &[u8]) -> String {
    let h = bytes.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3));
    format!("{}-{h:016x}", bytes.len())
}

/// The hash of the main file and of every page file of the EWF project at `ewf`, by file name.
pub fn hash_files(ewf: &Path) -> Result<BTreeMap<String, String>, String> {
    let rd = std::fs::read_dir(ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
    let mut out = BTreeMap::new();
    for e in rd.flatten() {
        let name = e.file_name().to_string_lossy().to_string();
        let ext = e.path().extension().map(|x| x.to_string_lossy().to_ascii_lowercase());
        if e.path().is_file() && matches!(ext.as_deref(), Some("ewm" | "ewd")) {
            let bytes = std::fs::read(e.path()).map_err(|err| format!("{}: {err}", e.path().display()))?;
            out.insert(name, hash(&bytes));
        }
    }
    Ok(out)
}

impl EwfLink {
    /// The link of a twin whose EWF project is `ewf`: the files as they are now.
    fn new(ewf: &Path, ids: IdMap) -> Result<EwfLink, String> {
        let name = ewf.file_name().ok_or("Das EWF-Projekt hat keinen Namen.")?.to_string_lossy().to_string();
        Ok(EwfLink { format: LINK_FORMAT.into(), version: LINK_VERSION, ewf: name, hashes: hash_files(ewf)?, ids, backed_up: false })
    }

    /// The link kept in the twin folder `kxs`; `None` when the folder has none.
    pub fn read(kxs: &Path) -> Result<Option<EwfLink>, String> {
        let path = kxs.join(LINK_FILE);
        let Ok(text) = std::fs::read_to_string(&path) else { return Ok(None) };
        let link: EwfLink = serde_json::from_str(text.trim()).map_err(|e| format!("{}: {e}", path.display()))?;
        if link.format != LINK_FORMAT || link.version > LINK_VERSION {
            return Err(format!("{}: Verknüpfung in einem unbekannten Format.", path.display()));
        }
        Ok(Some(link))
    }

    /// Writes the link into the twin folder `kxs`.
    pub fn write(&self, kxs: &Path) -> Result<(), String> {
        let mut text = io::canonical(self);
        text.push('\n');
        io::write_if_changed(&kxs.join(LINK_FILE), &text).map(|_| ()).map_err(|e| format!("Die Verknüpfung mit dem EWF-Projekt liess sich nicht schreiben: {e}"))
    }

    /// The EWF project of the twin in folder `kxs`.
    pub fn ewf_of(&self, kxs: &Path) -> PathBuf {
        kxs.parent().unwrap_or(Path::new(".")).join(&self.ewf)
    }

    /// Are the EWF files the same as at the last sync?
    pub fn is_current(&self, kxs: &Path) -> bool {
        hash_files(&self.ewf_of(kxs)).is_ok_and(|now| now == self.hashes)
    }
}

/// How an open twin came about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TwinState {
    /// there was none: made from the EWF project
    Made,
    /// there was one and the EWF files are as at the last sync
    Reused,
    /// there was one, but the EWF files changed since the last sync (edited in MacSchema)
    ChangedOutside,
}

/// The kloxy project of an EWF project, opened.
pub struct Twin {
    pub project: Project,
    pub kxs: PathBuf,
    pub link: EwfLink,
    pub state: TwinState,
}

/// Opens the twin of the EWF project at `ewf`. Without a twin the project is converted and the link written (every
/// element paired with the one of the same id); a `.kxs` of that name that is no twin of it is left alone and refused.
pub fn open_twin(ewf: &Path, lookup: Option<SymbolLookupFn>) -> Result<Twin, String> {
    let kxs = twin_path(ewf);
    if !kxs.exists() {
        let mut s = Session::open(ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
        super::write_kxs(&mut s, &kxs)?;
        let mut project = super::open_kxs(&kxs, lookup)?;
        let link = EwfLink::new(ewf, IdMap::identity(&mut project))?;
        link.write(&kxs)?;
        return Ok(Twin { project, kxs, link, state: TwinState::Made });
    }
    let link = EwfLink::read(&kxs)?.filter(|l| Some(std::ffi::OsStr::new(&l.ewf)) == ewf.file_name());
    let Some(link) = link else {
        return Err(format!("{} gibt es schon und gehört nicht zu diesem EWF-Projekt.", kxs.display()));
    };
    let state = if link.is_current(&kxs) { TwinState::Reused } else { TwinState::ChangedOutside };
    Ok(Twin { project: super::open_kxs(&kxs, lookup)?, kxs, link, state })
}

/// What writing the twin back into the EWF project did.
#[derive(Clone, Debug, PartialEq)]
pub enum WriteBack {
    /// the EWF files changed since the last sync: nothing was written
    Outside,
    /// `saved`: the EWF project was written; `sheets`: how many sheets were touched; `left`: what the EWF project
    /// cannot keep or refused, one German line each
    Done { saved: bool, sheets: usize, left: Vec<String> },
}

/// Syncs the twin `project` into its EWF project and has EWF save it: only the sheets that changed are written, plus
/// what EWF derives. The link is updated. Nothing is written when the EWF files changed since the last sync.
pub fn write_back(project: &mut Project, link: &mut EwfLink, lookup: Option<SymbolLookupFn>) -> Result<WriteBack, String> {
    let kxs = project.folder.dir().to_path_buf();
    if !link.is_current(&kxs) {
        return Ok(WriteBack::Outside);
    }
    let ewf = link.ewf_of(&kxs);
    let mut s = Session::open(&ewf).map_err(|e| format!("{}: {e}", ewf.display()))?;
    s.symbol_lookup = lookup;
    s.router = Some(Arc::new(kxsdk::wiring::follow::Routing));
    for n in s.page_nums() {
        s.ensure_loaded(n).map_err(|e| format!("Blatt {n}: {e}"))?;
    }
    let symbols: HashMap<String, Arc<SymbolDef>> = project.folder.data.symbols.iter().filter_map(|r| Some((r.name.clone(), Arc::new(r.definition()?)))).collect();
    let form: Option<Arc<FormDef>> = project.folder.data.forms.iter().find_map(|f| f.definition()).map(Arc::new);
    let mut options = Options::new().with_symbols(|n| symbols.get(n).cloned().map(kxmodel::edit::Symbol::Defined));
    if let Some(f) = form {
        options = options.with_form(f);
    }
    let (ids, report) = sync(project, &mut s, std::mem::take(&mut link.ids), &options);
    link.ids = ids;
    let saved = s.is_dirty();
    if saved {
        if link.backed_up {
            s.mark_backed_up();
        }
        s.save().map_err(|e| format!("Das EWF-Projekt liess sich nicht speichern: {e}"))?;
        link.backed_up = true;
    }
    link.hashes = hash_files(&ewf)?;
    link.write(&kxs)?;
    let mut left: Vec<String> = report.remaining.iter().map(|d| d.to_string()).collect();
    left.extend(report.refused.iter().map(|r| format!("{}: {}", r.edit, r.error)));
    Ok(WriteBack::Done { saved, sheets: report.touched.len(), left })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hash_tells_files_apart_and_keeps_its_value() {
        assert_eq!(hash(b""), "0-cbf29ce484222325");
        assert_ne!(hash(b"a"), hash(b"b"));
        assert_ne!(hash(b"a"), hash(b"a "));
        assert_eq!(hash(b"abc"), hash(b"abc"));
    }

    #[test]
    fn the_twin_lies_beside_the_project() {
        assert_eq!(twin_path(Path::new("x/Halle.ewf")), Path::new("x/Halle.kxs"));
    }
}
