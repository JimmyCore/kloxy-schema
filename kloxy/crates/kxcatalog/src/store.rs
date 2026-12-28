//! The catalog folder: loading, saving, change log.
//!
//! ```text
//! Katalog/
//!   aggregattypen/<id>.json
//!   produkte/<id>.json
//!   aenderungen.log        one line per save: when, who, kind, id, vOld->vNew, status, note
//! ```
//!
//! * Written atomically (temp file, rename), like the project sidecar.
//! * An OS file lock serializes writers. A save names the version it started
//!   from, and is refused when the file on disk has moved on (`SaveError::Conflict`).
//! * Entries in use are deprecated, not deleted; an unused product can be removed for good
//!   (`remove_product`, logged as `v<old>->v0`).

use crate::device_profile::DeviceProfile;
use crate::device_type::DeviceType;
use crate::model::*;
use crate::plant_type::PlantType;
use crate::typical::Typical;
use std::io::Write;
use std::path::{Path, PathBuf};

pub(crate) trait FileEntry: Entry + serde::Serialize + serde::de::DeserializeOwned {
    const DIR: &'static str;
    const KIND: &'static str;
}

impl FileEntry for AggregateType {
    const DIR: &'static str = "aggregattypen";
    const KIND: &'static str = "aggregattyp";
}

impl FileEntry for Typical {
    const DIR: &'static str = "bausteine";
    const KIND: &'static str = "baustein";
}

impl FileEntry for Product {
    const DIR: &'static str = "produkte";
    const KIND: &'static str = "produkt";
}

impl FileEntry for DeviceType {
    const DIR: &'static str = "geraetetypen";
    const KIND: &'static str = "geraetetyp";
}

impl FileEntry for DeviceProfile {
    const DIR: &'static str = "geraeteprofile";
    const KIND: &'static str = "geraeteprofil";
}

impl FileEntry for PlantType {
    const DIR: &'static str = "anlagentypen";
    const KIND: &'static str = "anlagentyp";
}

/// Who saves (name of the person, shown in the log).
#[derive(Clone, Debug)]
pub struct Author(pub String);

#[derive(Debug, PartialEq)]
pub enum SaveError {
    /// id empty or with characters that do not belong in a file name
    BadId(String),
    /// the file on disk has another version than the one the editor started from
    Conflict {
        on_disk: u32,
        expected: Option<u32>,
    },
    Io(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SaveError::BadId(id) => write!(f, "Ungültige Kennung „{id}“ (erlaubt: a–z, 0–9, Punkt, Strich, Unterstrich)."),
            SaveError::Conflict { on_disk, expected } => match expected {
                Some(e) => write!(f, "Der Eintrag wurde inzwischen geändert (Stand {on_disk}, bearbeitet wurde Stand {e}). Bitte neu laden."),
                None => write!(f, "Ein Eintrag mit dieser Kennung gibt es schon (Stand {on_disk})."),
            },
            SaveError::Io(e) => write!(f, "Katalog nicht beschreibbar: {e}"),
        }
    }
}

/// One line of the change log.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub when: String,
    pub who: String,
    pub kind: String,
    pub id: String,
    pub from: u32,
    pub to: u32,
    pub status: String,
    pub note: String,
}

/// The opened catalog (everything in memory; files are read on `open` and `reload`).
#[derive(Clone)]
pub struct Catalog {
    pub(crate) root: PathBuf,
    pub types: Vec<AggregateType>,
    pub products: Vec<Product>,
    pub device_types: Vec<DeviceType>,
    pub plant_types: Vec<PlantType>,
    pub profiles: Vec<DeviceProfile>,
    pub typicals: Vec<Typical>,
    /// files that could not be read (name, reason): shown, never fatal
    pub problems: Vec<String>,
    /// `Some(time of the copy)` when the catalog folder was not reachable and the local copy is shown
    /// (see `cache.rs`); such a catalog is read-only
    pub(crate) offline: Option<String>,
    /// where the local copy lives (`None` = no copy is kept)
    pub(crate) cache_dir: Option<PathBuf>,
}

/// Open one snapshot for a command. Concrete file operations stay behind this boundary.
pub fn company(root: &Path) -> impl crate::repository::CompanyCatalog + use<> {
    Catalog::open(root)
}

