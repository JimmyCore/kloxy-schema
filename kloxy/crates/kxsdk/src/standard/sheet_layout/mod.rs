//! Sheet layout: at which height which kind of device lies in the schematic.
//!
//! A clean schematic has the same layout on every sheet from top to bottom: rails, protection, PLC channels,
//! contactors, terminal line, cables, field devices. Nobody puts a motor in the middle of the sheet. This layout is
//!
//! - **read** from the sheets of a project ([`learn`]: per kind the height that occurs on most sheets),
//! - **converted** to absolute heights for a sheet ([`Aufbau::y`], [`Aufbau::for_page`]),
//! - **given** to the agents as text ([`Aufbau::brief`], [`page_state`]) before they draw the first line,
//! - and **kept** by the drawing tools ([`Aufbau::place_y`]): a symbol lands at the height of its kind, whatever
//!   height the model names.
//!
//! Heights are distances from the lower edge of the drawing frame (insertion point of the symbols), so they hold for
//! every sheet with the same form.

mod aufbau;
mod band;
mod brief;
mod check;
mod learn;
mod sheets;

pub use aufbau::Aufbau;
pub use band::Band;
pub use brief::page_state;
pub use check::{check, deviations};
pub use learn::{learn, learn_docs, learn_sheets};
pub use sheets::{is_circuit_sheet, model_sheet, new_page_number};
