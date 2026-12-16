//! Company library with HVAC field devices: sensors, switches,
//! actuators and an I/O box with two text lines, each with the fields the linked texts need
//! (BMK, Text 1 = AKS, Bezeichnung, Typ, Text 2, Bemerkung, Ort) and named connections.
//! Group P holds the principle symbols (`principle`).
//!
//! EWF's own libraries have these devices without free text fields, so label templates
//! (`labels`) have nowhere to write. These symbols close that gap. They are written in EWF's
//! format (`kxewf::symwrite`) into `<company folder>/Symbole/Firma HLK.ewl`, so the drawings stay
//! readable for colleagues working in EWF (to be confirmed on a Mac).
//!
//! Connection names follow common practice: sensors `G` (24 V), `G0` (0 V), `U` (signal); actuators
//! `1` (⊥/−), `2` (~/+), `3` (Y control), `5` (U feedback).

use kxewf::symwrite::{write_library, DrawText, FieldSpec, GroupSpec, PinSpec, SymbolSpec};
use std::path::{Path, PathBuf};

/// Name of the library folder (without `.ewl`) and its sector.
pub const LIB_NAME: &str = "Firma HLK";
pub const SECTOR: (&str, &str) = ("FH", "Firma HLK");

/// The text fields left of a device, right-aligned against it: BMK, AKS, Bezeichnung, Typ, Text 2,
/// Bemerkung, Ort (top to bottom).
fn side_fields(right: f64) -> Vec<FieldSpec> {
    let mut y = 0.0;
    let mut out = Vec::new();
    for (kind, size) in [("sKen", 18.0), ("sTx1", 15.0), ("sBez", 15.0), ("sTyp", 12.0), ("sTx2", 12.0), ("sBem", 12.0), ("sOrt", 12.0)] {
        y -= size + 1.0;
        out.push(FieldSpec { kind: kind.into(), rect: [right - 120.0, y, 120.0, size], size, just: 2, ..Default::default() });
    }
    out
}

/// Connections along the top edge at x = 0, 20, 40 … with their names, written beside the 15 pt
/// line down to the body (like EWF's own switches).
fn top_pins(names: &[&str]) -> Vec<PinSpec> {
    names.iter().enumerate().map(|(k, n)| PinSpec { name: n.to_string(), pt: [20.0 * k as f64, 0.0], rect: [20.0 * k as f64 + 2.0, -13.0, 15.0, 12.0], ..Default::default() }).collect()
}

/// A box device: body below the connections, a 15 pt line from every connection to the body.
fn boxed(id: &str, name: &str, kind: &str, typ: &str, pins: &[&str], label: &str) -> SymbolSpec {
    let n = pins.len().max(2) as f64;
    let w = 20.0 * (n - 1.0) + 20.0;
    let mut stream = vec![format!("Rect -10-45 {} 30", fmt(w))];
    for k in 0..pins.len() {
        let x = 20.0 * k as f64;
        stream.push(format!("Line {} 0 {}-15", fmt(x), fmt(x)));
    }
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: kind.into(),
        frame: [-12.0, -47.0, w + 4.0, 49.0],
        stream,
        texts: vec![DrawText { rect: [-6.0, -38.0, w - 8.0, 16.0], size: 13.0, text: label.into() }],
        typ: typ.into(),
        fields: side_fields(-14.0),
        pins: top_pins(pins),
        ..Default::default()
    }
}

fn fmt(v: f64) -> String {
    kxmodel::num::fmt_num(v)
}

/// A switch (pressure, frost, flow …): normally closed contact between `1` (top) and `2` (bottom),
/// with the actuating box on the left (drawn like EWF's Temperaturschalter).
fn switch(id: &str, name: &str, typ: &str, label: &str) -> SymbolSpec {
    SymbolSpec {
        id: id.into(),
        name: name.into(),
        kind: "MGer_B".into(),
        frame: [-32.0, -42.0, 44.0, 44.0],
        stream: vec![
            "Rect -30-28 16 16".into(),
            "Line 0 0 0-10".into(),
            "Line 0-10 10-30".into(),
            "Line 0-28 8-28".into(),
            "Line 0-30 0-40".into(),
            "lkind 5_3".into(),
            "Line -14-20 5-20".into(),
            "lkind 0".into(),
        ],
        texts: vec![DrawText { rect: [-29.0, -27.0, 14.0, 13.0], size: 11.0, text: label.into() }],
        typ: typ.into(),
        fields: side_fields(-34.0),
        pins: vec![
            PinSpec { name: "1".into(), pt: [0.0, 0.0], rect: [3.0, -12.0, 15.0, 12.0], ..Default::default() },
            PinSpec { name: "2".into(), pt: [0.0, -40.0], rect: [3.0, -43.0, 15.0, 12.0], ..Default::default() },
        ],
        ..Default::default()
    }
}

