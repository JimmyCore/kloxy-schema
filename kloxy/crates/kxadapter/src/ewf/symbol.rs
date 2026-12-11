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
