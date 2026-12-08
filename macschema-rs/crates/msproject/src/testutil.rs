//! Testhilfen: Arbeitskopien der Beispielprojekte über `kxtest` (fehlende Daten brechen laut ab, die Kopie verschwindet
//! mit dem `Scratch`).

use msformat::session::Session;
use std::path::PathBuf;

/// Arbeitskopie eines Tests; beim Drop gelöscht. Als `_b` halten, nicht `_`.
pub type Scratch = kxtest::Projekt;

/// Ordner der EWF-Beispieldaten in `vendor/` (fremd).
pub fn vendor() -> PathBuf {
    kxtest::vendor("")
}

/// Frische Kopie von Schema_A3 aus `vendor/` (fremd, bis die Tests auf die Mehrzweckhalle umgestellt sind):
/// (Kopie, `.ewf`-Ordner).
pub fn setup_a3(name: &str) -> (Scratch, PathBuf) {
    let src = kxtest::vendor("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    let p = kxtest::Projekt::copy_of(&src, &format!("msproject-{name}"));
    let dir = p.path().to_path_buf();
    (p, dir)
}

/// Frische Kopie des eigenen Beispielprojekts Mehrzweckhalle Nord: (Kopie, `.ewf`-Ordner).
pub fn sample(name: &str) -> (Scratch, PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("msproject-{name}"));
    let dir = p.path().to_path_buf();
    (p, dir)
}

/// Geöffnete Kopie von Schema_A3 mit geladenem Blatt 11.
pub fn open_a3(name: &str) -> (Scratch, Session) {
    let (base, dir) = setup_a3(name);
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    (base, s)
}

/// Geöffnete Kopie der Mehrzweckhalle Nord mit geladenem Blatt 102 (Leistungsteil).
pub fn open_sample(name: &str) -> (Scratch, Session) {
    let (base, dir) = sample(name);
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    (base, s)
}

/// Die Standard-Symbolbibliothek der EWF-Beispieldaten (fremd).
pub fn library() -> msformat::library::Library {
    let root = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    assert!(root.join("_index.txt").is_file(), "Symbolbibliothek ohne _index.txt: {}", root.display());
    msformat::library::Library::open(&root)
}
