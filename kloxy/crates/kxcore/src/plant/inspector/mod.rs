//! Inspector of the selection (the logic of the right column, without UI).
//!
//! `inspect_full` gives for the selection the sections the right column shows: head (kind, name), device with
//! fields, pins, contact mirror and references, text, frame (size), position, look (line, fill),
//! for wires the geometry (read only). Changes run as commands with an argument (each one undo step):
//!
//! * `sel.set`   `blatt=N;ids=1,2,3` or `blatt=N;sym=S`: set the selection (groups are completed, locked things drop out)
//! * `obj.text`  first line the object number (optionally `N;seite=S`), then the text: field of a device or free text
//! * `obj.style` `attr=lsize;wert=0.5` (lsize, lkind, lcolor, fkind, fcolor, tsize, tjust) for the selection
//! * `obj.pos`   `x=…;y=…`: set the lower left corner of the selection, wires follow
//! * `obj.size`  `obj=N;b=…;h=…`: frame of a rectangle, oval, arc or text
//!
//! Selection signature: `obj.pos` and `obj.style` optionally take `obj=1,2,3;seite=S` (objects of the selection and sheet),
//! `obj.text` and `obj.size` optionally `seite=S`. If the signature differs from the current selection (the UI
//! only sends input when the field is left, by then the selection may be another one), the core refuses:
//! "Auswahl hat sich geändert". Without a signature (command line) the command acts on the current selection.
//! * `dev.type` (article type) belongs to `articles.rs`; the inspector calls it

mod args;
mod data;
mod detail;
mod edit;
mod geometry;
mod style;
mod views;

pub(crate) use args::{obj_of, stale};
pub use data::{DevDetail, FieldRow, InspectDetail, LineDetail, LinkRow, Palette, PinRow, StrokeDetail, TextDetail, WireDetail};
pub(crate) use detail::detail;
pub use detail::inspect_full;
pub use edit::{obj_text, sel_set};
pub use geometry::{obj_pos, obj_size};
pub use style::obj_style;
pub use views::{ConnRow, ViewRef, ViewsDetail};
