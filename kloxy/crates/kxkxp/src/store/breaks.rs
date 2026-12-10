//! Break points of a kloxy schematic: read for the pairing rule of the model, and paired again with the location of the
//! counterpart written on each.

use super::book::read_error;
use super::text::{put_part_text, refresh_outline};
use super::Project;
use crate::file::{Item, Part, SheetFile};
use crate::map;
use kxmodel::breaks::{self, BreakPoint};
use kxmodel::edit::EditError;
use kxmodel::{DeviceId, Family, PlacementId};
use std::collections::HashMap;

/// The direction of every break point on sheet `f`, by placement.
fn directions(f: &SheetFile, out: &mut HashMap<i64, bool>) {
    for item in &f.items {
        let Item::Device(d) = item else { continue };
        if let (Some(p), Some(onward)) = (d.placement, breaks::direction(&Family::new(d.family.as_str()), map::role(d.role))) {
            out.insert(p, onward);
        }
    }
}

impl Project {
    /// The break points of the project in the order of the register: the direction from the symbol on its sheet, the
    /// potential and the device from the register.
    pub(super) fn break_points_now(&self) -> Vec<BreakPoint> {
        let data = &self.folder.data;
        let mut onward = HashMap::new();
        for s in &data.project.sheets {
            match self.folder.loaded(s.id) {
                Some(f) => directions(f, &mut onward),
                None => {
                    if let Some(f) = self.folder.stored(s.id) {
                        directions(&f, &mut onward);
                    }
                }
            }
        }
        let numbers: HashMap<u32, i64> = data.project.sheets.iter().map(|s| (s.id, s.number)).collect();
        let tags: HashMap<i64, &str> = data.devices.iter().map(|d| (d.id, d.tag.as_str())).collect();
        data.placements
            .iter()
            .filter_map(|p| {
                Some(BreakPoint {
                    id: PlacementId::from_i64(p.id),
                    onward: *onward.get(&p.id)?,
                    page: *numbers.get(&p.sheet)?,
                    potential: p.pins.first().map(|n| n.trim().to_string()).unwrap_or_default(),
                    device: p.device.map(DeviceId::from_i64),
                    tag: p.device.and_then(|d| tags.get(&d)).map(|t| t.trim().to_string()).unwrap_or_default(),
                })
            })
            .collect()
    }

    /// Pairs all break points again: the counterpart on another sheet is the main link of a point, the one on its own
    /// sheet its partner; a point with a counterpart elsewhere shows its location, one without keeps its text.
    pub(super) fn link_breaks(&mut self) -> Result<(), EditError> {
        let ids: Vec<u32> = self.folder.data.project.sheets.iter().map(|s| s.id).collect();
        for id in &ids {
            self.folder.sheet(*id).map_err(read_error)?;
        }
        let links = breaks::pair(&self.break_points_now());
        let location: HashMap<i64, String> = self.folder.data.placements.iter().map(|p| (p.id, p.location.clone())).collect();
        let mut on_sheets: HashMap<i64, (Option<i64>, Option<String>)> = HashMap::new();
        for l in &links {
            let Some(rec) = self.folder.data.placements.iter_mut().find(|p| p.id == l.id.as_i64()) else { continue };
            rec.master = l.across.map(|p| p.as_i64());
            rec.partner = l.here.map(|p| p.as_i64());
            let shows = l.across.and_then(|p| location.get(&p.as_i64())).map(|at| format!("/{at}"));
            on_sheets.insert(rec.id, (rec.master, shows));
        }
        for id in ids {
            let f = self.folder.sheet(id).map_err(read_error)?;
            for item in f.items.iter_mut() {
                let Item::Device(d) = item else { continue };
                let Some((master, shows)) = d.placement.and_then(|p| on_sheets.get(&p)) else { continue };
                d.master = *master;
                // as EWF writes a cross reference: the text box fits the new text
                let Some(t) = shows else { continue };
                for p in d.parts.iter_mut() {
                    if matches!(p, Part::Text { field, text, .. } if field == "location" && text != t) {
                        put_part_text(p, t);
                    }
                }
                refresh_outline(d);
            }
        }
        // the register changed with the sheets: every model reads it
        self.forget_all();
        Ok(())
    }
}
