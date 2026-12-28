//! Port names of principle symbols: which connection point of a
//! symbol is "Saug", which "Druck", "A", "B", "AB" …
//!
//! EWF's `sPnt` (pipe/duct connection point of an HVAC symbol) has a position but no text. The
//! names therefore live next to the symbol libraries, in `<company folder>/Symbole/ports.json`, keyed
//! by the symbol id (`KTY003`, `FHP001`) and matched to the symbol's own `sPnt` by position. The
//! geometry always comes from the symbol, so a moved point cannot leave a stale name behind: a name
//! whose point is gone is ignored, a point without a name is called `P1`, `P2` …
//!
//! What comes with the program ([`starter_table`]): the names of the company principle symbols
//! (`principle`) and "Messstelle" for EWF's sensors, whose only point is the measuring
//! point. Names for EWF's own valves and exchangers are *not* guessed (which port of a
//! three-way valve is AB depends on how it is drawn and used); the symbol editor names them.

use kxmodel::symbol::SymbolDefinition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub const FILE: &str = "ports.json";

/// A named point.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PortName {
    pub pt: [f64; 2],
    pub name: String,
}

/// A port of a symbol as the editor and the pipe graph see it.
#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    pub pt: [f64; 2],
    pub name: String,
    /// the name was given (table), not made up (`P1`)
    pub named: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PortTable {
    pub version: u32,
    /// symbol id → names of its points
    pub symbols: BTreeMap<String, Vec<PortName>>,
}

/// Two points are the same point when they are this close (pt).
const SAME: f64 = 0.6;

/// The pipe connections drawn on a sheet, in drawing order: the element, its point and the symbol it belongs to.
pub fn points_of(m: &kxmodel::Sheet) -> Vec<(kxmodel::ElementId, [f64; 2], Option<kxmodel::PlacementId>)> {
    let mut points: Vec<&kxmodel::DevText> = m.dev_texts().filter(|t| t.field == kxmodel::Field::Point).collect();
    points.sort_by_key(|t| (m.pos_of(t.id), t.id));
    points.into_iter().filter_map(|t| Some((t.id, t.at?, t.placement.or_else(|| m.device_of(t.id).and_then(|d| d.placement))))).collect()
}

fn close(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() <= SAME && (a[1] - b[1]).abs() <= SAME
}

impl PortTable {
    pub fn path(dir: &Path) -> PathBuf {
        dir.join(FILE)
    }

    /// Reads `<dir>/ports.json` (`dir` = the `Symbole` folder of the company folder). A missing or
    /// damaged file gives an empty table.
    pub fn load(dir: &Path) -> PortTable {
        Self::load_for_edit(dir).unwrap_or_default()
    }

