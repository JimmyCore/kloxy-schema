//! Test helpers: working copies of the sample projects through `kxtest` (missing data fails loudly, the copy disappears
//! with the `Scratch`).

use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::symbol::SymbolDefinition;
use std::path::{Path, PathBuf};

/// Reads a symbol file of a library into its definition.
pub fn read_symbol(p: &Path) -> Result<SymbolDefinition, String> {
    SymbolFile::load(p).map_err(|e| e.to_string()).and_then(|f| kxewf::symdef::definition_of(&f))
}

/// The definition of a symbol file.
pub fn def_of(file: &SymbolFile) -> SymbolDefinition {
    kxewf::symdef::definition_of(file).expect("a definition")
}

/// Working copy of a test; deleted on drop. Hold it as `_b`, not `_`.
pub type Scratch = kxtest::Projekt;

/// Folder of the EWF sample data in `vendor/` (third-party).
pub fn vendor() -> PathBuf {
    kxtest::vendor("")
}

/// Fresh copy of Schema_A3 from `vendor/` (third-party, until the tests move to the Mehrzweckhalle):
/// (copy, `.ewf` folder).
pub fn setup_a3(name: &str) -> (Scratch, PathBuf) {
    let src = kxtest::vendor("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    let p = kxtest::Projekt::copy_of(&src, &format!("kxsdk-{name}"));
    let dir = p.path().to_path_buf();
    (p, dir)
}

/// Fresh copy of the own sample project Mehrzweckhalle Nord: (copy, `.ewf` folder).
pub fn sample(name: &str) -> (Scratch, PathBuf) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("kxsdk-{name}"));
    let dir = p.path().to_path_buf();
    (p, dir)
}

/// Opened copy of Schema_A3 with page 11 loaded.
pub fn open_a3(name: &str) -> (Scratch, Session) {
    let (base, dir) = setup_a3(name);
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    (base, s)
}

/// Opened copy of Mehrzweckhalle Nord with page 102 loaded (power part).
pub fn open_sample(name: &str) -> (Scratch, Session) {
    let (base, dir) = sample(name);
    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(102).unwrap();
    (base, s)
}

/// The standard symbol library of the EWF sample data (third-party).
pub fn library() -> kxmodel::library::Library {
    let root = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    assert!(root.join("_index.txt").is_file(), "Symbolbibliothek ohne _index.txt: {}", root.display());
    kxmodel::library::Library::open(&root)
}
