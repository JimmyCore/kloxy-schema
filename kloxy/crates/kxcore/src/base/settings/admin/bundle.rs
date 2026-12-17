//! A whole company standard as one file, to hand to another company folder or another machine.
//!
//! The file (`.kxstd`) is: the eight bytes `KXSTD001`, the length of the manifest as four bytes (little endian), the manifest
//! as JSON, then the contents of all files one after the other, compressed. The manifest names format, company, version,
//! author, date and every file with its size and fingerprint, so a broken or foreign file is refused before anything is
//! written. Import adds what the file holds as a new version of the standard; files of the company the file does not have stay.

use super::super::cx::CompanyData;
use super::{changes, files};
use kxsdk::api::standard::company::CompanyProfile;
use kxsdk::api::standard::drawing::{Change, Standard};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Extension of a standard kept as a file.
pub const EXTENSION: &str = "kxstd";

const MAGIC: &[u8; 8] = b"KXSTD001";

/// The value of `format` in the manifest.
pub const FORMAT: &str = "kloxy-company-standard";

/// The version of the file format this program writes and reads.
pub const VERSION: u32 = 1;

const MAX_MANIFEST: usize = 4 * 1024 * 1024;
const MAX_TOTAL: usize = 256 * 1024 * 1024;
const MAX_FILES: usize = 5000;

/// The path of the standard file inside the file.
const STANDARD_PATH: &str = "Standard/standard.json";

/// A file in the bundle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    /// path below the company folder, with `/`
    pub path: String,
    pub size: u64,
    pub hash: String,
}

/// What the file says about itself.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    pub format: String,
    pub version: u32,
    /// the name of the company that made it
    pub company: String,
    /// the version of the standard it holds
    pub standard_version: u32,
    pub author: String,
    pub date: String,
    pub files: Vec<Entry>,
}

/// What an import did.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Imported {
    /// the version of the standard in the folder now
    pub version: u32,
    /// files written (new or changed)
    pub files: usize,
    /// changes of settings and locks the version logged
    pub changes: usize,
    pub from: Manifest,
}

fn broken(why: &str) -> String {
    format!("Die Standarddatei ist beschädigt: {why}.")
}

/// A path inside the file that may be written to the company folder: a file the standard owns, nothing outside the folder.
fn allowed(path: &str) -> bool {
    if path.is_empty() || path.starts_with('/') || path.contains(['\\', ':']) || path.chars().any(char::is_control) || path.split('/').any(|p| p.is_empty() || p == "." || p == "..") {
        return false;
    }
    path == STANDARD_PATH
        || path == kxsdk::api::files::COMPANY_FILE
        || path == crate::check::pipeline::FILE
        || (!path.contains('/') && path.to_lowercase().ends_with(".png"))
        || files::FOLDERS.iter().any(|f| path.starts_with(&format!("{f}/")))
}

/// The company profile with the paths below the company folder written relative to it, so the file works elsewhere.
fn relative_profile(bytes: &[u8], dir: &Path) -> Vec<u8> {
    let Ok(mut p) = serde_json::from_slice::<CompanyProfile>(bytes) else { return bytes.to_vec() };
    let rel = |f: &mut Option<PathBuf>| {
        if let Some(r) = f.as_ref().and_then(|f| f.strip_prefix(dir).ok()).map(|r| PathBuf::from(r.to_string_lossy().replace('\\', "/"))) {
            *f = Some(r);
        }
    };
    rel(&mut p.form);
    for r in &mut p.sheet_types {
        rel(&mut r.form);
    }
    serde_json::to_vec_pretty(&p).unwrap_or_else(|_| bytes.to_vec())
}

