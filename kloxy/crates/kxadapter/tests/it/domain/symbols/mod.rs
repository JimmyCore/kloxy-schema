//! The symbol index of `kxsdk` (families, discipline groups, own versions) over the EWF base library, and label
//! templates on an EWF sheet.

mod families;
mod groups;
mod labels;
mod libraries;

use kxsdk::api::tools::SymInfo;

/// The symbol index of the EWF base library (third-party).
fn shipped_index() -> Vec<SymInfo> {
    kxsdk::api::tools::build_sym_index(&[crate::domain::library()], crate::domain::read_symbol)
}
