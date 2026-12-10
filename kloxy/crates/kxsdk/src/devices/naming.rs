use kxmodel::{Devices, PlacementId};

/// Whether a tag typed at this view renames its device rather than giving the view to the device of that name: the
/// view carries the device (it is no contact or further terminal of a main symbol) and the device has more views.
pub fn tag_renames_device(devs: &Devices, view: PlacementId) -> bool {
    let Some(p) = devs.placement(view) else { return false };
    p.master.is_none() && p.device.and_then(|d| devs.device(d)).is_some_and(|d| d.placements.len() > 1)
}