impl Catalog {
    /// Write immutable catalogue records to a fresh staging directory, preserving versions.
    pub fn export_selection(&self, dir: &Path, products: &std::collections::BTreeSet<&str>, typicals: &std::collections::BTreeSet<&str>) -> Result<(), String> {
        fn write<T: FileEntry>(dir: &Path, items: &[T], selected: &std::collections::BTreeSet<&str>) -> Result<(), String> {
            use std::io::Write;
            if selected.is_empty() {
                return Ok(());
            }
            let path = dir.join(T::DIR);
            std::fs::create_dir(&path).map_err(|e| e.to_string())?;
            let mut count = 0;
            for item in items {
                let id = &item.meta().id;
                if !selected.contains(id.as_str()) {
                    continue;
                }
                if !valid_id(id) {
                    return Err("Ungültige Katalogkennung.".into());
                }
                let mut file = std::fs::File::create_new(path.join(format!("{id}.json"))).map_err(|e| e.to_string())?;
                let bytes = serde_json::to_vec(item).map_err(|e| e.to_string())?;
                file.write_all(&bytes).map_err(|e| e.to_string())?;
                count += 1;
            }
            if count != selected.len() {
                return Err("Katalogauswahl unvollständig.".into());
            }
            Ok(())
        }
        write(dir, &self.products, products)?;
        write(dir, &self.typicals, typicals)
    }

    /// Reads the catalog at `root`. A missing folder is an empty catalog.
    pub fn open(root: &Path) -> Catalog {
        let mut c = Catalog {
            root: root.to_path_buf(),
            types: Vec::new(),
            products: Vec::new(),
            device_types: Vec::new(),
            plant_types: Vec::new(),
            profiles: Vec::new(),
            typicals: Vec::new(),
            problems: Vec::new(),
            offline: None,
            cache_dir: None,
        };
        c.load_from_folder();
        c
    }

