//! Maintain the catalog (`cat.edit`): list of types and products with search, create, change, set status and delete a
//! product, import from Excel/CSV (column mapping with preview) and from BMEcat/ETIM, export as CSV. The domain logic
//! is in `kxcatalog` (`store`, `import`, `etim`, `check`, `search`); here is the wiring without UI and the structures
//! for the dialogs (all `Serialize`/`Deserialize`).
//!
//! The catalog folder is `<company>/Katalog` (`principle::catalog_dir`); every function takes another folder (`dir`,
//! in the command `katalog=<folder>`), the tests write only into temp folders.
//!
//! The catalog rules stay: every save names the state it started from (an entry changed in the meantime is refused),
//! every change is in the change log. There is no deleting in the catalog sense (projects refer to the id):
//! "delete" means deprecate here; only a draft can be removed for good, explicitly (`endgueltig=ja`), and that is in
//! the log too.
//!
//! Command `cat.edit`, parameters `key=value` separated by `;` (keys see `command`). Does not change the sheet.

mod access;
mod command;
pub mod engineering;
mod export;
mod list;
mod product;

pub use crate::edit::catalog_import::*;

pub use access::author;
pub(crate) use access::dir_or_default;
pub use command::command;
pub use export::export_csv;
pub use list::{list, CatalogList, ProductRow, TypeRow};
pub use product::{delete_product, input_of, save_from_form, save_product, set_status, set_status_text, EvidenceEdit, ProductInput, SaveOut};
