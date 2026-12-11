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
//! - [`convert`]   an EWF project into the kloxy format, with a report of what could not be carried over
//! - [`sync`]      one store of a project made equal to another (kloxy and its EWF original) by operations

pub mod checks;
pub mod convert;
pub mod devices;
pub mod editing;
pub mod files;
pub mod geom;
pub mod library;
pub mod ops;
pub mod pathtags;
pub mod plant;
pub mod principle;
pub mod project;
pub mod rules;
pub mod standard;
pub mod symbols;
pub mod sync;
pub mod tools;
pub mod wiring;

#[cfg(test)]
mod testutil;
