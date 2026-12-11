//! A drawing kept apart from any sheet: elements as a kloxy sheet keeps them, with the placements, devices and symbol
//! definitions they name. A macro is one, and the drawing of a typical.

use crate::file::{DeviceRec, Item, PlacementRec, ProjectData, Rect, SheetFile, SymbolRec};
use crate::store::Project;
use kxmodel::ElementId;
use kxmodel::SheetId;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Drawing {
    /// in drawing order, with the ids they had on their sheet
    pub items: Vec<Item>,
    pub placements: Vec<PlacementRec>,
    pub devices: Vec<DeviceRec>,
    pub symbols: Vec<SymbolRec>,
}

/// Extension of a drawing kept as a file.
pub const EXTENSION: &str = "kxd";

impl Drawing {
    /// The drawing as the text of its file.
    pub fn to_text(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// The drawing of a file's text. Text over the limits of the files ([`crate::io::MAX_FILE_BYTES`],
    /// [`crate::io::MAX_DEPTH`]) is refused with a message that names the limit.
    pub fn from_text(text: &str) -> Result<Drawing, String> {
        if text.len() > crate::io::MAX_FILE_BYTES {
            return Err(format!("Die Zeichnung ist zu gross: {} MB, erlaubt sind höchstens {} MB.", text.len().div_ceil(1024 * 1024), crate::io::MAX_FILE_BYTES / (1024 * 1024)));
        }
        if crate::io::depth(text) > crate::io::MAX_DEPTH {
            return Err(format!("Die Zeichnung ist zu tief verschachtelt, erlaubt sind höchstens {} Ebenen.", crate::io::MAX_DEPTH));
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }

    /// The drawing of a file, read within the limits of the files.
    pub fn load(path: &std::path::Path) -> Result<Drawing, String> {
        let data = crate::io::read_limited(path).map_err(|e| e.to_string())?;
        Drawing::from_text(&String::from_utf8(data).map_err(|_| "Die Zeichnung ist kein gültiger UTF-8-Text.".to_string())?)
    }

    /// The elements `ids` of sheet `f` (a device whole when one of its parts is named; form parts never), in drawing
    /// order, with what `data` keeps of them. The potentials of wires are the project's: a drawing carries none.
    pub fn of(f: &SheetFile, data: &ProjectData, ids: &[ElementId]) -> Drawing {
        let want: HashSet<u32> = ids.iter().map(|i| i.as_u32()).collect();
        let named = |item: &Item| match item {
            Item::Device(d) => !d.locked && (want.contains(&d.id) || d.parts.iter().any(|p| want.contains(&p.id()))),
            Item::Form { .. } => false,
            other => want.contains(&other.id()),
        };
        let pos: HashMap<u32, usize> = f.head.order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        let mut items: Vec<Item> = f.items.iter().filter(|i| named(i)).cloned().collect();
        items.sort_by_key(|i| pos.get(&i.id()).copied().unwrap_or(usize::MAX));
        for item in items.iter_mut() {
            if let Item::Wire { potential, .. } = item {
                *potential = None;
            }
        }
        let placed: BTreeSet<i64> = items.iter().filter_map(|i| if let Item::Device(d) = i { d.placement } else { None }).collect();
        let placements: Vec<PlacementRec> = data.placements.iter().filter(|p| placed.contains(&p.id)).cloned().collect();
        let used: BTreeSet<i64> = placements.iter().filter_map(|p| p.device).collect();
        let devices = data.devices.iter().filter(|d| used.contains(&d.id)).cloned().collect();
        let names: BTreeSet<&str> = items.iter().filter_map(|i| if let Item::Device(d) = i { Some(d.symbol.as_str()) } else { None }).collect();
        let symbols = data.symbols.iter().filter(|s| names.contains(s.name.as_str())).cloned().collect();
        Drawing { items, placements, devices, symbols }
    }

    /// The elements `ids` of sheet `sheet` of project `p`; `None` when the sheet is not there.
    pub fn capture(p: &mut Project, sheet: SheetId, ids: &[ElementId]) -> Option<Drawing> {
        p.folder.sheet(sheet.as_u32()).ok()?;
        Some(Drawing::of(p.folder.loaded(sheet.as_u32())?, &p.folder.data, ids))
    }

    /// The box around everything drawn: x0, y0, x1, y1; `None` when there is nothing.
    pub fn bbox(&self) -> Option<Rect> {
        let mut b: Option<Rect> = None;
        let mut add = |r: Rect| {
            b = Some(match b {
                None => r,
                Some(a) => [a[0].min(r[0]), a[1].min(r[1]), a[2].max(r[2]), a[3].max(r[3])],
            })
        };
        let pt = |p: [f64; 2]| [p[0], p[1], p[0], p[1]];
        for item in &self.items {
            match item {
                Item::Wire { a, b, .. } => {
                    add(pt(*a));
                    add(pt(*b));
                }
                Item::Line { a, b, outline, .. } => match outline {
                    Some(o) => add(*o),
                    None => {
                        add(pt(*a));
                        add(pt(*b));
                    }
                },
                Item::Junction { at, .. } => add(pt(*at)),
                Item::Text { at, area, .. } => add(area.unwrap_or(pt(*at))),
                Item::DeviceText { at, area, .. } => {
                    if let Some(r) = area.or(at.map(pt)) {
                        add(r);
                    }
                }
                Item::Shape { outline: Some(o), .. } => add(*o),
                Item::Device(d) => add(d.outline.unwrap_or(pt(d.at))),
                _ => {}
            }
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{Class, Device, Part, Role};

    fn device(id: u32, placement: i64, symbol: &str, at: [f64; 2]) -> Item {
        Item::Device(Device {
            id,
            placement: Some(placement),
            master: None,
            symbol: symbol.into(),
            article: String::new(),
            class: Class::Equipment,
            role: Role::Main,
            family: String::new(),
            at,
            turn: 0,
            mirror: false,
            outline: Some([at[0] - 5.0, at[1] - 5.0, at[0] + 5.0, at[1] + 5.0]),
            frame: None,
            locked: false,
            parts: vec![Part::Symbol { id: id + 1, outline: None }],
        })
    }

    #[test]
    fn a_drawing_reads_back_from_its_text() {
        let d = Drawing { items: vec![device(1, 7, "A", [10.0, 10.0]), Item::Junction { id: 5, at: [100.0, 0.0] }], ..Default::default() };
        assert_eq!(Drawing::from_text(&d.to_text()), Ok(d));
        assert!(Drawing::from_text("no").is_err());
    }

    #[test]
    fn the_box_takes_devices_by_their_outline_and_points_as_they_are() {
        let d = Drawing { items: vec![device(1, 7, "A", [10.0, 10.0]), Item::Junction { id: 5, at: [100.0, 0.0] }], ..Default::default() };
        assert_eq!(d.bbox(), Some([5.0, 0.0, 100.0, 15.0]));
        assert_eq!(Drawing::default().bbox(), None);
    }
}
