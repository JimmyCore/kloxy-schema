//! One test binary per crate: modules by area, files by function.

mod api;
mod devices;
mod files;
mod tools;

/// Stands in for reading a symbol file of a library: a definition named after the file, an error for a file that is
/// not there. The tools without a document only index and cache what they read.
pub fn read_symbol(p: &std::path::Path) -> Result<kxmodel::symbol::SymbolDefinition, String> {
    if !p.is_file() {
        return Err(format!("{} fehlt", p.display()));
    }
    let id = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    Ok(kxmodel::symbol::SymbolDefinition { id: id.clone(), name: id, ..Default::default() })
}