    /// `Some(time)` when this is the local copy from `time` (folder not reachable): reading works, saving does not.
    pub fn offline_since(&self) -> Option<&str> {
        self.offline.as_deref()
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn writable(&self) -> Result<(), SaveError> {
        match &self.offline {
            Some(t) => Err(SaveError::Io(format!(
                "Der Katalog ist gerade nicht erreichbar, angezeigt wird die lokale Kopie vom {t}. Speichern ist erst wieder möglich, wenn der Katalogordner erreichbar ist."
            ))),
            None => Ok(()),
        }
    }

    pub fn reload(&mut self) {
        if let Some(dir) = self.cache_dir.clone() {
            // with a local copy: look at the real folder again (it may be back), else keep the copy
            *self = Catalog::open_cached(&self.root.clone(), &dir);
            return;
        }
        self.load_from_folder();
    }

    pub(crate) fn load_from_folder(&mut self) {
        self.problems.clear();
        self.types = load_dir::<AggregateType>(&self.root, &mut self.problems);
        self.products = load_dir::<Product>(&self.root, &mut self.problems);
        self.device_types = load_dir::<DeviceType>(&self.root, &mut self.problems);
        self.plant_types = load_dir::<PlantType>(&self.root, &mut self.problems);
        self.profiles = load_dir::<DeviceProfile>(&self.root, &mut self.problems);
        self.typicals = load_dir::<Typical>(&self.root, &mut self.problems);
    }

    pub fn aggregate_type(&self, id: &str) -> Option<&AggregateType> {
        self.types.iter().find(|t| t.meta.id == id)
    }

    /// The type to offer for an AKS code: released first, then draft; deprecated ones only as a last resort.
    pub fn type_for_code(&self, code: &str) -> Option<&AggregateType> {
        let rank = |s: Status| match s {
            Status::Released => 0,
            Status::Draft => 1,
            Status::Deprecated => 2,
        };
        self.types.iter().filter(|t| t.code == code).min_by_key(|t| rank(t.meta.status))
    }

    /// Types for new work: released ones; when nothing is released yet, the drafts (so a fresh catalog is usable).
    pub fn offered_types(&self) -> Vec<&AggregateType> {
        let rel: Vec<&AggregateType> = self.types.iter().filter(|t| t.meta.status == Status::Released).collect();
        if rel.is_empty() {
            self.types.iter().filter(|t| t.meta.status == Status::Draft).collect()
        } else {
            rel
        }
    }

    /// Id for a new aggregate type: `aggr.pu`, or `aggr.pu-<name>` when that is taken (variant of a code).
    pub fn suggest_type_id(&self, code: &str, name: &str) -> String {
        let base = format!("aggr.{}", code.trim().to_lowercase());
        let base = if crate::model::valid_id(&base) { base } else { crate::import::entry_id("aggr", "", code) };
        if self.aggregate_type(&base).is_none() && base.len() > 5 {
            return base;
        }
        let tail = crate::import::product_id("", name);
        let tail = tail.trim_start_matches("prod.");
        let first = if base.is_empty() {
            format!("aggr.{tail}")
        } else if tail.is_empty() {
            format!("{base}-2")
        } else {
            format!("{base}-{tail}")
        };
        crate::model::available_id(&first, |id| self.aggregate_type(id).is_some())
    }

    pub fn product(&self, id: &str) -> Option<&Product> {
        self.products.iter().find(|p| p.meta.id == id)
    }

    pub fn plant_type(&self, id: &str) -> Option<&PlantType> {
        self.plant_types.iter().find(|t| t.meta.id == id)
    }

    pub fn device_profile(&self, id: &str) -> Option<&DeviceProfile> {
        self.profiles.iter().find(|t| t.meta.id == id)
    }

    pub fn typical(&self, id: &str) -> Option<&Typical> {
        self.typicals.iter().find(|t| t.meta.id == id)
    }

    /// The typicals for new work: released ones; when nothing is released yet, the drafts. Deprecated ones are left out.
    pub fn offered_typicals(&self) -> Vec<&Typical> {
        let rel: Vec<&Typical> = self.typicals.iter().filter(|t| t.meta.status == Status::Released).collect();
        if rel.is_empty() {
            self.typicals.iter().filter(|t| t.meta.status == Status::Draft).collect()
        } else {
            rel
        }
    }

    /// Plant types for new work: released ones; when nothing is released yet, the drafts.
    pub fn offered_plant_types(&self) -> Vec<&PlantType> {
        let rel: Vec<&PlantType> = self.plant_types.iter().filter(|t| t.meta.status == Status::Released).collect();
        if rel.is_empty() {
            self.plant_types.iter().filter(|t| t.meta.status == Status::Draft).collect()
        } else {
            rel
        }
    }

    /// Saves a new or changed plant type. `expected`: version the editor started from (`None` = new entry).
    pub fn save_plant_type(&mut self, mut t: PlantType, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut t, expected, who, note)?;
        let v = t.meta.version;
        match self.plant_types.iter_mut().find(|x| x.meta.id == t.meta.id) {
            Some(x) => *x = t,
            None => {
                self.plant_types.push(t);
                self.plant_types.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }
        Ok(v)
    }

    /// Saves a new or changed typical. `expected`: version the editor started from (`None` = new entry).
    pub fn save_typical(&mut self, mut t: Typical, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut t, expected, who, note)?;
        let v = t.meta.version;
        match self.typicals.iter_mut().find(|x| x.meta.id == t.meta.id) {
            Some(x) => *x = t,
            None => {
                self.typicals.push(t);
                self.typicals.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }
        Ok(v)
    }

    /// Saves a new or changed device profile. `expected`: version the editor started from (`None` = new entry).
    pub fn save_device_profile(&mut self, mut t: DeviceProfile, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut t, expected, who, note)?;
        let v = t.meta.version;
        match self.profiles.iter_mut().find(|x| x.meta.id == t.meta.id) {
            Some(x) => *x = t,
            None => {
                self.profiles.push(t);
                self.profiles.sort_by(|a, b| a.name.cmp(&b.name));
            }
        }
        Ok(v)
    }

    pub fn device_type(&self, id: &str) -> Option<&DeviceType> {
        self.device_types.iter().find(|t| t.meta.id == id)
    }

    /// The device type of an article by its type designation (`maker` narrows when given): released before draft,
    /// deprecated last.
    pub fn device_type_for(&self, maker: &str, typ: &str) -> Option<&DeviceType> {
        crate::device_type::find(&self.device_types, maker, typ)
    }