/// The profile with relative paths made absolute below `dir`.
fn absolute_profile(bytes: &[u8], dir: &Path) -> Result<Vec<u8>, String> {
    let mut p: CompanyProfile = serde_json::from_slice(bytes).map_err(|e| broken(&format!("das Firmenprofil ist nicht lesbar ({e})")))?;
    let abs = |f: &mut Option<PathBuf>| {
        if let Some(r) = f.as_ref().filter(|f| f.is_relative() && !f.as_os_str().is_empty()) {
            *f = Some(dir.join(r));
        }
    };
    abs(&mut p.form);
    for r in &mut p.sheet_types {
        abs(&mut r.form);
    }
    serde_json::to_vec_pretty(&p).map_err(|e| e.to_string())
}

/// The company folder `dir` as one file.
pub fn export(dir: &Path) -> Result<Vec<u8>, String> {
    let _ = files::sync(dir);
    let standard = Standard::try_load(dir).map_err(|e| format!("Der Firmenstandard ist nicht lesbar: {e}"))?.ok_or("Die Firma hat noch keinen Standard, den man weitergeben könnte.")?;
    let mut parts: Vec<Part> = Vec::new();
    let mut plain = standard.clone();
    plain.log.clear();
    plain.files.clear();
    parts.push((STANDARD_PATH.to_string(), serde_json::to_vec_pretty(&plain).map_err(|e| e.to_string())?));
    for p in files::paths(dir) {
        let bytes = std::fs::read(dir.join(&p)).map_err(|e| format!("{p}: {e}"))?;
        parts.push((p.clone(), if p == kxsdk::api::files::COMPANY_FILE { relative_profile(&bytes, dir) } else { bytes }));
    }
    let company = CompanyProfile::load(dir).and_then(|p| p.attributes.into_iter().find(|a| a.label == "Firma").map(|a| a.value)).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| "Firma".into());
    let manifest = Manifest {
        format: FORMAT.into(),
        version: VERSION,
        company,
        standard_version: standard.version,
        author: super::author(),
        date: kxmodel::form::today(),
        files: parts.iter().map(|(p, b)| Entry { path: p.clone(), size: b.len() as u64, hash: files::fingerprint(b) }).collect(),
    };
    let head = serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?;
    let body: Vec<u8> = parts.into_iter().flat_map(|(_, b)| b).collect();
    let mut out = MAGIC.to_vec();
    out.extend_from_slice(&(head.len() as u32).to_le_bytes());
    out.extend_from_slice(&head);
    out.extend_from_slice(&miniz_oxide::deflate::compress_to_vec_zlib(&body, 6));
    Ok(out)
}

/// A file of a standard file: its path and its bytes.
pub type Part = (String, Vec<u8>);

/// The manifest and the contents of every file of a standard file, checked: format, sizes, fingerprints, paths.
pub fn read(bytes: &[u8]) -> Result<(Manifest, Vec<Part>), String> {
    if bytes.len() < 12 || &bytes[..8] != MAGIC {
        return Err("Das ist keine Standarddatei von kloxy.".into());
    }
    let len = u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize;
    if len > MAX_MANIFEST || bytes.len() < 12 + len {
        return Err(broken("das Verzeichnis fehlt oder ist zu gross"));
    }
    let manifest: Manifest = serde_json::from_slice(&bytes[12..12 + len]).map_err(|e| broken(&format!("das Verzeichnis ist nicht lesbar ({e})")))?;
    if manifest.format != FORMAT {
        return Err("Das ist keine Standarddatei von kloxy.".into());
    }
    if manifest.version > VERSION {
        return Err(format!("Die Standarddatei hat das Format {}, dieses Programm liest bis Format {VERSION}. Bitte kloxy aktualisieren.", manifest.version));
    }
    if manifest.files.len() > MAX_FILES {
        return Err(broken("zu viele Dateien"));
    }
    let total: u64 = manifest.files.iter().map(|f| f.size).sum();
    if total > MAX_TOTAL as u64 {
        return Err(broken("zu gross"));
    }
    let body = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&bytes[12 + len..], total as usize + 1).map_err(|_| broken("der Inhalt lässt sich nicht entpacken"))?;
    if body.len() as u64 != total {
        return Err(broken("der Inhalt hat nicht die angegebene Grösse"));
    }
    let mut at = 0usize;
    let mut out = Vec::new();
    for f in &manifest.files {
        if !allowed(&f.path) {
            return Err(format!("Die Standarddatei enthält eine Datei, die nicht dazugehört: {}.", f.path.chars().take(80).collect::<String>()));
        }
        let part = &body[at..at + f.size as usize];
        at += f.size as usize;
        if files::fingerprint(part) != f.hash {
            return Err(broken(&format!("{} ist verändert", f.path)));
        }
        out.push((f.path.clone(), part.to_vec()));
    }
    if !out.iter().any(|(p, _)| p == STANDARD_PATH) {
        return Err(broken("der Standard fehlt"));
    }
    Ok((manifest, out))
}

