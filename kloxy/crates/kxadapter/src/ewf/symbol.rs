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

/// The definition of a symbol a library builder describes.
pub fn definition_of_spec(spec: &kxewf::symwrite::SymbolSpec) -> Result<SymbolDefinition, String> {
    read_symbol(&kxewf::symwrite::symbol_bytes(spec))
}
