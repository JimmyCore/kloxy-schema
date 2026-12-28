//! Import of product lists (CSV or tab file, e.g. saved from Excel) into the catalog.
//!
//! Two steps, so nothing is written by surprise:
//! 1. [`plan`] reads the table and says per row what would happen (new, changed, unchanged, skipped and why),
//! 2. [`apply`] saves the new and changed products.
//!
//! * Columns are found by their names (`Hersteller`, `Typ`, `Preis` …, see [`auto_mapping`]).
//!   Columns that match a parameter of the row's aggregate type (`Leistung`, `Nennstrom` …) become technical data.
//! * The aggregate type comes from a column (`Aggregat`, AKS code) or from `default_code`. Rows without one are
//!   electrical articles (contactor, terminal): the catalog is the company's whole article master.
//! * GTIN or manufacturer and order number identify a product. Older lists use maker and type or a unique match of
//!   the same type. Importing the same list again changes nothing, an updated price list updates the prices (with the
//!   date of the list). **Empty cells never delete anything.**

mod apply;
mod mapping;
mod plan;
mod table;

pub use apply::{apply, Applied};
pub use mapping::{auto_mapping, guess_header, header_matches, Field, Mapping, MappingMemory};
pub(crate) use plan::entry_id;
pub use plan::{plan, product_id, ImportOptions, ImportPlan, RowOutcome};
pub use table::{decode_text, parse_number, parse_rows, parse_table, read_sheets, Sheet, Table};
