//! One test binary per crate: modules by area, files by function.

mod checks;
mod devices;
mod files;
mod ops;
mod project;
mod tools;
mod wiring;

/// Reads a symbol file of a library into its definition.
pub fn read_symbol(p: &std::path::Path) -> Result<kxmodel::symbol::SymbolDefinition, String> {
    kxewf::library::SymbolFile::load(p).map_err(|e| e.to_string()).and_then(|f| kxewf::symdef::definition_of(&f))
}
