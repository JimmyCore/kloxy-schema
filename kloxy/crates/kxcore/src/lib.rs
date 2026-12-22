//! `kxcore`: the editor core without a user interface.
//!
//! A core owns the document, selection, undo and tool state. Front ends (Tauri, tests, the AI) send input and
//! commands and get draw lists, overlays and messages back. No egui, no Tauri, no window.

pub mod ai;
mod base;
mod check;
pub mod commands;
mod docs;
mod draw;
mod edit;
pub(crate) mod out;
mod plant;
pub mod workspace;

// Public paths stay flat (`kxcore::lists`, `kxcore::io` …), even though the modules live in area folders.
pub use base::{geometry, num, settings, symbols, symlibs, symtree, users};
pub use check::{catalogue, checks, fixes, layers, pipeline, profiles, sim, standard, step_kinds};
pub use docs::{
    articles, attributes, buildings, cabinet, documents, engineering, engineering_bus, engineering_plants, engineering_sheets, engineering_tables, engineering_typicals, evaluations, formedit,
    functions, kloxy, listdefs, listrows, lists, listtable, macros, offers, orders, output, own_objects, parties, projdata, projecttree, projtrans, revisions, revview, solution, terms, versions,
};
pub use draw::pagejob::{PageJob, PageOut};
pub use draw::{array, autoconnect, clipboard, insert, modify, moving, protect, search, shapes, snap, terminals, tools, wire, wires, xlink};
pub use edit::{catalog_edit, devtype_edit, symbol_edit, symbol_io};
pub use plant::follow::{Ahead, AheadJob, FollowOut};
pub use plant::project::{Lists, ListsJob};
pub use plant::{context, devtree, inspector, io, jobs, pages, plantcmd, plc, principle, project, structure, templates};

pub use commands::{exec, exec_arg, inspect, CommandOut, Inspect};
pub use tools::{InputEv, InputOut, Tool};
pub use workspace::{Flags, PageInfo, Workspace, WorkspaceInfo};
