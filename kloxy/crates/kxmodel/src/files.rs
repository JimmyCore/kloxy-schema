//! Small file helpers: a file written so a crash leaves no half file, a folder copied.

use std::path::Path;

/// Writes via temp file + rename, so a crash never leaves a half file.
/// Backups are the caller's job (they must not land inside a `.ewf`).
pub fn write_atomic(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp~");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, data)?;
    // Windows: a virus scanner or the indexing service often holds a freshly written file open for a moment
    // (error 32, "used by another process"). Then wait briefly and try again, at most about three seconds
    // (under load, e.g. during the full test run, one second was not enough).
    let mut tries = 0;
    loop {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) if tries < 60 && (e.raw_os_error() == Some(32) || e.raw_os_error() == Some(5)) => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(e);
            }
        }
    }
}

/// Copies a folder recursively (a target inside the source is skipped, so copying into oneself ends).
pub fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        let t = dst.join(e.file_name());
        if p == dst {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}