    /// Saves a new or changed device type. `expected`: version the editor started from (`None` = new entry).
    pub fn save_device_type(&mut self, mut t: DeviceType, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut t, expected, who, note)?;
        let v = t.meta.version;
        match self.device_types.iter_mut().find(|x| x.meta.id == t.meta.id) {
            Some(x) => *x = t,
            None => {
                self.device_types.push(t);
                self.device_types.sort_by(|a, b| (a.maker.as_str(), a.typ.as_str()).cmp(&(b.maker.as_str(), b.typ.as_str())));
            }
        }
        Ok(v)
    }

    /// Saves a new or changed aggregate type. `expected`: version the editor started from (`None` = new entry).
    /// Returns the new version.
    pub fn save_type(&mut self, mut t: AggregateType, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut t, expected, who, note)?;
        let v = t.meta.version;
        match self.types.iter_mut().find(|x| x.meta.id == t.meta.id) {
            Some(x) => *x = t,
            None => {
                self.types.push(t);
                self.types.sort_by(|a, b| (a.code.as_str(), a.meta.id.as_str()).cmp(&(b.code.as_str(), b.meta.id.as_str())));
            }
        }
        Ok(v)
    }

    pub fn save_product(&mut self, mut p: Product, expected: Option<u32>, who: &Author, note: &str) -> Result<u32, SaveError> {
        self.writable()?;
        save_entry(&self.root, &mut p, expected, who, note)?;
        let v = p.meta.version;
        match self.products.iter_mut().find(|x| x.meta.id == p.meta.id) {
            Some(x) => *x = p,
            None => {
                self.products.push(p);
                self.products.sort_by(|a, b| (a.maker.as_str(), a.typ.as_str()).cmp(&(b.maker.as_str(), b.typ.as_str())));
            }
        }
        Ok(v)
    }

    /// Removes a product for good: deletes its file and writes a log line `v<old>->v0`. `expected`: the version the caller
    /// saw (another person may have saved since: then nothing is removed).
    pub fn remove_product(&mut self, id: &str, expected: Option<u32>, who: &Author, note: &str) -> Result<(), SaveError> {
        self.writable()?;
        if !valid_id(id) {
            return Err(SaveError::BadId(id.into()));
        }
        let path = self.root.join(Product::DIR).join(format!("{id}.json"));
        let _guard = lock_directory(&self.root.join(Product::DIR)).map_err(|e| SaveError::Io(e.to_string()))?;
        let on_disk = disk_version(&path)?;
        let Some(from) = on_disk else { return Err(SaveError::BadId(id.into())) };
        if expected.is_some_and(|e| e != from) {
            return Err(SaveError::Conflict { on_disk: from, expected });
        }
        let status = self.product(id).map(|p| p.meta.status).unwrap_or(Status::Draft);
        std::fs::remove_file(&path).map_err(|x| SaveError::Io(x.to_string()))?;
        self.products.retain(|p| p.meta.id != id);
        let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
        let line = format!("{}\t{}\t{}\t{}\tv{}->v0\t{:?}\t{}\n", now_iso(), clean(&who.0), Product::KIND, id, from, status, clean(note));
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.root.join(LOG)) {
            let _ = f.write_all(line.as_bytes());
        }
        Ok(())
    }

    /// Changes the status of an aggregate type (release, deprecate). Counts as a save.
    pub fn set_type_status(&mut self, id: &str, status: Status, successor: Option<String>, who: &Author) -> Result<u32, SaveError> {
        let Some(mut t) = self.aggregate_type(id).cloned() else { return Err(SaveError::BadId(id.into())) };
        let v = t.meta.version;
        t.meta.status = status;
        t.meta.successor = successor;
        self.save_type(t, Some(v), who, &format!("Status: {}", status.label()))
    }

    /// Log lines of one entry with a target version above `after` (what changed since a project last saw it).
    pub fn changes(&self, id: &str, after: u32) -> Vec<Change> {
        self.log().into_iter().filter(|c| c.id == id && c.to > after).collect()
    }

    pub fn log(&self) -> Vec<Change> {
        let Ok(t) = std::fs::read_to_string(self.root.join(LOG)) else { return Vec::new() };
        t.lines().filter_map(parse_log_line).collect()
    }

    /// Creates the folders and writes the starting content, when there are no aggregate types yet.
    /// Returns how many were written.
    pub fn init_with_seed(root: &Path, who: &Author) -> Result<usize, SaveError> {
        let mut c = Catalog::open(root);
        if !c.types.is_empty() {
            return Ok(0);
        }
        let mut n = 0;
        for t in crate::seed::default_types() {
            c.save_type(t, None, who, "Startinhalt")?;
            n += 1;
        }
        Ok(n)
    }
}

const LOG: &str = "aenderungen.log";

/// Only the device types of the catalog at `root`, for readers that need nothing else. Unreadable files are left out.
pub fn device_types(root: &Path) -> impl crate::repository::DeviceTypes + use<> {
    struct Snapshot(Vec<DeviceType>);
    impl crate::repository::DeviceTypes for Snapshot {
        fn device_types(&self) -> &[DeviceType] {
            &self.0
        }
    }
    Snapshot(load_dir::<DeviceType>(root, &mut Vec::new()))
}

