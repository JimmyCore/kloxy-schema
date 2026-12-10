//! Which cards a station takes and the checks that refuse a slot.

use kxplc::check::{check, CheckContext, Severity};
use kxplc::{Catalog, ModuleType, PlcProject, Station};

/// Checks that reject plugging a module.
pub const PLUG_CHECKS: [&str; 6] = ["PLC001", "PLC002", "PLC003", "PLC004", "PLC006", "PLC025"];

/// Errors of a station (only these codes), as text for the rejection.
pub fn station_errors(cat: &Catalog, proj: &PlcProject, id: u32, codes: &[&str]) -> Vec<String> {
    check(cat, proj, &CheckContext::default()).into_iter().filter(|f| f.station == Some(id) && f.severity == Severity::Error && codes.contains(&f.code)).map(|f| f.message).collect()
}

/// The channel a box placed from the PLC tab shows (`plc.place`): linked on the click.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcBind {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
}

/// Does the station take this card? Same family or one whose I/O modules take the family (PCD1 takes PCD2).
pub fn takes(st: &Station, m: &ModuleType) -> bool {
    st.family == m.family || kxplc::catalog::family(&st.family).is_some_and(|f| f.io_from.contains(&m.family.as_str()))
}
