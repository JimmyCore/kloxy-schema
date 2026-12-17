//! What the project keeps of a device besides its sheets (supplied by others, options, add-ons, slot): the device
//! register.

use crate::workspace::Document;
use kxmodel::edit::EditError;
use kxmodel::{DeviceAttrs, DeviceId};

impl Document {
    /// The attributes of a device; none for a device the project does not have.
    pub fn device_attrs(&self, device: DeviceId) -> DeviceAttrs {
        self.kloxy.as_ref().map(|k| k.device_attrs(device)).unwrap_or_default()
    }

    /// The cards plugged into a slot of a carrier.
    pub fn seats(&self) -> Vec<kxsdk::api::project::sidecar::Seat> {
        self.kloxy.as_ref().map(|k| k.seats().into_iter().map(|(card, carrier, slot)| kxsdk::api::project::sidecar::Seat { card, carrier, slot }).collect()).unwrap_or_default()
    }

    /// Replaces the attributes of a device as one undo step; `false` when they were the same already. `page` is the sheet
    /// the user works on.
    pub fn set_device_attrs(&mut self, page: i64, device: DeviceId, attrs: &DeviceAttrs) -> Result<bool, EditError> {
        self.edit_kloxy(page, false, |k| k.set_device_attrs(device, attrs)).map(|e| e.value)
    }
}
