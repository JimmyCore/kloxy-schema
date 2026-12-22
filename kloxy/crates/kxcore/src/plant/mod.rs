//! Plant, principle diagram and control: principle, piping, reconciliation, plant commands, project structure,
//! I/O lists, pages, device tree, inspector and context menu.

pub mod chain;
pub mod context;
mod devattrs;
pub mod devtree;
pub mod follow;
pub mod inspector;
pub mod io;
pub mod jobs;
pub mod pages;
pub(crate) mod pipecmd;
pub mod plantcmd;
pub mod plc;
pub mod plcdraw;
pub mod plcnatdraw;
pub mod principle;
pub mod principle_marks;
pub mod project;
pub(crate) mod recon;
pub(crate) mod records;
pub mod structure;
mod tagrule;
pub mod templates;
