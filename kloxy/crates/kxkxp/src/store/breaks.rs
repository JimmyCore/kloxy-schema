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
        self.pair_breaks(None)
    }

    /// Store references for a newly routed potential without reassigning other circuits.
    pub fn link_potential(&mut self, name: &str) -> Result<(), EditError> {
        if name.trim().is_empty() {
            return Err(EditError::Refused("Potential fehlt.".into()));
        }
        self.pair_breaks(Some(name))
    }

    fn pair_breaks(&mut self, name: Option<&str>) -> Result<(), EditError> {
        let points: Vec<_> = self.break_points_now().into_iter().filter(|p| name.is_none_or(|n| p.potential == n)).collect();
        let pages: std::collections::HashSet<_> = points.iter().map(|b| b.page).collect();
        let ids: Vec<_> = self.folder.data.project.sheets.iter().filter(|s| name.is_none() || pages.contains(&s.number)).map(|s| s.id).collect();
        for id in &ids {
            self.folder.sheet(*id).map_err(read_error)?;
        }
        let links = breaks::pair(&points);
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

/// What refreshing the texts of a project changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refreshed {
    /// data fields of the forms
    pub fields: usize,
    /// cross reference texts of break points and contact mirrors
    pub references: usize,
}

impl Project {
    /// Brings the data fields of the forms, the cross reference texts of the break points and the contact mirrors up to
    /// date; only texts that differ change. The pairing of the break points stays as it is.
    pub fn refresh_texts(&mut self) -> Result<Refreshed, EditError> {
        let fields = self.refresh_fields(None)?;
        let ids: Vec<u32> = self.folder.data.project.sheets.iter().map(|s| s.id).collect();
        for id in &ids {
            self.folder.sheet(*id).map_err(read_error)?;
        }
        let location: HashMap<i64, &String> = self.folder.data.placements.iter().map(|p| (p.id, &p.location)).collect();
        let shows: HashMap<i64, String> = self.folder.data.placements.iter().filter_map(|p| location.get(&p.master?).filter(|at| !at.is_empty()).map(|at| (p.id, format!("/{at}")))).collect();
        let mut references = 0;
        for id in ids {
            let f = self.folder.sheet(id).map_err(read_error)?;
            for item in f.items.iter_mut() {
                let Item::Device(d) = item else { continue };
                let is_break = breaks::direction(&Family::new(d.family.as_str()), map::role(d.role)).is_some();
                let Some(t) = d.placement.filter(|_| is_break).and_then(|p| shows.get(&p)) else { continue };
                let mut moved = false;
                for p in d.parts.iter_mut() {
                    if matches!(p, Part::Text { field, text, .. } if field == "location" && text != t) {
                        put_part_text(p, t);
                        moved = true;
                    }
                }
                if moved {
                    refresh_outline(d);
                    references += 1;
                }
            }
        }
        references += super::place::refresh_mirrors(&mut self.folder);
        self.forget_all();
        Ok(Refreshed { fields, references })
    }
}
