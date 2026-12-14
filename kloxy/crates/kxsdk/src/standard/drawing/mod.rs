//! Company standard: a company's drawing rules as a file, and checking a schematic against them.
//!
//! Storage: `<company folder>/Standard/standard.json` (a network drive is fine). Every saved
//! change raises the version and goes with a note into the change log of the file. The project
//! remembers in `<Name>.kx/standard.json` which version it was last checked with.
//!
//! Rules (each can be switched off):
//! - **Texts**: size, font, bold per text kind of the device (BMK, type, designation, AKS …)
//! - **Wires**: line width of the wires
//! - **Grid**: devices with the first pin on the grid (from the page origin)
//! - **Terminals**: terminals of a strip on one page lie on one line
//! - **Tagging**: code letters by profile (DIN 40719, IEC 81346-2)
//! - **Symbol style**: swap old symbols for company symbols (`crate::symbols::style`)
//!
//! Findings are grouped per page and rule and carry their fix
//! ([`StdFix`]); the editor carries it out (one undo step).

mod check;
mod config;
mod findings;
mod fix;
mod learn;
#[cfg(test)]
mod standard_tests;
mod store;

pub use check::{check, check_page, check_pages, check_schematic, check_with, symbol_findings, PageInput};
pub use config::{text_kind_name, LogEntry, Standard, TextStyle, TEXT_KINDS};
pub use findings::{StdFinding, StdFix, StdRule};
pub use fix::{apply_fixes, apply_fixes_with, apply_looks_and_moves};
pub use learn::{learn, learn_models, learn_pages, learn_sheets};
pub use store::{project_stamp_path, standard_dir, ProjectStamp, DIR, FILE};
