//! Company catalog (layer L1, no UI, no `msformat`).
//!
//! What exists in the company: aggregate types with their target data points (AKS), products,
//! later typicals. The files live in the company folder (`Katalog/`, a network drive is fine).
//! Projects link to entries by id; see `docs/katalog-prinzipschema-plan.md`.
//!
//! - [`model`] entries, parameters, data point templates
//! - [`store`] folder, atomic saving, change log (no delete, only deprecate)
//! - [`check`] consistency check of the whole catalog
//! - [`import`] product lists (Excel or CSV): plan first, then apply
//! - [`xlsx`]   cell values of an Excel workbook ([`xlsx_write`] writes one, [`bmecat_write`] a BMEcat file)
//! - [`search`] words in any order, umlauts and case ignored, best first
//! - [`cache`]  local read copy for work without the network drive (read-only while offline)
//! - [`zip`]    ZIP archives (read by name, write deflated)
//! - [`seed`]  starting content (the 18 AKS codes as drafts)

pub mod bmecat_write;
pub mod cache;
pub mod check;
pub mod etim;
pub mod import;
pub mod model;
pub mod search;
pub mod seed;
pub mod store;
pub mod xlsx;
pub mod xlsx_write;
pub mod zip;

pub use check::{Issue, Severity};
pub use model::{AggregateType, Channel, Condition, Connection, DatapointTemplate, Entry, EtimFeature, ExpectedPoint, Function, Meta, ParamDef, Product, Status, Terminal, SIGNALS};
pub use search::{Hit, HitKind, SearchOptions};
pub use store::{Author, Catalog, Change, SaveError};

#[cfg(test)]
mod tests;
