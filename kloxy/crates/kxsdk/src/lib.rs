//! Domain logic of the editor without a screen: everything here can be tested without a window. Callers ask for a
//! plan (paths, pairs of ends, documents to write) or run a tool, and carry it out with undo steps and status texts.
//!
//! - [`tools`]     agent tools on an open document and the registry every tool and command is described in
//! - [`checks`]    checks on the attributes of the objects: potentials, voltages, signals
//! - [`rules`]     rules in one place: compare before and after a step, reject with a domain message
//! - [`wiring`]    line modes, connecting by name, automatic wires, supply rails and circuits, field feeders
//! - [`editing`]   align and distribute, rows of copies, alignment guides, locked objects
//! - [`symbols`]   roles, domain groups, families, search, libraries, kinds, style, label templates
//! - [`library`]   company symbol libraries drawn by the program (electrical, field, box style, PLC, principle)
//! - [`principle`] principle diagrams: media, pipe network, flow arrows, typicals, data point marks, cross references
//! - [`plant`]     plant model: aggregates, articles on devices, device navigator, reconciliation, renaming, numbering
//! - [`standard`]  company standard: drawing rules and check, sheet layout, own forms, company profile
//! - [`project`]   project data around the EWF schema: sidecar attributes, sheet kind, folders
//! - [`files`]     where kloxy keeps its files, and the takeover of files with former names
//! - [`geom`]      small geometry helpers shared by the planning modules
//! - [`sync`]      one store of a project made equal to another (kloxy and its EWF original) by operations

mod cabinet;
mod cables;
mod checks;
mod devices;
mod editing;
mod files;
mod geom;
mod library;
mod ops;
mod pathtags;
mod plant;
mod principle;
mod project;
mod rules;
mod settings;
mod standard;
mod symbols;
mod sync;
mod tools;
mod wiring;

/// Domain services shared by the app, agents and script registry.
pub mod api {
    pub mod settings {
        pub use crate::settings::*;
    }
    /// One source for script bindings and editor completion. The host supplies the
    /// tools that require workspace state in addition to the document tools.
    pub fn script_specs<'a, C: ?Sized>(host: &[tools::registry::Spec<'a, C>]) -> Vec<(&'static str, String, serde_json::Value)> {
        use tools::registry::Reach;
        tools::tools()
            .iter()
            .filter(|t| t.reach == Reach::Sheet)
            .map(|t| (t.name, t.doc.clone(), t.schema()))
            .chain(host.iter().filter(|t| t.reach == Reach::Sheet && t.name != "run_script").map(|t| (t.name, t.doc.clone(), t.schema())))
            .collect()
    }

    pub mod cabinet {
        pub use crate::cabinet::*;
    }
    pub mod cables {
        pub use crate::cables::*;
    }
    pub mod checks {
        pub use crate::checks::*;
    }
    pub mod devices {
        pub use crate::devices::*;
    }
    pub mod editing {
        pub use crate::editing::*;
    }
    pub mod files {
        pub use crate::files::*;
    }
    pub mod geom {
        pub use crate::geom::*;
    }
    pub mod library {
        pub use crate::library::*;
    }
    pub mod ops {
        pub use crate::ops::*;
    }
    pub mod pathtags {
        pub use crate::pathtags::*;
    }
    pub mod plant {
        pub use crate::plant::*;
    }
    pub mod principle {
        pub use crate::principle::*;
    }
    pub mod project {
        pub use crate::project::*;
    }
    pub mod rules {
        pub use crate::rules::*;
    }
    pub mod standard {
        pub use crate::standard::*;
    }
    pub mod symbols {
        pub use crate::symbols::*;
    }
    pub mod sync {
        pub use crate::sync::*;
    }
    pub mod tools {
        pub use crate::tools::*;
    }
    pub mod wiring {
        pub use crate::wiring::*;
    }
}
