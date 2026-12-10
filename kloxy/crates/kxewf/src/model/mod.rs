//! From the EWF sheet to the model (`kxmodel::Sheet`). The only place where domain logic gets its view of a sheet from
//! the raw lines: object kinds (`Symb`, `sAns`, `Line` …), keys (`pt`, `line`, `rect`, `kind`, `sym`) and groups
//! (`SBeg` … `SEnd`) are read here, above only the model. What EWF does not store is estimated in `crate::estimate`.
//!
//! What is EWF stays here: symbol kind (`KindCode`) and its class, names of the object kinds (`kind_name`,
//! `field_kind`), frames as in the file and references to drawings are in the page table `Ewf` of a sheet, not in the
//! model. Whoever needs them writes EWF; domain logic asks `Class` and
//! `Role`.

mod ids;
mod kinds;
mod reader;

pub use ids::{element_id, from_handle, handle, handle_at, slot_of, slot_of_handle, Slot};
pub use kinds::{field_from_kind, field_kind, is_title_field, kind_name, list_of, renumber_lists, KindCode};
pub use reader::{ewf, read, sheet, Ewf, EwfDevice};
