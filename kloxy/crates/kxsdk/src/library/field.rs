//! Company library with HVAC field devices: sensors, switches,
//! actuators and an I/O box with two text lines, each with the fields the linked texts need
//! (BMK, Text 1 = AKS, Bezeichnung, Typ, Text 2, Bemerkung, Ort) and named connections.
//! Group P holds the principle symbols (`principle`).
//!
//! EWF's own libraries have these devices without free text fields, so label templates
//! (`labels`) have nowhere to write. These symbols close that gap. The format layer writes them into
//! `<company folder>/Symbole/Firma HLK.ewl`, so the drawings stay readable for colleagues working in EWF (to be
//! confirmed on a Mac).
//!
//! Connection names follow common practice: sensors `G` (24 V), `G0` (0 V), `U` (signal); actuators
//! `1` (⊥/−), `2` (~/+), `3` (Y control), `5` (U feedback).

use super::sketch::{self, finish, Sketch, NARROW};
use kxmodel::library::{GroupContent, LibraryContent, WriteLibrary};
use kxmodel::symbol::{SymbolDefinition, SymbolPin, TextField};
use kxmodel::{Field, Role};
use std::path::{Path, PathBuf};

/// Name of the library folder (without `.ewl`) and its sector.
pub const LIB_NAME: &str = "Firma HLK";
pub const SECTOR: (&str, &str) = ("FH", "Firma HLK");

/// The text fields left of a device, right-aligned against it: BMK, AKS, Bezeichnung, Typ, Text 2,
/// Bemerkung, Ort (top to bottom).
fn side_fields(right: f64) -> Vec<TextField> {
    let mut y = 0.0;
    let mut out = Vec::new();
    for (field, size) in [(Field::Tag, 18.0), (Field::Text(1), 15.0), (Field::Desc, 15.0), (Field::Type, 12.0), (Field::Text(2), 12.0), (Field::Note, 12.0), (Field::Place, 12.0)] {
        y -= size + 1.0;
        out.push(sketch::field(field, [right - 120.0, y, 120.0, size], size, 2, NARROW));
    }
    out
}

fn pin(name: &str, at: [f64; 2], label: [f64; 4]) -> SymbolPin {
    sketch::pin(name, at, label, 12.0, 0, NARROW)
}

/// Connections along the top edge at x = 0, 20, 40 … with their names, written beside the 15 pt
/// line down to the body (like EWF's own switches).
fn top_pins(names: &[&str]) -> Vec<SymbolPin> {
    names.iter().enumerate().map(|(k, n)| pin(n, [20.0 * k as f64, 0.0], [20.0 * k as f64 + 2.0, -13.0, 15.0, 12.0])).collect()
}

/// A device symbol with its frame as given.
#[allow(clippy::too_many_arguments)]
fn symbol(id: &str, name: &str, role: Role, family: &str, typ: &str, frame: [f64; 4], s: Sketch, fields: Vec<TextField>, pins: Vec<SymbolPin>) -> SymbolDefinition {
    let mut d = sketch::device(id, name, role, family, typ);
    (d.frame, d.drawing, d.fields, d.pins) = (frame, s.drawing, fields, pins);
    finish(d)
}

/// A box device (family `Ger_B`, `Ger_M` …): body below the connections, a 15 pt line from every connection to the
/// body.
fn boxed(id: &str, name: &str, family: &str, typ: &str, pins: &[&str], label: &str) -> SymbolDefinition {
    let n = pins.len().max(2) as f64;
    let w = 20.0 * (n - 1.0) + 20.0;
    let mut s = Sketch::new();
    s.rect(-10.0, -45.0, w, 30.0);
    for k in 0..pins.len() {
        let x = 20.0 * k as f64;
        s.line([x, 0.0], [x, -15.0]);
    }
    s.text([-6.0, -38.0, w - 8.0, 16.0], 13.0, label);
    symbol(id, name, Role::Main, family, typ, [-12.0, -47.0, w + 4.0, 49.0], s, side_fields(-14.0), top_pins(pins))
}

/// A switch (pressure, frost, flow …): normally closed contact between `1` (top) and `2` (bottom),
/// with the actuating box on the left (drawn like EWF's Temperaturschalter).
fn switch(id: &str, name: &str, typ: &str, label: &str) -> SymbolDefinition {
    let mut s = Sketch::new();
    s.rect(-30.0, -28.0, 16.0, 16.0).line([0.0, 0.0], [0.0, -10.0]).line([0.0, -10.0], [10.0, -30.0]).line([0.0, -28.0], [8.0, -28.0]).line([0.0, -30.0], [0.0, -40.0]);
    s.dashed(&[5.0, 3.0]).line([-14.0, -20.0], [5.0, -20.0]).solid();
    s.text([-29.0, -27.0, 14.0, 13.0], 11.0, label);
    let pins = vec![pin("1", [0.0, 0.0], [3.0, -12.0, 15.0, 12.0]), pin("2", [0.0, -40.0], [3.0, -43.0, 15.0, 12.0])];
    symbol(id, name, Role::Main, "Ger_B", typ, [-32.0, -42.0, 44.0, 44.0], s, side_fields(-34.0), pins)
}