/// I/O box with channel address, reference and two text lines (data point + device label),
/// like EWF's "SPS-Input/Output mit Text" with one more line.
fn io_box() -> SymbolSpec {
    let f = |kind: &str, rect: [f64; 4], size: f64, just: i32| FieldSpec { kind: kind.into(), rect, size, just, ..Default::default() };
    SymbolSpec {
        id: "FHD001".into(),
        name: "I/O-Kasten mit 2 Textzeilen".into(),
        kind: "lMod_000".into(),
        frame: [-2.0, -62.0, 164.0, 64.0],
        stream: vec![
            "lsize 0.25".into(),
            "Line 110 0 110-20".into(),
            "lsize 1".into(),
            "Rect 0-60 160 60".into(),
            "lsize 0.25".into(),
            "Line 0-20 160-20".into(),
            "Line 0-40 160-40".into(),
            "lsize 1".into(),
        ],
        texts: vec![],
        typ: String::new(),
        fields: vec![
            f("sLge", [113.0, -20.0, 45.0, 15.0], 15.0, 0),
            f("sBez", [40.0, -21.0, 65.0, 18.0], 18.0, 0),
            f("sTx1", [5.0, -41.0, 150.0, 18.0], 15.0, 0),
            f("sTx2", [5.0, -61.0, 150.0, 18.0], 15.0, 0),
        ],
        pins: vec![PinSpec { name: "-".into(), pt: [0.0, -10.0], rect: [5.0, -17.0, 15.0, 12.0], ..Default::default() }],
        ..Default::default()
    }
}

/// All groups of the company library.
pub fn groups() -> Vec<GroupSpec> {
    let g = |code: &str, name: &str, list: Vec<(&str, SymbolSpec)>| GroupSpec { code: code.into(), name: name.into(), symbols: list.into_iter().map(|(i, s)| (i.to_string(), s)).collect() };
    vec![
        g(
            "B",
            "Fühler und Wächter",
            vec![
                ("001", boxed("FHB001", "Fühler passiv 2-Leiter (Pt1000, Ni1000, NTC)", "MGer_B", "<B-PASSIV>", &["1", "2"], "ϑ")),
                ("002", boxed("FHB002", "Fühler aktiv 0-10 V (G, G0, U)", "MGer_B", "<B-AKTIV>", &["G", "G0", "U"], "ϑ / U")),
                ("003", boxed("FHB003", "Messumformer 4-20 mA (+, -)", "MGer_B", "<B-MA>", &["+", "-"], "mA")),
                ("004", switch("FHB004", "Wächter, Öffner (Druck, Frost, Strömung)", "<B-WAECHTER>", "")),
            ],
        ),
        g(
            "M",
            "Antriebe",
            vec![
                ("001", boxed("FHM001", "Stellantrieb stetig 0-10 V (1, 2, 3, 5)", "MGer_M", "<M-STETIG>", &["1", "2", "3", "5"], "M  0-10 V")),
                ("002", boxed("FHM002", "Stellantrieb 3-Punkt (1, 2, 3)", "MGer_M", "<M-3PKT>", &["1", "2", "3"], "M  3-P")),
                ("003", boxed("FHM003", "Klappenantrieb Auf/Zu mit Federrücklauf (1, 2)", "MGer_M", "<M-AUFZU>", &["1", "2"], "M  F")),
            ],
        ),
        g("D", "SPS", vec![("001", io_box())]),
        g("P", "Prinzip HLK", crate::library::principle::symbols()),
    ]
}

/// Writes (or renews) the company library into `<company>/Symbole/` and returns its folder.
pub fn create_company_library(company_dir: &Path) -> std::io::Result<PathBuf> {
    let dir = company_dir.join("Symbole");
    let root = write_library(&dir, LIB_NAME, SECTOR, &groups())?;
    // names of the connection points of the principle symbols; what was entered stays
    let mut table = crate::principle::ports::PortTable::load(&dir);
    table.fill_from(&crate::principle::ports::starter_table());
    table.save(&dir)?;
    Ok(root)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxewf::library::SymbolFile;
    use kxmodel::library::Library;

    #[test]
    fn library_is_written_and_readable() {
        let dir = std::env::temp_dir().join(format!("kxsdk-fieldsym-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = create_company_library(&dir).unwrap();
        let lib = Library::open(&root);
        let mut n = 0;
        for g in groups() {
            for (_, spec) in g.symbols {
                let p = lib.find(&spec.id).unwrap_or_else(|| panic!("{} not found", spec.id));
                let s = SymbolFile::load(&p).unwrap();
                assert_eq!(s.id(), spec.id);
                assert_eq!(s.pins().len(), spec.pins.len());
                assert_eq!(s.raw.to_bytes(), std::fs::read(&p).unwrap(), "round trip {}", spec.id);
                n += 1;
            }
        }
        // 8 field devices (sensors, actuators, I/O box) and all principle symbols
        assert_eq!(n, 8 + crate::library::principle::symbols().len());
        // the sensors have the fields the label templates write
        let s = SymbolFile::load(&lib.find("FHB002").unwrap()).unwrap();
        let kinds: Vec<String> = s.objects.iter().map(|r| r.head_value()).collect();
        for k in ["sKen", "sTx1", "sBez", "sTyp", "sTx2", "sBem", "sOrt"] {
            assert!(kinds.contains(&k.to_string()), "{k} in {kinds:?}");
        }
        assert_eq!(s.pins().iter().map(|p| p.0.as_str()).collect::<Vec<_>>(), ["G", "G0", "U"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
