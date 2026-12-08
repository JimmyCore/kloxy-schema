//! Test helpers: a scratch copy of the EWF sample project (skipped when the vendor folder is absent).

use msformat::session::Session;
use std::path::{Path, PathBuf};

pub fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz")
}

pub fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let t = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

/// Temp folder of one test; deleted when the value is dropped.
pub struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Fresh copy of the sample schema in a temp folder: (base folder, `.ewf` folder).
pub fn setup(name: &str) -> Option<(Scratch, PathBuf)> {
    let src = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    if !src.exists() {
        return None;
    }
    let base = std::env::temp_dir().join(format!("msproject-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("Test.ewf");
    copy_dir(&src, &dir);
    Some((Scratch(base), dir))
}

/// Frische Kopie des eigenen Beispielprojekts Mehrzweckhalle Nord (im Repository, braucht kein `vendor/`).
pub fn sample(name: &str) -> Option<(Scratch, PathBuf)> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    if !src.exists() {
        return None;
    }
    let base = std::env::temp_dir().join(format!("msproject-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("Mehrzweckhalle_Nord.ewf");
    copy_dir(&src, &dir);
    Some((Scratch(base), dir))
}

/// Opened copy with page 11 loaded.
pub fn open(name: &str) -> Option<(Scratch, Session)> {
    let (base, dir) = setup(name)?;
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    Some((base, s))
}

/// The standard symbol library of the EWF sample data (`None` when the vendor folder is absent).
pub fn library() -> Option<msformat::library::Library> {
    let root = vendor().join("MacSchema_Data/Symbols.ewl");
    root.join("_index.txt").exists().then(|| msformat::library::Library::open(&root))
}
