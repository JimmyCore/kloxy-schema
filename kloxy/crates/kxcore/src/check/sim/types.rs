//! The structures the UI receives about the simulation.

use kxmodel::ElementId;
use serde::Serialize;

/// Wires of a potential on a sheet, with the colour of the voltage.
#[derive(Serialize, Clone, Debug)]
pub struct SimGroup {
    pub pot: usize,
    pub name: String,
    /// Sources feeding the potential (empty = dead)
    pub live: Vec<String>,
    /// `#rrggbb`
    pub color: String,
    pub objs: Vec<ElementId>,
    pub focus: bool,
}

/// Devices the switching state highlights (coil on, operated, tripped, forced).
#[derive(Serialize, Clone, Debug)]
pub struct SimMark {
    pub color: String,
    pub objs: Vec<ElementId>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimPage {
    pub page: i64,
    pub wires: Vec<SimGroup>,
    pub devices: Vec<SimMark>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SimFocus {
    pub pot: usize,
    pub name: String,
    pub live: Vec<String>,
    pub pages: Vec<i64>,
}

/// Wires of a short circuit on a sheet.
#[derive(Serialize, Clone, Debug)]
pub struct SimShortPage {
    pub page: i64,
    pub objs: Vec<ElementId>,
}

/// A short circuit: sources of different potentials (phase and return, two phases) are connected through closed
/// switching elements. The UI draws the wires in red.
#[derive(Serialize, Clone, Debug)]
pub struct SimShort {
    /// the sources that meet, e.g. `L+`, `0V`
    pub potentials: Vec<String>,
    /// the closed switching elements in between (tag and pins)
    pub contacts: Vec<String>,
    /// wires and dots per sheet
    pub pages: Vec<SimShortPage>,
    /// plain text, e.g. "Kurzschluss zwischen L+ und 0V über -K1 (13–14)"
    pub message: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimView {
    pub on: bool,
    pub gen: u64,
    /// false: the coils switch continuously (oscillating circuit)
    pub stable: bool,
    pub focus: Option<SimFocus>,
    pub pages: Vec<SimPage>,
    /// short circuits in the current switching state (empty: none)
    pub shorts: Vec<SimShort>,
}

/// A device in the area or on the sheet: state and colour.
#[derive(Serialize, Clone, Debug)]
pub struct SimDevice {
    pub sym: kxmodel::PlacementId,
    pub page: i64,
    pub tag: String,
    pub state: String,
    /// "spule", "taster", "schutz", "last"
    pub kind: &'static str,
    /// coil or load energised, push button operated, protective device tripped
    pub active: bool,
    pub color: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct SimTimer {
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    /// "an" (on-delay) or "aus" (off-delay)
    pub kind: &'static str,
    /// "aus", "Zeit läuft", "Kontakte geschaltet", "fällt ab, Zeit läuft"
    pub phase: &'static str,
    pub waiting: bool,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct SimClick {
    /// a device was operated or a potential chosen
    pub handled: bool,
    pub message: String,
}
