//! What is wrong with the views of devices.

use super::connections::{connections, shows_connections};
use kxmodel::{DeviceId, Devices, PlacementId};

#[derive(Clone, Debug, PartialEq)]
pub enum DeviceFinding {
    /// the same connection drawn on more than one view of the device
    ShownTwice { device: DeviceId, name: String, views: Vec<PlacementId> },
    /// a part or a view that belongs to no device (no tag of its own, no main symbol)
    Loose { view: PlacementId },
}

/// Findings over all devices of a project, devices in id order.
pub fn findings(devs: &Devices) -> Vec<DeviceFinding> {
    let mut out = Vec::new();
    for d in devs.devices() {
        for s in connections(devs, d.id).into_iter().filter(|s| s.views.len() > 1) {
            out.push(DeviceFinding::ShownTwice { device: d.id, name: s.name, views: s.views });
        }
    }
    for p in devs.placements().iter().filter(|p| p.role != kxmodel::Role::Main && p.role != kxmodel::Role::Other && shows_connections(p)) {
        if devs.device_of(p.id).is_none() {
            out.push(DeviceFinding::Loose { view: p.id });
        }
    }
    out
}
