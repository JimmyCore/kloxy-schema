//! Local read copy of the catalog, for work without the network drive.
//!
//! Projects link directly to the catalog (no copy in the project). So that a project can still be
//! opened on a train or at the customer's, `Catalog::open_cached` keeps a copy of the last readable
//! state on the local disk:
//!
//! * folder reachable → read it (live), refresh the copy when something changed;
//! * folder not reachable (drive not connected) and a copy exists → show the copy, **read-only**
//!   (`offline_since()` tells since when; saving is refused with a clear message);
//! * neither → empty catalog (fresh start).
//!
//! The copy is one file per catalog folder: `<cache dir>/katalog-<hash of the folder path>.json`.
//! It never replaces a non-empty copy with an empty catalog (a mounted but empty folder is more
//! likely a wrong mount than a deleted catalog).

use crate::device_profile::DeviceProfile;
use crate::device_type::DeviceType;
use crate::model::{AggregateType, Product};
use crate::plant_type::PlantType;
use crate::store::{now_iso, Catalog};
use crate::typical::Typical;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Serialize, Deserialize)]
struct Snapshot {
    root: String,
    saved_at: String,
    types: Vec<AggregateType>,
    products: Vec<Product>,
    #[serde(default)]
    device_types: Vec<DeviceType>,
    #[serde(default)]
    plant_types: Vec<PlantType>,
    #[serde(default)]
    profiles: Vec<DeviceProfile>,
    #[serde(default)]
    typicals: Vec<Typical>,
}

/// FNV-1a over the folder path: stable name without a hash crate.
fn name_hash(s: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.to_lowercase().replace('\\', "/").trim_end_matches('/').bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn cache_file(root: &Path, cache_dir: &Path) -> PathBuf {
    cache_dir.join(format!("katalog-{}.json", name_hash(&root.to_string_lossy())))
}

fn read_snapshot(path: &Path) -> Option<Snapshot> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}

impl Catalog {
    /// Opens the catalog at `root`, with a local copy in `cache_dir` (see module docs).
    pub fn open_cached(root: &Path, cache_dir: &Path) -> Catalog {
        let file = cache_file(root, cache_dir);
        let mut c = Catalog::open(root);
        c.cache_dir = Some(cache_dir.to_path_buf());

        if root.is_dir() {
            refresh_copy(&c, &file);
            return c;
        }
        if let Some(s) = read_snapshot(&file) {
            c.types = s.types;
            c.products = s.products;
            c.device_types = s.device_types;
            c.plant_types = s.plant_types;
            c.profiles = s.profiles;
            c.typicals = s.typicals;
            c.offline = Some(s.saved_at);
        }
        c
    }
}

fn refresh_copy(c: &Catalog, file: &Path) {
    let old = read_snapshot(file);
    let nothing = c.types.is_empty() && c.products.is_empty() && c.device_types.is_empty() && c.plant_types.is_empty() && c.profiles.is_empty() && c.typicals.is_empty();
    if nothing
        && old.as_ref().is_some_and(|o| !o.types.is_empty() || !o.products.is_empty() || !o.device_types.is_empty() || !o.plant_types.is_empty() || !o.profiles.is_empty() || !o.typicals.is_empty())
    {
        return;
    }
    let same = |a: &Snapshot| {
        serde_json::to_value((&a.types, &a.products, &a.device_types, &a.plant_types, &a.profiles, &a.typicals)).ok()
            == serde_json::to_value((&c.types, &c.products, &c.device_types, &c.plant_types, &c.profiles, &c.typicals)).ok()
    };
    if old.as_ref().is_some_and(same) {
        return;
    }
    let snap = Snapshot {
        root: c.root().to_string_lossy().to_string(),
        saved_at: now_iso(),
        types: c.types.clone(),
        products: c.products.clone(),
        device_types: c.device_types.clone(),
        plant_types: c.plant_types.clone(),
        profiles: c.profiles.clone(),
        typicals: c.typicals.clone(),
    };
    let Ok(text) = serde_json::to_string(&snap) else { return };
    // a copy that cannot be written is not worth an error: it only means no offline reading later
    if let Some(dir) = file.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let tmp = file.with_extension("json.tmp~");
    if std::fs::write(&tmp, text).is_ok() {
        let _ = std::fs::rename(&tmp, file);
    }
}
