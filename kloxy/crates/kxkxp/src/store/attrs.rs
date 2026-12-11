//! What the project keeps of a device besides its sheets: the attributes set by hand and the tags the path rule leaves.

use super::Project;
use crate::file::PathTags;
use crate::map;
use kxmodel::edit::EditError;
use kxmodel::{DeviceAttrs, DeviceId};

impl Project {
    /// The attributes of a device; none for a device the project does not have.
    pub fn device_attrs(&self, device: DeviceId) -> DeviceAttrs {
        self.folder.data.devices.iter().find(|d| d.id == device.as_i64()).map(|d| map::attrs(&d.attrs)).unwrap_or_default()
    }

    /// Every card that sits in a slot: card, carrier and slot, by card.
    pub fn seats(&self) -> Vec<(DeviceId, DeviceId, String)> {
        let seat = |d: &crate::file::DeviceRec| d.attrs.seat.as_ref().map(|s| (DeviceId::from_i64(d.id), DeviceId::from_i64(s.carrier), s.slot.clone()));
        self.folder.data.devices.iter().filter_map(seat).collect()
    }

    /// Replaces the attributes of a device; returns whether that changed anything.
    pub fn set_device_attrs(&mut self, device: DeviceId, attrs: &DeviceAttrs) -> Result<bool, EditError> {
        let rec = self.folder.data.devices.iter_mut().find(|d| d.id == device.as_i64()).ok_or_else(|| EditError::Refused("Das Gerät gibt es im Projekt nicht.".into()))?;
        let new = map::attrs_rec(attrs);
        Ok(std::mem::replace(&mut rec.attrs, new.clone()) != new)
    }

    /// The path rule of the project, `None` = tags numbered on.
    pub fn path_rule(&self) -> Option<&PathTags> {
        self.folder.data.project.path_tags.as_ref()
    }

    /// Sets the path rule (`None` = number on); the tags marked as given by hand stay marked. Returns whether that
    /// changed anything. The tags follow the new rule with the next edit that applies it.
    pub fn set_path_rule(&mut self, rule: Option<PathTags>) -> bool {
        let project = &mut self.folder.data.project;
        let fixed = project.path_tags.as_ref().map(|r| r.fixed.clone()).unwrap_or_default();
        let new = rule.map(|r| PathTags { fixed: if r.fixed.is_empty() { fixed } else { r.fixed }, ..r });
        std::mem::replace(&mut project.path_tags, new.clone()) != new
    }

    /// Marks the tag of a device as given by hand, so the path rule leaves it (`on`), or gives it back to the rule;
    /// returns whether that changed anything. Without a path rule there is nothing to mark.
    pub fn set_tag_fixed(&mut self, device: DeviceId, on: bool) -> bool {
        let Some(rule) = self.folder.data.project.path_tags.as_mut() else { return false };
        let had = rule.fixed.contains(&device.as_i64());
        match (had, on) {
            (false, true) => rule.fixed.push(device.as_i64()),
            (true, false) => rule.fixed.retain(|d| *d != device.as_i64()),
            _ => return false,
        }
        true
    }
}