fn load_dir<T: FileEntry>(root: &Path, problems: &mut Vec<String>) -> Vec<T> {
    let dir = root.join(T::DIR);
    let Ok(rd) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|e| e == "json").unwrap_or(false)).collect();
    files.sort();
    let mut out: Vec<T> = Vec::new();
    for f in files {
        let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        match std::fs::read_to_string(&f).map_err(|e| e.to_string()).and_then(|s| serde_json::from_str::<T>(&s).map_err(|e| e.to_string())) {
            Ok(e) => {
                if f.file_stem().map(|s| s.to_string_lossy() != e.meta().id.as_str()).unwrap_or(true) {
                    problems.push(format!("{}/{name}: Dateiname und Kennung „{}“ passen nicht zusammen", T::DIR, e.meta().id));
                } else if out.iter().any(|o| o.meta().id == e.meta().id) {
                    problems.push(format!("{}/{name}: Kennung doppelt", T::DIR));
                } else {
                    out.push(e);
                }
            }
            Err(e) => problems.push(format!("{}/{name}: {e}", T::DIR)),
        }
    }
    out
}

/// Only an absent file is a new entry. Reading corrupt data must never permit overwriting it.
/// Keep the lock file in place so every writer locks the same file even after a crash.
/// The operating system releases the lock when the handle closes.
pub fn lock_directory(dir: &Path) -> std::io::Result<std::fs::File> {
    std::fs::create_dir_all(dir)?;
    let file = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(".kx-write.lock"))?;
    file.lock()?;
    Ok(file)
}

fn disk_version(path: &Path) -> Result<Option<u32>, SaveError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(SaveError::Io(e.to_string())),
    };
    serde_json::from_slice::<Meta>(&bytes).map(|meta| Some(meta.version)).map_err(|e| SaveError::Io(e.to_string()))
}

fn save_entry<T: FileEntry>(root: &Path, e: &mut T, expected: Option<u32>, who: &Author, note: &str) -> Result<(), SaveError> {
    let id = e.meta().id.clone();
    if !valid_id(&id) {
        return Err(SaveError::BadId(id));
    }
    let dir = root.join(T::DIR);
    let path = dir.join(format!("{id}.json"));
    let _guard = lock_directory(&dir).map_err(|e| SaveError::Io(e.to_string()))?;
    // version on disk right now (not the one loaded earlier: another person may have saved)
    let on_disk = disk_version(&path)?;
    if on_disk != expected {
        return Err(SaveError::Conflict { on_disk: on_disk.unwrap_or(0), expected });
    }
    let from = on_disk.unwrap_or(0);
    let m = e.meta_mut();
    m.version = from + 1;
    m.changed_at = now_iso();
    m.changed_by = who.0.clone();
    let text = serde_json::to_string_pretty(&*e).map_err(|x| SaveError::Io(x.to_string()))?;
    let tmp = dir.join(format!("{id}.json.tmp~"));
    std::fs::write(&tmp, text).map_err(|x| SaveError::Io(x.to_string()))?;
    std::fs::rename(&tmp, &path).map_err(|x| SaveError::Io(x.to_string()))?;
    let m = e.meta();
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], " ");
    let line = format!("{}\t{}\t{}\t{}\tv{}->v{}\t{:?}\t{}\n", m.changed_at, clean(&m.changed_by), T::KIND, m.id, from, m.version, m.status, clean(note));
    // a missing log line must not undo a saved entry: ignore write errors of the log
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(root.join(LOG)) {
        let _ = f.write_all(line.as_bytes());
    }
    Ok(())
}

fn parse_log_line(l: &str) -> Option<Change> {
    let p: Vec<&str> = l.split('\t').collect();
    if p.len() < 6 {
        return None;
    }
    let (a, b) = p[4].strip_prefix('v')?.split_once("->v")?;
    Some(Change {
        when: p[0].into(),
        who: p[1].into(),
        kind: p[2].into(),
        id: p[3].into(),
        from: a.parse().ok()?,
        to: b.parse().ok()?,
        status: p[5].into(),
        note: p.get(6).copied().unwrap_or("").into(),
    })
}

/// Current time, UTC, `2026-11-17T09:30:00Z` (no date crate needed).
pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    iso_from_unix(secs)
}

pub(crate) fn iso_from_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    // civil date from days since 1970-01-01 (Howard Hinnant)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, rem % 3600 / 60, rem % 60)
}

#[cfg(test)]
mod tests {
    use super::iso_from_unix;

    #[test]
    fn iso_time_is_correct() {
        assert_eq!(iso_from_unix(0), "1970-01-01T00:00:00Z");
        assert_eq!(iso_from_unix(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(iso_from_unix(1_794_000_000 + 3_661), iso_from_unix(1_794_003_661));
        assert_eq!(iso_from_unix(1_700_000_000), "2023-11-14T22:13:20Z");
    }
}
