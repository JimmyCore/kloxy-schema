//! Own electrical symbols of the company library «Firma Elektro» (sector FE): terminals, conductors, references,
//! protection and switching devices, contactors and relays with contact mirror, contacts, push buttons, indicators, power supply,
//! motor, heater, sensors and outlets. The drawings are our own,
//! after IEC 60617 (circle for terminals, switching element with a cross for circuit breakers, bar for
//! the isolating function, circle with «M 3~» for the three-phase motor, resistor with a temperature arrow for the sensor).
//!
//! What is not design follows the EWF format, so kits (`kits`), rails, field feeders
//! (`feldabgang`) and articles (`kxcatalog`) find the symbols and wire them right: kind (`MKle_X`,
//! `MKon_Q` …), name, article group (`<QMS3L>` …), position of the pins on the 20 pt grid and position of the
//! text fields. So the library replaces the electrical symbols of third-party libraries in everything
//! kloxy draws itself.
//!
//! Contactors and relays carry their contact mirror as in EWF (`sQue` with kind `L1_0`, `NC_0`, `NO_0`, `NS_0` and
//! the contact numbers as `qPin`, see `kxewf::session::xref`); a contact with the same tag takes
//! the matching place (`LKon_NC` = make, `LKon_NO` = break, `LKon_NS` = changeover, `LKon_3L` =
//! main contact). Contacts are named as the simulation expects («Schliesser», «Öffner», «Umschalter»,
//! «Hauptkontakt»).
//!
//! Coordinates as in the format: unit pt, y up, insertion point = first pin at the top.
//! Lines 1 pt, bodies filled white (the wire behind a terminal disappears).

mod catalog;
mod coils;
mod contacts;
mod devices;
mod draw;
#[cfg(test)]
mod library_tests;
mod switchgear;
mod templates;
mod terminals;

use kxewf::symwrite::write_library;
use std::path::{Path, PathBuf};

pub use catalog::groups;
pub(crate) use templates::vorlage;

/// Name of the library folder (without `.ewl`) and its sector.
pub const LIB_NAME: &str = "Firma Elektro";
pub const SECTOR: (&str, &str) = ("FE", "Firma Elektro");

/// The device terminal: one terminal of a device drawn elsewhere.
pub const DEVICE_TERMINAL: &str = "FEX007";

/// The device terminal as a symbol, from its description (the same bytes the library holds).
pub fn device_terminal() -> kxewf::library::SymbolFile {
    kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&terminals::geraeteklemme())).expect("the device terminal reads back")
}

/// The device name: the tag of a device at its dashed frame.
pub const DEVICE_NAME: &str = "FEX008";

/// The device name as a symbol, from its description.
pub fn device_name() -> kxewf::library::SymbolFile {
    kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&terminals::geraetename())).expect("the device name reads back")
}

/// Writes (or renews) the library in `<Firma>/Symbole/` and returns its folder.
pub fn create_electro_library(company_dir: &Path) -> std::io::Result<PathBuf> {
    write_library(&company_dir.join("Symbole"), LIB_NAME, SECTOR, &groups())
}
