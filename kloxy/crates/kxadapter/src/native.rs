//! Native persistence with compatibility readers supplied at the application boundary.
use crate::ewf::{read_symbol, EwfForms, EwfSymbols, SymbolLookupFn};
pub use crate::registry::{publish_import, stage_import, stage_import_guarded};
use std::path::Path;

/// Is `dir` a kloxy schematic folder (it has a `project.json`)?
pub fn is_kxs(dir: &Path) -> bool {
    dir.join(kxkxp::io::PROJECT).is_file()
}

/// The kloxy schematic at `dir` opened for work, brought to the current version: every sheet read, symbols found in `lookup`'s libraries and drawn from
/// the kept definitions, forms read and drawn as EWF does, wires that follow a move routed.
pub fn open_kxs(dir: &Path, lookup: Option<SymbolLookupFn>) -> Result<kxkxp::store::Project, String> {
    let mut p = kxkxp::store::Project::open_native(dir, &read_symbol)?;
    p.set_symbols(Some(std::sync::Arc::new(EwfSymbols::new(lookup))));
    p.set_forms(Some(std::sync::Arc::new(EwfForms)));
    p.set_router(Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing)));
    Ok(p)
}
