//! PLC hardware (layer L1, no UI, no `kxewf`).
//!
//! One data record per manufacturer model is the single source for terminals, channels, signals,
//! configuration, bus current, addressing and manufacturer rules. Everything else (symbols, lists,
//! checks) is derived from it. Every record names its source (document, release, page) and has a
//! review state: data read by software stays a draft until a person has checked it.
//!
//! - [`signal`]   signal kinds (0–10 V, Pt1000, 24 VDC …), I/O classes, loose parsing of article texts
//! - [`model`]    module types as used by the program (expanded, indexed)
//! - [`data`]     file format of the bundled records and its expansion into [`model`]
//! - [`device_type`] a module as a device type of the general slot model (slots, bus budget, card kind)
//! - [`catalog`]  all module types, lookup and search
//! - [`selftest`] consistency of the records (terminal ↔ channel ↔ configuration)
//! - [`project`]  stations of a project: CPU, module holders, modules in slots, channel uses
//! - [`record`]   what a project keeps of its stations besides the drawing and the seats (`kxmodel::PlcRecord`)
//! - [`layout`]   slots, base addresses and supply units per family
//! - [`check`]    findings: double use, class/signal mismatch, configuration, watchdog, bus current …
//! - [`assign`]   assigning data points to channels (with refusal of wrong ones) and automatic assignment

pub mod assign;
pub mod capacity;
pub mod catalog;
pub mod check;
pub mod data;
pub mod device_type;
pub mod layout;
pub mod model;
pub mod project;
pub mod record;
pub mod selftest;
pub mod signal;

#[cfg(test)]
mod tests;

pub use assign::{auto_assign, check_use, AutoOptions, Demand, Proposal};
pub use catalog::Catalog;
pub use check::{check, CheckContext, Finding, Severity, Wired};
pub use layout::{Layout, SlotInfo};
pub use model::{Channel, ConfigKind, Kind, Lifecycle, ModuleKind, ModuleType, Review, Role, Source, Terminal, Watchdog};
pub use project::{ChannelUse, Placed, PlcProject, Station};
pub use signal::{IoClass, Signal};
