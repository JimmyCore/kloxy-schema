//! PLC hardware as commands: create stations, plug modules, assign channels, set jumpers,
//! assign automatically. Data and checks come from `kxplc`; here they are only read, compared and saved in the sidecar
//! (`KProject::plc`).
//!
//! Principle: wrong assignments are **rejected**, not reported later (data point AO on an AI channel, Pt1000 on
//! 0–10 V, double use, analogue module on base address 240 …). `trotzdem=ja` allows a rejected change; it
//! then shows as a finding. Every command is one undo step (the sidecar part belongs to the step).
//!
//! Parameters come as `key=value;…` (see each function). `station=` takes the number or the tag.

mod args;
mod assign;
mod catalog;
mod edit;
mod module;
mod record;
mod settings;
mod station;
mod step;

pub(crate) use args::{slot_arg, station_id};
pub(crate) use assign::assign_free;
pub use assign::{assign, auto};
pub use catalog::{catalog_search, company_plc_dir, demands, module_detail, overview, plc_catalog};
pub(crate) use catalog::{derived, derived_of, in_plc_scope, native, point_requirements, unique_station};
pub use module::module;
pub use settings::{config, setting};
pub use station::station;
pub(crate) use step::{plan, run};

pub use super::plcdraw::{card, ensure_symbols_now, link, on_open, place, refresh, selection, sheet, unlink_selected};