/// I/O box with channel address, reference and two text lines (data point + device label),
/// like EWF's "SPS-Input/Output mit Text" with one more line.
fn io_box() -> SymbolDefinition {
    let f = |field: Field, rect: [f64; 4], size: f64| sketch::field(field, rect, size, 0, NARROW);
    let mut s = Sketch::new();
    s.width(0.25).line([110.0, 0.0], [110.0, -20.0]).width(1.0).rect(0.0, -60.0, 160.0, 60.0).width(0.25).line([0.0, -20.0], [160.0, -20.0]).line([0.0, -40.0], [160.0, -40.0]).width(1.0);
    let fields = vec![
        f(Field::Location, [113.0, -20.0, 45.0, 15.0], 15.0),
        f(Field::Desc, [40.0, -21.0, 65.0, 18.0], 18.0),
        f(Field::Text(1), [5.0, -41.0, 150.0, 18.0], 15.0),
        f(Field::Text(2), [5.0, -61.0, 150.0, 18.0], 15.0),
    ];
    symbol("FHD001", "I/O-Kasten mit 2 Textzeilen", Role::LinkedPart, "Mod_000", "", [-2.0, -62.0, 164.0, 64.0], s, fields, vec![pin("-", [0.0, -10.0], [5.0, -17.0, 15.0, 12.0])])
}

/// All groups of the company library.
pub fn groups() -> Vec<GroupContent> {
    vec![
        GroupContent::new(
            "B",
            "Fühler und Wächter",
            vec![
                ("001", boxed("FHB001", "Fühler passiv 2-Leiter (Pt1000, Ni1000, NTC)", "Ger_B", "<B-PASSIV>", &["1", "2"], "ϑ")),
                ("002", boxed("FHB002", "Fühler aktiv 0-10 V (G, G0, U)", "Ger_B", "<B-AKTIV>", &["G", "G0", "U"], "ϑ / U")),
                ("003", boxed("FHB003", "Messumformer 4-20 mA (+, -)", "Ger_B", "<B-MA>", &["+", "-"], "mA")),
                ("004", switch("FHB004", "Wächter, Öffner (Druck, Frost, Strömung)", "<B-WAECHTER>", "")),
            ],
        ),
        GroupContent::new(
            "M",
            "Antriebe",
            vec![
                ("001", boxed("FHM001", "Stellantrieb stetig 0-10 V (1, 2, 3, 5)", "Ger_M", "<M-STETIG>", &["1", "2", "3", "5"], "M  0-10 V")),
                ("002", boxed("FHM002", "Stellantrieb 3-Punkt (1, 2, 3)", "Ger_M", "<M-3PKT>", &["1", "2", "3"], "M  3-P")),
                ("003", boxed("FHM003", "Klappenantrieb Auf/Zu mit Federrücklauf (1, 2)", "Ger_M", "<M-AUFZU>", &["1", "2"], "M  F")),
            ],
        ),
        GroupContent::new("D", "SPS", vec![("001", io_box())]),
        GroupContent::new("P", "Prinzip HLK", crate::library::principle::symbols()),
    ]
}

/// The symbols of the company library.
pub fn library() -> LibraryContent {
    LibraryContent::new(LIB_NAME, SECTOR, groups())
}

/// Writes (or renews) the company library into `<company>/Symbole/` with `write` and returns its folder.
pub fn create_company_library(company_dir: &Path, write: WriteLibrary) -> std::io::Result<PathBuf> {
    let dir = company_dir.join("Symbole");
    let root = write(&dir, &library())?;
    // names of the connection points of the principle symbols; what was entered stays
    let mut table = crate::principle::ports::PortTable::load(&dir);
    table.fill_from(&crate::principle::ports::starter_table());
    table.save(&dir)?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sensors_have_the_fields_the_label_templates_write() {
        let lib = library();
        // 8 field devices (sensors, actuators, I/O box) and all principle symbols
        assert_eq!(lib.symbols().count(), 8 + crate::library::principle::symbols().len());
        let (_, _, s) = lib.symbols().find(|s| s.2.id == "FHB002").unwrap();
        for f in [Field::Tag, Field::Text(1), Field::Desc, Field::Type, Field::Text(2), Field::Note, Field::Place] {
            assert!(s.fields.iter().any(|x| x.field == f), "{f:?}");
        }
        assert_eq!(s.pins.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["G", "G0", "U"]);
    }
}
