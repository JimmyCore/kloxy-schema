//! Cables of the register, drawn or not: added, changed, renamed and deleted without a sheet.

use super::text::{device_of_placement, parse_tag, show_tags};
use super::Project;
use crate::file::{self, CableRec};
use crate::map;
use kxmodel::edit::{Edit, EditError, RegisterEdit, Store};
use kxmodel::{CableAttrs, CableEnd, CableId, Core, ElementId, SheetId};
use std::collections::{BTreeMap, HashSet};

impl Project {
    /// Applies an operation on the cables of the register; gives the new cable of [`RegisterEdit::AddCable`].
    pub(super) fn apply_cable(&mut self, edit: &RegisterEdit) -> Result<Option<CableId>, EditError> {
        match edit {
            RegisterEdit::AddCable { tag, plant, place, attrs } => self.add_cable(tag, plant, place, attrs).map(Some),
            RegisterEdit::SetCable { cable, attrs, cores } => self.set_cable(*cable, attrs, cores).map(|_| None),
            RegisterEdit::RenameCable { cable, tag } => self.rename_cable(*cable, tag).map(|_| None),
            RegisterEdit::DeleteCable { cable } => self.delete_cable(*cable).map(|_| None),
        }
    }

    fn add_cable(&mut self, tag: &str, plant: &str, place: &str, attrs: &CableAttrs) -> Result<CableId, EditError> {
        let tag = self.cable_tag(tag)?;
        let (plant, place) = (plant.trim().trim_start_matches('='), place.trim().trim_start_matches('+'));
        self.check_free(None, &tag, plant, place)?;
        self.check_ends(attrs)?;
        let data = &mut self.folder.data;
        let id = data.devices.iter().map(|d| d.id).chain(data.cables.iter().map(|c| c.id)).max().unwrap_or(0) + 1;
        data.project.next_device = data.project.next_device.max(id + 1);
        let mut rec = CableRec { id, tag, plant: plant.to_string(), place: place.to_string(), ..CableRec::default() };
        map::put_cable_data(&mut rec, attrs, &[]);
        data.cables.push(rec);
        Ok(CableId::from_i64(id))
    }

    fn set_cable(&mut self, cable: CableId, attrs: &CableAttrs, cores: &[Core]) -> Result<(), EditError> {
        self.check_ends(attrs)?;
        let mut names = HashSet::new();
        if cores.iter().any(|k| k.name.trim().is_empty() || !names.insert(k.name.trim())) {
            return Err(EditError::Refused("Jede Ader braucht einen eigenen Namen.".into()));
        }
        let rec = self.cable_rec_mut(cable)?;
        map::put_cable_data(rec, attrs, cores);
        Ok(())
    }

    fn rename_cable(&mut self, cable: CableId, tag: &str) -> Result<(), EditError> {
        let tag = self.cable_tag(tag)?;
        let rec = self.cable_rec_mut(cable)?;
        let (plant, place) = (rec.plant.clone(), rec.place.clone());
        self.check_free(Some(cable.as_i64()), &tag, &plant, &place)?;
        self.cable_rec_mut(cable)?.tag = tag;
        show_tags(&mut self.folder, &[cable.as_i64()]);
        self.forget_all();
        Ok(())
    }

    /// The views of the cable go sheet by sheet as a delete on the sheet would take them, its cores leave the
    /// conductors they carry; then the cable.
    fn delete_cable(&mut self, cable: CableId) -> Result<(), EditError> {
        let id = cable.as_i64();
        self.cable_rec_mut(cable)?;
        for number in kxmodel::edit::Book::sheets(self).into_iter().map(|s| s.number) {
            let Some(sheet) = self.sheet_numbered(number) else { continue };
            let Some(model) = Store::sheet(self, sheet) else { continue };
            let carried: Vec<ElementId> = model.conductors.iter().filter(|c| c.attrs.core.as_ref().is_some_and(|k| k.value.cable == cable)).map(|c| c.id).collect();
            for conductor in carried {
                self.apply(&Edit::SetCore { sheet, conductor, core: None })?;
            }
        }
        let placements = &self.folder.data.placements;
        let mut views: BTreeMap<u32, Vec<kxmodel::PlacementId>> = BTreeMap::new();
        for p in placements.iter().filter(|p| device_of_placement(placements, p.id) == Some(id)) {
            views.entry(p.sheet).or_default().push(kxmodel::PlacementId::from_i64(p.id));
        }
        for (sheet, pids) in views {
            let sheet = SheetId::from_u32(sheet);
            self.folder.sheet(sheet.as_u32()).map_err(|_| EditError::NoSheet(sheet))?;
            let model = Store::sheet(self, sheet).ok_or(EditError::NoSheet(sheet))?;
            let ids: Vec<ElementId> = pids.iter().filter_map(|p| model.group_by_placement(*p)).flat_map(|g| g.members.iter().copied()).collect();
            if !ids.is_empty() {
                self.apply(&Edit::Delete { sheet, ids })?;
            }
        }
        let data = &mut self.folder.data;
        data.cables.retain(|c| c.id != id);
        for p in data.placements.iter_mut().filter(|p| p.cable == Some(id)) {
            p.cable = None;
        }
        if let Some(rule) = data.project.path_tags.as_mut() {
            rule.fixed.retain(|d| *d != id);
        }
        self.forget_all();
        Ok(())
    }

    fn cable_rec_mut(&mut self, cable: CableId) -> Result<&mut CableRec, EditError> {
        self.folder.data.cables.iter_mut().find(|c| c.id == cable.as_i64()).ok_or_else(|| EditError::Refused("Dieses Kabel gibt es nicht (mehr).".to_string()))
    }

    /// The tag as the project writes it; plant and place have fields of their own.
    fn cable_tag(&self, input: &str) -> Result<String, EditError> {
        let (plant, place, tag) = parse_tag(input, self.folder.data.project.tag_rule);
        if plant.is_some() || place.is_some() {
            return Err(EditError::Refused("Anlage und Ort stehen in eigenen Feldern, nicht im Kennzeichen.".into()));
        }
        if tag.is_empty() {
            return Err(EditError::Refused("Kennzeichen darf nicht leer sein.".into()));
        }
        Ok(tag)
    }

    /// Devices and cables share the tags of a plant and place; a break carries the tag of its source and occupies none.
    fn check_free(&self, own: Option<i64>, tag: &str, plant: &str, place: &str) -> Result<(), EditError> {
        let data = &self.folder.data;
        let devices = data.devices.iter().filter(|d| d.class != file::Class::Break).map(|d| (d.id, &d.tag, &d.plant, &d.place));
        let mut all = devices.chain(data.cables.iter().map(|c| (c.id, &c.tag, &c.plant, &c.place)));
        match all.any(|(i, t, pl, pc)| Some(i) != own && t.eq_ignore_ascii_case(tag) && pl == plant && pc == place) {
            true => Err(EditError::Refused(format!("-{tag} gibt es schon."))),
            false => Ok(()),
        }
    }

    /// A cable starts and ends at a device of the register or at a place.
    fn check_ends(&self, attrs: &CableAttrs) -> Result<(), EditError> {
        for end in [&attrs.from, &attrs.to].into_iter().flatten() {
            if let CableEnd::Device(d) = &end.value {
                if !self.folder.data.devices.iter().any(|x| x.id == d.as_i64()) {
                    return Err(EditError::Refused(format!("Das Gerät {} am Kabelende gibt es nicht.", d.as_i64())));
                }
            }
        }
        Ok(())
    }
}