    /// Writers must preserve unreadable names instead of replacing them with defaults.
    pub fn load_for_edit(dir: &Path) -> std::io::Result<Self> {
        match std::fs::read(Self::path(dir)) {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }

    /// Writes the table (atomically).
    pub fn save(&self, dir: &Path) -> std::io::Result<()> {
        std::fs::create_dir_all(dir)?;
        let mut t = self.clone();
        t.version = 1;
        let json = serde_json::to_vec_pretty(&t).map_err(std::io::Error::other)?;
        let tmp = dir.join(format!("{FILE}.tmp"));
        std::fs::write(&tmp, json)?;
        std::fs::rename(&tmp, Self::path(dir))
    }

    /// Names given to a symbol (empty: none).
    pub fn names(&self, id: &str) -> &[PortName] {
        self.symbols.get(id).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// Sets the names of a symbol; unnamed points are not stored.
    pub fn set(&mut self, id: &str, names: Vec<PortName>) {
        let names: Vec<PortName> = names.into_iter().filter(|n| !n.name.trim().is_empty()).map(|n| PortName { pt: n.pt, name: n.name.trim().to_string() }).collect();
        if names.is_empty() {
            self.symbols.remove(id);
        } else {
            self.symbols.insert(id.to_string(), names);
        }
    }

    /// Adds the entries of `other` for symbols this table has no names for (the starter table never
    /// overrides what a person entered).
    pub fn fill_from(&mut self, other: &PortTable) {
        for (id, names) in &other.symbols {
            self.symbols.entry(id.clone()).or_insert_with(|| names.clone());
        }
    }

    /// The ports of a symbol: its own connection points with the names of this table.
    pub fn ports_of(&self, sym: &SymbolDefinition) -> Vec<Port> {
        self.ports_at(&sym.id, &sym.ports.iter().map(|p| p.at).collect::<Vec<_>>())
    }

    /// Names for points of the symbol `id`.
    pub fn ports_at(&self, id: &str, points: &[[f64; 2]]) -> Vec<Port> {
        let names = self.names(id);
        points
            .iter()
            .enumerate()
            .map(|(k, p)| match names.iter().find(|n| close(n.pt, *p)) {
                Some(n) => Port { pt: *p, name: n.name.clone(), named: true },
                None => Port { pt: *p, name: format!("P{}", k + 1), named: false },
            })
            .collect()
    }
}

/// The names that come with the program: company principle symbols and "Messstelle" for sensors.
pub fn starter_table() -> PortTable {
    let mut t = PortTable { version: 1, ..Default::default() };
    for (id, names) in crate::library::principle::principle_ports() {
        t.symbols.insert(id, names);
    }
    // EWF's sensors (HLK-Technik B): the one point is the measuring point
    for n in 1..=9 {
        t.symbols.insert(format!("KTB{n:03}"), vec![PortName { pt: [0.0, 0.0], name: "Messstelle".into() }]);
    }
    t
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_follow_the_points_and_unnamed_points_get_numbers() {
        let mut t = PortTable::default();
        t.set("KTY003", vec![PortName { pt: [-20.0, 0.0], name: "A".into() }, PortName { pt: [20.0, 0.0], name: " B ".into() }, PortName { pt: [0.0, 20.0], name: "  ".into() }]);
        assert_eq!(t.names("KTY003").len(), 2, "empty names are not stored");
        assert_eq!(t.names("KTY003")[1].name, "B", "trimmed");
        let p = t.ports_at("KTY003", &[[-20.0, 0.0], [20.3, 0.0], [0.0, 20.0]]);
        assert_eq!(p.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["A", "B", "P3"]);
        assert_eq!(p.iter().map(|p| p.named).collect::<Vec<_>>(), [true, true, false]);
        // a point that moved away loses its name instead of keeping a stale one
        let p = t.ports_at("KTY003", &[[-20.0, 5.0]]);
        assert_eq!(p[0].name, "P1");
        // clearing
        t.set("KTY003", vec![]);
        assert!(t.symbols.is_empty());
    }

    #[test]
    fn the_starter_table_never_overrides_what_was_entered() {
        let mut mine = PortTable::default();
        mine.set("KTB002", vec![PortName { pt: [0.0, 0.0], name: "Fühlerspitze".into() }]);
        mine.fill_from(&starter_table());
        assert_eq!(mine.names("KTB002")[0].name, "Fühlerspitze");
        assert_eq!(mine.names("KTB004")[0].name, "Messstelle", "what was missing is added");
        assert!(mine.names("KTY003").is_empty(), "no guesses for EWF's valves");
    }

    #[test]
    fn the_table_is_saved_and_read_again() {
        let temp = kxtest::Temp::new("ports");
        let dir = temp.path().to_path_buf();
        assert!(PortTable::load(&dir).symbols.is_empty(), "no file: empty");
        let mut t = PortTable::default();
        t.set("FHP001", vec![PortName { pt: [-20.0, 0.0], name: "Saug".into() }]);
        t.save(&dir).unwrap();
        assert_eq!(PortTable::load(&dir).names("FHP001")[0].name, "Saug");
        std::fs::write(PortTable::path(&dir), b"{ kaputt").unwrap();
        assert!(PortTable::load(&dir).symbols.is_empty(), "damaged file: empty, no crash");
        assert_eq!(PortTable::load_for_edit(&dir).unwrap_err().kind(), std::io::ErrorKind::InvalidData);
    }
}
