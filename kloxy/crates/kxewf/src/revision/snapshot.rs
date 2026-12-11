//! Frozen compressed copies of the schema files.

use std::path::{Path, PathBuf};

/// Files that make up a schema (pages and main.ewm), by name.
fn schema_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut v = Vec::new();
    for e in std::fs::read_dir(dir)? {
        let p = e?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if p.is_file() && (name == "main.ewm" || name.ends_with(".ewd")) {
            v.push(p);
        }
    }
    v.sort();
    Ok(v)
}

/// Writes a compressed copy of the schema files into `dest` (a folder).
/// Every file is written to a temporary name, then renamed.
pub fn write_snapshot(project_dir: &Path, dest: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(dest)?;
    let mut n = 0;
    for f in schema_files(project_dir)? {
        let name = f.file_name().unwrap().to_string_lossy().to_string();
        let data = crate::raw::read_limited(&f)?;
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&data, 6);
        let tmp = dest.join(format!("{name}.z.tmp~"));
        std::fs::write(&tmp, z)?;
        std::fs::rename(&tmp, dest.join(format!("{name}.z")))?;
        n += 1;
    }
    Ok(n)
}

/// Unpacks a snapshot folder into `out` (created). The compressed data
/// carries a checksum, damaged files are reported.
pub fn extract_snapshot(snapshot: &Path, out: &Path) -> std::io::Result<usize> {
    std::fs::create_dir_all(out)?;
    let mut n = 0;
    for e in std::fs::read_dir(snapshot)? {
        let p = e?.path();
        let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if let Some(orig) = name.strip_suffix(".z") {
            let z = crate::raw::read_limited(&p)?;
            // a file that unpacks to more than a file may hold is refused (a compression bomb)
            let data = miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&z, crate::raw::MAX_FILE_BYTES)
                .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, format!("{name}: beschädigt ({e:?})")))?;
            std::fs::write(out.join(orig), data)?;
            n += 1;
        }
    }
    if n == 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "Stand enthält keine Dateien"));
    }
    Ok(n)
}

/// Puts the schema files of a snapshot back into `project_dir`: files of the
/// snapshot are replaced, schema files that are not in it (pages added later)
/// are removed. Everything is unpacked and checked first, so a damaged
/// snapshot changes nothing. Returns the number of files written.
pub fn restore_snapshot(snapshot: &Path, project_dir: &Path) -> std::io::Result<usize> {
    let stage = project_dir.join(".restore~");
    let _ = std::fs::remove_dir_all(&stage);
    let res = (|| {
        let n = extract_snapshot(snapshot, &stage)?;
        let mut keep: Vec<String> = Vec::new();
        for e in std::fs::read_dir(&stage)? {
            let p = e?.path();
            let name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            let tmp = project_dir.join(format!("{name}.restore.tmp~"));
            std::fs::copy(&p, &tmp)?;
            std::fs::rename(&tmp, project_dir.join(&name))?;
            keep.push(name);
        }
        for f in schema_files(project_dir)? {
            let name = f.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if !keep.contains(&name) {
                std::fs::remove_file(&f)?;
            }
        }
        Ok(n)
    })();
    let _ = std::fs::remove_dir_all(&stage);
    res
}
