//! What is wrong with the views of devices.

use super::connections::{connections, shows_connections};
use kxmodel::{DeviceId, Devices, PlacementId, PlacementInfo};

#[derive(Clone, Debug, PartialEq)]
pub enum DeviceFinding {
    /// the same connection drawn on more than one view of the device
    ShownTwice { device: DeviceId, name: String, views: Vec<PlacementId> },
    /// a part or a view that belongs to no device and no cable (no tag of its own, no main symbol)
    Loose { view: PlacementId },
}

impl DeviceFinding {
    /// The rule that finds it.
    pub fn rule(&self) -> kxmodel::norm::RuleId {
        match self {
            DeviceFinding::ShownTwice { .. } => kxmodel::norm::RuleId::DevShownTwice,
            DeviceFinding::Loose { .. } => kxmodel::norm::RuleId::DevLoose,
        }
    }
}

/// Findings over all devices of a project, devices in id order.
pub fn findings(devs: &Devices) -> Vec<DeviceFinding> {
    let mut out = Vec::new();
    for d in devs.devices() {
        for s in connections(devs, d.id).into_iter().filter(|s| s.views.len() > 1) {
            out.push(DeviceFinding::ShownTwice { device: d.id, name: s.name, views: s.views });
        }
    }
    out.extend(devs.placements().iter().filter(|p| is_loose(devs, p)).map(|p| DeviceFinding::Loose { view: p.id }));
    out
}

/// A part or view symbol that belongs to no device and no cable.
pub fn is_loose(devs: &Devices, p: &PlacementInfo) -> bool {
    p.role != kxmodel::Role::Main && p.role != kxmodel::Role::Other && shows_connections(p) && devs.tagged_of(p.id).is_none()
}

/// The loose views drawn on `page`.
pub fn loose_on(devs: &Devices, page: i64) -> Vec<PlacementId> {
    devs.placements().iter().filter(|p| p.page == page && is_loose(devs, p)).map(|p| p.id).collect()
}
