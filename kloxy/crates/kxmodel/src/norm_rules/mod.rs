//! Rules of the norm catalogue that read the model alone and take their expected values from a profile: conductor
//! colours by potential, document kinds and their order, the title block.

pub mod colours;
pub mod documents;

pub use colours::{conductor_colour_findings, core_colour_findings, ConductorColours, CoreColour};
pub use documents::{form_findings, order_findings, title_block_findings, DocKind, DocumentProfile, SheetDoc};
