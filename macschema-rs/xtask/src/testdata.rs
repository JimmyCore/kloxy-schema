//! `cargo xtask testdata`: restores the third-party test data that never goes into the repository.
//!
//! `vendor/ewf/referenz/` comes from the public MacSchema download; `Schema_A3` is a sample project in it. The archives
//! are Mac ZIPs: names are UTF-8 without the UTF-8 flag, `:` is not allowed on Windows, and `__MACOSX` and `Icon\r`
//! are Finder metadata.

use crate::util::{self, Args};
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

const ARCHIVES: [&str; 2] = ["MacSchema_Data", "MacSchema_Package"];
const URL: &str = "https://www.macschema.ch/Downloads";
const SCHEMA_A3: &str = "MacSchema_Package/Inhalt in \u{201c}Dokumente\u{201d} bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf";

pub fn run(args: &mut Args) -> Result<(), String> {
    args.done()?;
    let repo = util::repo();
    let vendor = repo.join("vendor").join("ewf");
    let downloads = vendor.join("downloads");
    let referenz = vendor.join("referenz");
    std::fs::create_dir_all(&downloads).map_err(|e| e.to_string())?;

    for name in ARCHIVES {
        let dest = referenz.join(name);
        if has_content(&dest) {
            println!("present: vendor/ewf/referenz/{name}");
            continue;
        }
        let zip = downloads.join(format!("{name}.zip"));
        if !zip.is_file() {
            println!("download {name}.zip");
            // curl resumes broken downloads (-C -); the package is about 75 MB
            util::status(util::cmd("curl").args(["-fsSL", "--retry", "3", "-C", "-", "-o"]).arg(&zip).arg(format!("{URL}/{name}.zip")))?;
        }
        let n = unpack(&zip, &referenz)?;
        println!("unpacked {n} files: vendor/ewf/referenz/{name}");
    }

    let a3 = repo.join("macschema-rs").join("testdata").join("Schema_A3.ewf");
    if has_content(&a3) {
        println!("present: macschema-rs/testdata/Schema_A3.ewf");
    } else {
        copy_dir(&referenz.join(SCHEMA_A3), &a3)?;
        println!("copied: macschema-rs/testdata/Schema_A3.ewf");
    }
    Ok(())
}

fn has_content(p: &Path) -> bool {
    std::fs::read_dir(p).is_ok_and(|mut r| r.next().is_some())
}

/// Unpacks a Mac ZIP with readable names; returns the number of files.
fn unpack(zip: &Path, into: &Path) -> Result<usize, String> {
    let file = std::fs::File::open(zip).map_err(|e| format!("{}: {e}", zip.display()))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("{}: {e}", zip.display()))?;
    let mut count = 0;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry_path(entry.name_raw()) else { continue };
        let path = into.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        let mut out = std::fs::File::create(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        std::io::copy(&mut entry, &mut out).map_err(|e| format!("{}: {e}", path.display()))?;
        count += 1;
    }
    Ok(count)
}

/// Safe relative path for an entry, or `None` for Finder metadata and anything leaving the folder.
fn entry_path(raw: &[u8]) -> Option<PathBuf> {
    let name: String = String::from_utf8_lossy(raw).nfc().collect();
    let mut path = PathBuf::new();
    for part in name.split('/').filter(|p| !p.is_empty()) {
        if part == "__MACOSX" || part == "Icon\r" || part == ".." || part == "." {
            return None;
        }
        path.push(part.replace(':', "_"));
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

fn copy_dir(from: &Path, to: &Path) -> Result<(), String> {
    std::fs::create_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    for e in std::fs::read_dir(from).map_err(|e| format!("{}: {e}", from.display()))?.flatten() {
        let dst = to.join(e.file_name());
        if e.file_type().map_err(|e| e.to_string())?.is_dir() {
            copy_dir(&e.path(), &dst)?;
        } else {
            std::fs::copy(e.path(), &dst).map_err(|err| format!("{}: {err}", dst.display()))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::entry_path;
    use std::path::PathBuf;

    #[test]
    fn mac_names_become_safe_paths() {
        assert_eq!(entry_path("A/b:c.txt".as_bytes()), Some(PathBuf::from("A").join("b_c.txt")));
        assert_eq!(entry_path("__MACOSX/._A".as_bytes()), None);
        assert_eq!(entry_path("A/Icon\r".as_bytes()), None);
        assert_eq!(entry_path("../x".as_bytes()), None);
        // decomposed umlaut from the Mac becomes the composed one
        assert_eq!(entry_path("Gro\u{0308}sse".as_bytes()), entry_path("Gr\u{00f6}sse".as_bytes()));
    }
}
