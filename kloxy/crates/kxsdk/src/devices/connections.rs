//! The connections of a device, from what is drawn.

use kxmodel::{Class, DeviceId, Devices, PlacementId, PlacementInfo};

/// A connection of a device and the views that show it.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// name as printed (`13`, `L1`, terminal number)
    pub name: String,
    pub views: Vec<PlacementId>,
}

/// All views of a device: placements carrying its tag and the parts hanging on them, by id.
pub fn views(devs: &Devices, dev: DeviceId) -> Vec<&PlacementInfo> {
    let mut out: Vec<&PlacementInfo> = Vec::new();
    for p in devs.placements_of(dev) {
        out.push(p);
        out.extend(devs.parts_of(p.id).filter(|part| part.device.is_none()));
    }
    out.sort_by_key(|p| p.id);
    out.dedup_by_key(|p| p.id);
    out
}

/// Does a view show connections of its device? Page references and graphics do not.
pub(super) fn shows_connections(p: &PlacementInfo) -> bool {
    !matches!(p.class, Class::Break | Class::Other)
}

/// The connections of a device as drawn, in the order they first appear; unnamed pins are left out.
pub fn connections(devs: &Devices, dev: DeviceId) -> Vec<Shown> {
    let mut out: Vec<Shown> = Vec::new();
    for v in views(devs, dev).into_iter().filter(|v| shows_connections(v)) {
        for name in v.pins.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            match out.iter_mut().find(|s| s.name == name) {
                Some(s) if !s.views.contains(&v.id) => s.views.push(v.id),
                Some(_) => {}
                None => out.push(Shown { name: name.to_string(), views: vec![v.id] }),
            }
        }
    }
    out
}
