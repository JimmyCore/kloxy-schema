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

    /// Plugs the card into slot `at.1` of the carrier `at.0`, or takes it out (`None`); returns whether that changed anything.
    pub fn set_seat(&mut self, card: DeviceId, at: Option<(DeviceId, &str)>) -> Result<bool, EditError> {
        let mut attrs = self.device_attrs(card);
        if attrs.set_seat(at) {
            return self.set_device_attrs(card, &attrs);
        }
        Ok(false)
    }

    /// Replaces the attributes of a device; returns whether that changed anything.
    pub fn set_device_attrs(&mut self, device: DeviceId, attrs: &DeviceAttrs) -> Result<bool, EditError> {
        let rec = self.folder.data.devices.iter_mut().find(|d| d.id == device.as_i64()).ok_or_else(|| EditError::Refused("Das Gerät gibt es im Projekt nicht.".into()))?;
        let new = map::attrs_rec(attrs);
        Ok(std::mem::replace(&mut rec.attrs, new.clone()) != new)
    }

    /// The path rule while it is on; `None` when it is off or was never set up.
    pub fn path_rule(&self) -> Option<&PathTags> {
        self.path_settings().filter(|r| !r.off)
    }

    /// The settings of the header of an EWF project, once the project has them.
    pub fn header(&self) -> Option<&crate::file::ProjectHeader> {
        self.folder.data.project.header.as_ref()
    }

    /// Sets the settings of the header (`None`: the project has none); returns whether that changed anything.
    pub fn set_header(&mut self, header: Option<crate::file::ProjectHeader>) -> bool {
        std::mem::replace(&mut self.folder.data.project.header, header.clone()) != header
    }

    /// What the project keeps of the path rule, on or off: pattern, options and the tags given by hand.
    pub fn path_settings(&self) -> Option<&PathTags> {
        self.folder.data.project.path_tags.as_ref()
    }

    /// Replaces the settings of the path rule (their `off` says whether it runs); returns whether that changed
    /// anything. The tags marked as given by hand stay marked unless `settings` names others. The tags follow the rule
    /// with the next edit that applies it.
    pub fn set_path_settings(&mut self, settings: PathTags) -> bool {
        let project = &mut self.folder.data.project;
        let fixed = project.path_tags.as_ref().map(|r| r.fixed.clone()).unwrap_or_default();
        let new = PathTags { fixed: if settings.fixed.is_empty() { fixed } else { settings.fixed }, ..settings };
        project.path_tags.replace(new.clone()) != Some(new)
    }

    /// Puts the settings of the path rule as they are, the tags given by hand included (what another store holds);
    /// returns whether that changed anything.
    pub fn put_path_settings(&mut self, settings: Option<PathTags>) -> bool {
        std::mem::replace(&mut self.folder.data.project.path_tags, settings.clone()) != settings
    }

    /// Switches the path rule on or off with its settings kept; returns whether that changed anything. Switching off
    /// what was never set up changes nothing.
    pub fn set_path_rule_on(&mut self, on: bool) -> bool {
        let current = self.path_settings().cloned();
        match (current, on) {
            (Some(r), _) if r.off != on => false,
            (Some(r), _) => self.set_path_settings(PathTags { off: !on, ..r }),
            (None, true) => self.set_path_settings(PathTags::default()),
            (None, false) => false,
        }
    }

    /// Marks the tag of a device as given by hand, so the path rule leaves it (`on`), or gives it back to the rule;
    /// returns whether that changed anything. The mark is kept while the rule is off; a project that never had a rule
    /// gets its settings switched off.
    pub fn set_tag_fixed(&mut self, device: DeviceId, on: bool) -> bool {
        let rule = self.folder.data.project.path_tags.get_or_insert_with(|| PathTags { off: true, ..Default::default() });
        let had = rule.fixed.contains(&device.as_i64());
        match (had, on) {
            (false, true) => rule.fixed.push(device.as_i64()),
            (true, false) => rule.fixed.retain(|d| *d != device.as_i64()),
            _ => {
                // nothing to mark: do not leave empty settings behind
                if rule.off && *rule == (PathTags { off: true, ..Default::default() }) {
                    self.folder.data.project.path_tags = None;
                }
                return false;
            }
        }
        true
    }
}
