//! The files of the company folder that belong to the standard, and their fingerprints.
//!
//! A version of the standard is more than its values: the profile, the pipeline, the forms, the sheet templates and the
//! list definitions of the company define it too. The standard records a fingerprint of each at every version, so a file
//! someone changed by hand shows as a change of its own.

use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::{Change, ChangeKind, Standard};
use std::collections::BTreeMap;
use std::path::Path;

/// Single files of the company folder: the profile and the pipeline.
const SINGLE: [&str; 2] = [kxsdk::api::files::COMPANY_FILE, crate::check::pipeline::FILE];

/// Folders whose files all belong: forms, sheet templates, list definitions.
pub(super) const FOLDERS: [&str; 3] = ["Formulare", "Vorlagen", kxdocs::lists::FOLDER];

/// Fingerprint of file contents: FNV-1a over the bytes, 16 hex digits. Not secret, only to see that something changed.
pub fn fingerprint(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn walk(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.ends_with('~') || name.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            walk(root, &p, out);
        } else if let Ok(rel) = p.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

/// The paths (with `/`, relative to the company folder) of the files that belong to the standard, in order.
pub fn paths(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = SINGLE.iter().filter(|f| dir.join(f).is_file()).map(|f| f.to_string()).collect();
    if let Some(logo) = CompanyProfile::load(dir).and_then(|p| p.logo_image).filter(|l| !l.contains(['/', '\\']) && dir.join(l).is_file()) {
        out.push(logo);
    }
    for f in FOLDERS {
        walk(dir, &dir.join(f), &mut out);
    }
    out.sort();
    out.dedup();
    out
}

/// Fingerprint of every file that belongs to the standard, by path.
pub fn tracked(dir: &Path) -> BTreeMap<String, String> {
    paths(dir).into_iter().filter_map(|p| std::fs::read(dir.join(&p)).ok().map(|b| (p, fingerprint(&b)))).collect()
}

/// What differs between two sets of fingerprints, as changes of kind file: new, changed or gone.
pub fn between(old: &BTreeMap<String, String>, new: &BTreeMap<String, String>) -> Vec<Change> {
    let value = |h: Option<&String>| h.map(|h| serde_json::Value::String(h.clone()));
    let keys: std::collections::BTreeSet<&String> = old.keys().chain(new.keys()).collect();
    keys.into_iter().filter(|k| old.get(*k) != new.get(*k)).map(|k| Change { key: k.clone(), kind: ChangeKind::File, old: value(old.get(k)), new: value(new.get(k)) }).collect()
}

/// Notes files that someone changed outside the program as a new version of the standard. A standard that never recorded
/// its files only records them now. Nothing is written without a standard file; the new version number, when there is one.
pub fn sync(dir: &Path) -> Result<Option<u32>, String> {
    let Some(mut std) = Standard::try_load(dir).map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))? else { return Ok(None) };
    let now = tracked(dir);
    if std.files == now {
        return Ok(None);
    }
    if std.files.is_empty() && std.log.iter().all(|l| l.changes.is_empty()) {
        // an older standard: its files are the baseline
        std.files = now;
        std.write(dir).map_err(|e| e.to_string())?;
        return Ok(None);
    }
    let changes = between(&std.files, &now);
    let note = match changes.as_slice() {
        [c] => format!(
            "Datei {}: {}",
            c.key,
            if c.old.is_none() {
                "neu"
            } else if c.new.is_none() {
                "entfernt"
            } else {
                "geändert"
            }
        ),
        c => format!("{} Dateien geändert", c.len()),
    };
    let expected = std.version;
    std.files = now;
    std.save_logged(dir, expected, &note, &kxmodel::form::today(), &super::author(), changes).map(Some).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fingerprint_follows_the_bytes() {
        assert_eq!(fingerprint(b"abc"), fingerprint(b"abc"));
        assert_ne!(fingerprint(b"abc"), fingerprint(b"abd"));
        assert_eq!(fingerprint(b"").len(), 16);
    }

    #[test]
    fn what_changed_between_two_sets_is_new_changed_or_gone() {
        let a: BTreeMap<String, String> = [("a".into(), "1".into()), ("b".into(), "2".into())].into();
        let b: BTreeMap<String, String> = [("b".into(), "3".into()), ("c".into(), "4".into())].into();
        let c = between(&a, &b);
        assert_eq!(c.iter().map(|c| (c.key.as_str(), c.old.is_some(), c.new.is_some())).collect::<Vec<_>>(), [("a", true, false), ("b", true, true), ("c", false, true)]);
    }
}
