//! kloxy engine, lowest layer: the typed model of a schematic.
//!
//! This says **what** is on a sheet: devices with their class (terminal, motor, protection …), pins and texts, wires,
//! junctions, free texts, and the typed attributes of the objects (sheet kind, terminal line, potentials, conductor
//! attributes, signals), each with its origin. Numbers instead of text, enums instead of strings. This crate knows no file
//! format: how a sheet comes from EWF is known to `kxewf::model`; an own format builds the same model.
//!
//! Rule for the layers above: domain logic asks the model, not the raw lines of a file (`get("kind")`, `nums("pt")`,
//! `kind() == "Symb"`). A test in `kxewf` counts the remaining raw accesses.

pub mod articles;
mod attr;
pub mod breaks;
pub mod cabinet;
pub mod cable_type;
pub mod chantext;
mod conductor;
pub mod connections;
pub mod core_use;
pub mod datapoints;
pub mod designation;
mod devices;
pub mod draw;
pub mod edit;
pub mod files;
pub mod follow;
pub mod form;
pub mod graph;
mod grid;
mod header;
mod id;
mod index;
pub mod invariants;
mod kind;
pub mod kindcode;
pub mod ledger;
pub mod library;
pub mod links;
mod metrics;
pub mod norm;
pub mod norm_rules;
pub mod num;
pub mod op;
pub mod pathtags;
pub mod pipeline;
pub mod pipeline_layers;
pub mod placing;
pub mod plant;
pub mod plants;
mod plc;
pub mod plcnative;
pub mod potentials;
pub mod references;
pub mod revision;
pub mod rewire;
pub mod scale;
mod sheet;
mod signal;
pub mod sim;
pub mod symbol;
pub mod symtexts;
pub mod table;
pub mod termplan;
pub mod text;
pub mod tidy;
pub mod transform;
pub mod translation;
pub mod wirelist;
pub mod wireplan;
pub mod words;

pub use attr::{volts_in, CableAttrs, CableEnd, ChannelAttrs, ConductorAttrs, Core, CoreColor, CoreRef, CoreUse, Known, Origin, Potential, PotentialKind, SheetBands, SheetKind, TerminalKind};
pub use cabinet::{CabComp, CabGeometry, CabGroup, CabItem, CabMove, CabPlan, CabRail, CabSlot, CabType, CabinetEdit, CabinetRec, CabinetUpdate, Cabinets, DevBox};
pub use conductor::{joined_pins, Conductor, End, Net};
pub use devices::{norm_tag, Cable, Device, DeviceAttrs, Devices, PlacementInfo, TagId, Tagged};
pub use grid::Grid;
pub use header::{fits, PageHeader};
pub use id::{from_handle, handle, CableId, DeviceId, ElementId, PlacementId, SheetId};
pub use index::{DevAt, ProjectIndex};
pub use kind::{Align, Class, Family, Field, FieldKind, Role};
pub use metrics::{fitted_width, new_text_box, text_width};
pub use plant::{plant_key, Aggregate, DpMarks, LineRec, PlantModel, PrincipleLabel};
pub use plc::{CardRec, PlcRecord, StationRec, UseRec};
pub use potentials::{PlacementFacts, Potentials};
pub use sheet::{DevPart, DevText, FormItem, FormKind, FreeText, Graphic, Junction, ListOf, Pin, Placement, Shape, ShapeKind, Sheet, Table, TableKind, What, Wire};
pub use signal::{IoClass, Signal};

/// Point in page units (x to the right, y up, origin bottom left).
pub type P = [f64; 2];
/// Rectangle as x0, y0, x1, y1.
pub type Rect = [f64; 4];

/// Equal up to rounding (0.01 pt).
pub fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 0.01 && (a[1] - b[1]).abs() < 0.01
}
