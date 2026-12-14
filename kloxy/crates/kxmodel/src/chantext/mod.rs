//! Channel texts: does the data point text in a PLC I/O box (`L01.TF21.MW01`) still name the device that is actually wired to it?
//!
//! Today these texts are typed by hand. Copying an I/O box four times and forgetting to adapt the
//! texts gives four channels saying `L01.TF21.MW01`, while TF21…TF24 are connected. This check
//! finds that in existing schemas, without a plant model:
//!
//! * **Channel** = an I/O box of the PLC symbols: a card row with text or an input or output reference.
//! * **Channel text** = the first token in one of its text fields that reads like an AKS address
//!   with a data point code (`L01.TF21.MW01`). Which field does not matter.
//! * **Device** = what is wired to the channel's connection (through wires, terminals and cable
//!   cores, the same potentials the data point list uses), its main symbol. Its AKS is the first
//!   AKS-like token in one of its text fields (`L01.TF21`; a full data point address counts too).
//!

mod aks;
mod apply;
mod baseline;
mod check;
mod rename;
mod types;

pub use aks::{find_aks, parse_aks, same_prefix, Aks, AksRule};
pub use apply::{apply_text_fixes, Fixed};
pub use baseline::ChanBaseline;
pub use check::{channel_report, ChanSources};
pub use rename::aks_text_fixes;
pub use types::{ChanFinding, ChanKind, ChanReport, TextFix};
