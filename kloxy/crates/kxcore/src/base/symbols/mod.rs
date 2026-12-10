//! Symbol book: find libraries, index, search, quick pick, preview. Basis of the symbol picker.
//! The libraries come from the settings (`settings`), the old settings (`app.ron`, read only) or the default folder.

mod book;
mod hit;
mod paths;
mod preview;
mod roles;
mod search;

pub use book::{bump_rev, rev, SymbolBook};
pub use hit::{is_principle, RoleUse, SymHit, SymVariant};
pub use paths::{company_libraries, company_symbols_dir, ensure_own_libraries, is_own_library, library_label, library_paths, own_electro_library};
