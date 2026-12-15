//! What the project keeps of a device besides its sheets (supplied by others, options, add-ons, slot), on either store:
//! the project file next to an EWF schematic, the device register of a kloxy schematic.

use crate::workspace::Document;
use kxmodel::edit::EditError;
use kxmodel::{DeviceAttrs, DeviceId};

impl Document {
    /// The attributes of a device; none for a device the project does not have.
    pub fn device_attrs(&self, device: DeviceId) -> DeviceAttrs {
        match (&self.session, &self.kloxy) {
            (Some(_), _) => self.kp.as_ref().map(|k| k.attrs_of(device)).unwrap_or_default(),
            (None, Some(k)) => k.device_attrs(device),
            _ => DeviceAttrs::default(),
        }
    }

    /// The cards plugged into a slot of a carrier.
    pub fn seats(&self) -> Vec<kxsdk::project::sidecar::Seat> {
        match (&self.session, &self.kloxy) {
            (Some(_), _) => self.kp.as_ref().map(|k| k.seats.clone()).unwrap_or_default(),
            (None, Some(k)) => k.seats().into_iter().map(|(card, carrier, slot)| kxsdk::project::sidecar::Seat { card, carrier, slot }).collect(),
            _ => Vec::new(),
        }
    }

    /// Replaces the attributes of a device as one undo step; `false` when they were the same already. `page` is the sheet
    /// the user works on. An EWF project keeps them in its project file, which the caller saves.
    pub fn set_device_attrs(&mut self, page: i64, device: DeviceId, attrs: &DeviceAttrs) -> Result<bool, EditError> {
        if self.session.is_none() {
            return self.edit_kloxy(page, false, |k| k.set_device_attrs(device, attrs)).map(|e| e.value);
        }
        let Some(kp) = self.kp.as_ref() else { return Err(EditError::Refused("Das gibt es nur in einem Schema, nicht im Einzelblatt.".into())) };
        if kp.attrs_of(device) == *attrs {
            return Ok(false);
        }
        self.checkpoint();
        self.mark_side();
        let changed = self.kp.as_mut().is_some_and(|k| k.set_attrs(device, attrs));
        Ok(changed)
    }
}
