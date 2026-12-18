//! Own electrical symbols of the company library «Firma Elektro» (sector FE): terminals, conductors, references,
//! protection and switching devices, contactors and relays with contact mirror, contacts, push buttons, indicators, power supply,
//! motor, heater, sensors and outlets. The drawings are our own,
//! after IEC 60617 (circle for terminals, switching element with a cross for circuit breakers, bar for
//! the isolating function, circle with «M 3~» for the three-phase motor, resistor with a temperature arrow for the sensor).
//!
//! What is not design follows fixed conventions, so kits (`kits`), rails, field feeders
//! (`feldabgang`) and articles (`kxcatalog`) find the symbols and wire them right: role and family (`Kle_X`,
//! `Kon_Q` …), name, article group (`<QMS3L>` …), position of the pins on the 20 pt grid and position of the
//! text fields. So the library replaces the electrical symbols of third-party libraries in everything
//! kloxy draws itself.
//!
//! Contactors and relays carry their contact mirror (slots of the contact kinds `L1_0`, `NC_0`, `NO_0`, `NS_0` with the
//! contact numbers); a linked contact with the same tag takes the matching place (family `Kon_NC` = make, `Kon_NO` =
//! break, `Kon_NS` = changeover, `Kon_3L` = main contact). Contacts are named as the simulation expects («Schliesser», «Öffner», «Umschalter»,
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

use kxmodel::library::{LibraryContent, WriteLibrary};
use std::path::{Path, PathBuf};

pub use catalog::groups;
pub(crate) use templates::vorlage;

/// Name of the library folder (without `.ewl`) and its sector.
pub const LIB_NAME: &str = "Firma Elektro";
pub const SECTOR: (&str, &str) = ("FE", "Firma Elektro");

/// The device terminal: one terminal of a device drawn elsewhere.
pub const DEVICE_TERMINAL: &str = "FEX007";

/// The device terminal as a symbol (the same symbol the library holds).
pub fn device_terminal() -> kxmodel::symbol::SymbolDefinition {
    terminals::geraeteklemme()
}

/// The device name: the tag of a device at its dashed frame.
pub const DEVICE_NAME: &str = "FEX008";

/// The device name as a symbol.
pub fn device_name() -> kxmodel::symbol::SymbolDefinition {
    terminals::geraetename()
}

/// The symbols of the library.
pub fn library() -> LibraryContent {
    LibraryContent::new(LIB_NAME, SECTOR, groups())
}

/// Writes (or renews) the library in `<Firma>/Symbole/` with `write` and returns its folder.
pub fn create_electro_library(company_dir: &Path, write: WriteLibrary) -> std::io::Result<PathBuf> {
    write(&company_dir.join("Symbole"), &library())
}

/// A bus is represented as a bundled connection. Protocol-specific conductor pinouts belong to
/// device profiles. Keep each switch output electrically separate from every other output.
pub fn bus_connector(kind: &str, pin: &str) -> kxmodel::symbol::SymbolDefinition {
    use crate::library::sketch::{self, Sketch, HELVETICA};
    use kxmodel::{Field, Role};
    let (id, family) = match kind {
        "Klemme" => ("GBX001", "Kle_X"),
        "Kabel" => ("GBW001", "Kab_W"),
        "Port" => ("GBA001", "Ger_A"),
        "Abschluss" => ("GBR001", "Ger_R"),
        "Versorgung" => ("GBG001", "Ger_G"),
        _ => ("GBA002", "Ger_A"),
    };
    let mut d = sketch::device(id, kind, Role::Main, family, "");
    let mut s = Sketch::new();
    s.width(0.8);
    match kind {
        "Klemme" => {
            s.rect(-4., -4., 8., 8.);
        }
        "Kabel" => {
            s.line([-4., -5.], [4., 5.]);
        }
        "Abschluss" => {
            s.rect(-8., -4., 16., 8.);
        }
        "Versorgung" => {
            s.oval(-6., -6., 12., 12.).line([-3., 0.], [3., 0.]).line([0., -3.], [0., 3.]);
        }
        _ => {
            s.rect(0., -8., 38., 16.);
        }
    }
    d.pins = vec![sketch::pin(pin, [0., 0.], [3., -4., 32., 9.], 7., 1, HELVETICA)];
    d.drawing = s.drawing;
    d.fields = vec![sketch::field(Field::Tag, [-22., 9., 64., 10.], 8., 1, HELVETICA)];
    d.frame = [-9., -9., 48., 29.];
    sketch::finish(d)
}

/// Continuation of a bundled connection on the following sheet.
pub fn bus_continuation(onward: bool) -> kxmodel::symbol::SymbolDefinition {
    terminals::verweis(if onward { "GBV001" } else { "GBV002" }, onward)
}