fn write_file(dir: &Path, path: &str, bytes: &[u8]) -> Result<bool, String> {
    let target = dir.join(path);
    if std::fs::read(&target).is_ok_and(|old| old == bytes) {
        return Ok(false);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let tmp = target.with_extension("tmp~");
    std::fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("{}: {e}", target.display()))?;
    Ok(true)
}

/// Takes a standard file into the company folder `dir` as a new version of its standard. The file is checked as a whole first.
pub fn import(dir: &Path, bytes: &[u8]) -> Result<Imported, String> {
    let (manifest, parts) = read(bytes)?;
    let standard_bytes = &parts.iter().find(|(p, _)| p == STANDARD_PATH).expect("checked").1;
    let mut standard: Standard = serde_json::from_slice(standard_bytes).map_err(|e| broken(&format!("der Standard ist nicht lesbar ({e})")))?;
    let _ = files::sync(dir);
    let before = CompanyData::load(dir);
    if let Some(e) = before.error.clone() {
        return Err(e);
    }
    let (expected, log, old_files) = before.standard.as_ref().map_or((0, Vec::new(), Default::default()), |s| (s.version, s.log.clone(), s.files.clone()));
    let mut written = 0;
    for (path, data) in parts.iter().filter(|(p, _)| p != STANDARD_PATH) {
        let data = if path == kxsdk::api::files::COMPANY_FILE { absolute_profile(data, dir)? } else { data.clone() };
        if write_file(dir, path, &data)? {
            written += 1;
        }
    }
    let now = files::tracked(dir);
    standard.log = log;
    standard.files = now.clone();
    standard.version = expected;
    let after = CompanyData { dir: dir.to_path_buf(), standard: Some(standard.clone()), profile: CompanyProfile::load(dir), error: None };
    let mut changed: Vec<Change> = changes::between(&before, &after);
    changed.extend(files::between(&old_files, &now));
    let note = format!("importiert aus {}, Version {} vom {}", manifest.company, manifest.standard_version, manifest.date);
    let count = changed.len();
    let version = standard.save_logged(dir, expected, &note, &kxmodel::form::today(), &super::author(), changed).map_err(|e| e.to_string())?;
    Ok(Imported { version, files: written, changes: count, from: manifest })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_files_the_standard_owns_are_allowed() {
        for ok in ["Standard/standard.json", "kloxy-firma.json", "pipeline.json", "logo.png", "Formulare/a.ewp", "Vorlagen/x/y.kxt", "listen/z.json"] {
            assert!(allowed(ok), "{ok}");
        }
        for bad in ["", "/etc/passwd", "../x", "Formulare/../../x", "Formulare\\a", "C:/x", "Symbole/a.ewl", "other.json", "Formulare//a", "a/b.png", "Formulare/"] {
            assert!(!allowed(bad), "{bad}");
        }
    }

    #[test]
    fn text_that_is_no_standard_file_is_refused_with_a_message() {
        assert!(read(b"nope").unwrap_err().contains("keine Standarddatei"));
        let mut b = MAGIC.to_vec();
        b.extend_from_slice(&5u32.to_le_bytes());
        b.extend_from_slice(b"{x:1}");
        assert!(read(&b).unwrap_err().contains("beschädigt"));
    }
}
