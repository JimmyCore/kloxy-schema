//! Company catalog (layer L1, no UI, no schematic format).
//!
//! What exists in the company: aggregate types with their target data points (AKS), products,
//! later typicals. The files live in the company folder (`Katalog/`, a network drive is fine).
//! Projects can retain an article key across changes of supplier.
//!
//! - [`model`] entries, parameters, data point templates
//! - [`plant_type`] plant types: aggregates and options of a kind of plant
//! - [`device_profile`] device profiles: the values of a bus device
//! - [`typical`] typicals: ready circuits with parts, options and placeholders
//! - [`device_type`] device types: connections, groups and options of the real hardware
//! - [`store`] folder, atomic saving, change log and deprecation
//! - [`check`] consistency check of the whole catalog
//! - [`import`] product lists (Excel or CSV): plan first, then apply
//! - [`xlsx`]   cell values of an Excel workbook ([`xlsx_write`] writes one, [`bmecat_write`] a BMEcat file)
//! - [`type_from`] draft device types from an article's connection picture (manufacturer data, ETIM)
//! - [`search`] words in any order, umlauts and case ignored, best first
//! - [`seats`] cards in the slots of carriers: slot fit and bus sums, one check for devices and PLC stations
//! - [`cache`]  local read copy for work without the network drive (read-only while offline)
//! - [`zip`]    ZIP archives (read by name, write deflated)
//! - [`seed`]  starting content (the 18 AKS codes as drafts)

pub mod bmecat_write;
pub mod cache;
pub mod check;
pub mod device_profile;
pub mod device_type;
pub mod equipment;
pub mod etim;
pub mod identity;
pub mod import;
pub mod model;
pub mod plant_type;
pub mod pricelist;
pub mod repository;
pub mod search;
pub mod seats;
pub mod seed;
pub mod store;
pub mod type_from;
pub mod typical;
pub mod xlsx;
pub mod xlsx_write;
pub mod zip;

pub use check::{Issue, Severity};
pub use device_profile::{DeviceProfile, ProfileValue};
pub use device_type::{BusAmount, Conn, ConnGroup, ConnKind, ConnRole, Current, DevOption, DeviceType, Limits, Mount, Origin, PartFinding, PartSymbol, PinMap, Place, Plug, SlotDef};
pub use model::{AggregateType, CableData, Channel, Condition, Connection, DatapointTemplate, Entry, EtimFeature, ExpectedPoint, Function, Meta, ParamDef, Product, Status, Terminal, SIGNALS};
pub use plant_type::{PlannedAggregate, PlantType, TypeAggregate};
pub use search::{Hit, HitKind, SearchOptions};
pub use seats::{check_seats, BusUse, SeatProblem, SeatReport, Seating};
pub use store::{Author, Catalog, Change, SaveError};
pub use typical::{Bind, Note, PartKind, Pipe, PipeEnd, Typical, TypicalPart};
