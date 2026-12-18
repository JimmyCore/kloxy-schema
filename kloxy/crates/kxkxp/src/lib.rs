//! The kloxy schematic format: a folder `<name>.kxs` of JSON Lines text files.
//!
//! - [`file`]: what the files hold, one type per kind of line.
//! - [`io`]: canonical text (the same data gives the same bytes) and safe writing.
//! - [`Folder`]: a project on disk, sheets read on demand, saving only what changed.
//! - [`model`]: the model of a sheet and the device register, built from the files.
//! - [`store`]: the project as a store of model operations.
//! - [`history`]: undo steps of the project, merged with what someone else did since.
//! - [`drawing`]: elements kept apart from any sheet, to be placed again (macros, typicals).
//! - [`template`]: a sheet template, the form and the drawing a new sheet starts from.
//! - [`upgrade`]: older versions of the files brought up to date when a project is opened.
//! - [`symbol`]: a symbol definition kept as a file of its own.
//! - [`library`]: a folder of such files, next to a library of symbol files of another format.
//!
//! This crate knows no other format; converting from and to EWF is done above it. It reads files from outside, so it has
//! no `unsafe` code.

#![forbid(unsafe_code)]

pub mod draw;
pub mod drawing;
pub mod file;
mod folder;
pub mod history;
pub mod io;
pub mod library;
pub mod map;
pub mod model;
mod nets;
pub mod store;
pub mod symbol;
pub mod template;
pub mod texts;
pub mod upgrade;

pub use folder::{FileCommit, FileSave, Folder, PreparedSheets, Saved};

/// The JSON schema of all files of a project, generated from the types: one entry per file kind.
pub fn schema() -> String {
    use schemars::schema_for;
    let files = serde_json::json!({
        "$comment": "kloxy schematic (.kxs): one schema per file; .jsonl files hold one object per line",
        "project.json": schema_for!(file::ProjectFile),
        "devices.jsonl": schema_for!(file::DeviceRec),
        "cables.jsonl": schema_for!(file::CableRec),
        "placements.jsonl": schema_for!(file::PlacementRec),
        "potentials.jsonl": schema_for!(file::PotentialRec),
        "symbols.jsonl": schema_for!(file::SymbolRec),
        "forms.jsonl": schema_for!(file::FormRec),
        "plant.json (only when the project has a plant model)": schema_for!(kxmodel::PlantModel),
        "checks.json (only when the project has check runs)": schema_for!(kxmodel::pipeline::CheckHistory),
        "<symbol>.kxsym": schema_for!(kxmodel::symbol::SymbolDefinition),
        "sheets/<number>.jsonl, first line": schema_for!(file::SheetHead),
        "sheets/<number>.jsonl, other lines": schema_for!(file::Item),
        "<name>.kxd (macro, typical)": schema_for!(drawing::Drawing),
        "<name>.kxt (sheet template)": schema_for!(template::SheetTemplate),
    });
    let mut out = serde_json::to_string_pretty(&files).expect("schemas serialize");
    out.push('\n');
    out
}
