//! EWF symbol files and kloxy symbol definitions, both ways.

use kxewf::library::SymbolFile;
use kxmodel::symbol::SymbolDefinition;

/// The definition of the symbol file `bytes`; refused with a message when the file is no symbol or has a part a
/// definition cannot hold.
pub fn read_symbol(bytes: &[u8]) -> Result<SymbolDefinition, String> {
    let file = SymbolFile::parse(bytes).map_err(|e| format!("keine Symboldatei: {e}"))?;
    kxewf::symdef::definition_of(&file)
}

/// The EWF symbol file of a definition: the same definition always gives the same bytes.
pub fn write_symbol(def: &SymbolDefinition) -> Vec<u8> {
    kxewf::symdef::definition_bytes(def)
}

/// The definition of an already read symbol file.
pub fn definition_of(file: &SymbolFile) -> Result<SymbolDefinition, String> {
    kxewf::symdef::definition_of(file)
}

/// The picture of a symbol with its insertion point at `at`, turned and mirrored by `ops` around it, with its texts and
/// fields: the preview and the ghost of placing. Empty when the definition has no symbol file.
pub fn symbol_prims(def: &SymbolDefinition, at: kxmodel::P, ops: &[kxmodel::transform::Transform]) -> Vec<kxmodel::draw::Prim> {
    kxewf::symdef::symbol_file_of(def).map(|f| kxewf::draw::symbol_prims_ops(&f, at, ops)).unwrap_or_default()
}

/// The definition of a symbol a library builder describes.
pub fn definition_of_spec(spec: &kxewf::symwrite::SymbolSpec) -> Result<SymbolDefinition, String> {
    read_symbol(&kxewf::symwrite::symbol_bytes(spec))
}
