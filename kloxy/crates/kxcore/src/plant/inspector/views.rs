//! The views section of a device in the inspector: where each of its connections is drawn, and the devices a part
//! symbol can be linked to.

use kxmodel::{Devices, PlacementId, Role};
use serde::Serialize;

/// Where a connection is drawn.
#[derive(Serialize, Clone, Debug)]
pub struct ViewRef {
    /// location as printed (`/103.4`)
    pub label: String,
    pub page: i64,
    pub sym: PlacementId,
    /// the symbol shown in the inspector
    pub here: bool,
}

/// A connection of the device and the views that show it.
#[derive(Serialize, Clone, Debug)]
pub struct ConnRow {
    pub name: String,
    pub at: Vec<ViewRef>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ViewsDetail {
    /// tag of the device; empty when the symbol belongs to no device
    pub tag: String,
    /// connections of the device as drawn
    pub conns: Vec<ConnRow>,
    /// a part symbol: tags of the devices it can be linked to, the likeliest first
    pub offer: Vec<String>,
    /// a part symbol: it shows a view of another device's main symbol, so its tag links rather than renames
    pub part: bool,
    /// symbol that shows a further connection (device terminal)
    pub terminal: &'static str,
}

/// How many devices the tag field offers.
const OFFER: usize = 30;

/// The views section for the symbol `view`; none for symbols that are no part of a device (graphics, references).
pub(super) fn views(devs: &Devices, view: PlacementId) -> Option<ViewsDetail> {
    let p = devs.placement(view)?;
    if matches!(p.role, Role::Other) {
        return None;
    }
    let mut out = ViewsDetail { part: p.role != Role::Main, terminal: kxsdk::library::electrical::DEVICE_TERMINAL, ..Default::default() };
    if out.part {
        out.offer = kxsdk::devices::link_candidates(devs, view).into_iter().take(OFFER).filter_map(|d| devs.device(d)).map(|d| shown(&d.tag)).collect();
    }
    if let Some(d) = devs.device_of(view) {
        out.tag = shown(&d.tag);
        out.conns = kxsdk::devices::connections(devs, d.id)
            .into_iter()
            .map(|c| ConnRow {
                at: c.views.iter().filter_map(|v| devs.placement(*v)).map(|v| ViewRef { label: format!("/{}", v.location), page: v.page, sym: v.id, here: v.id == view }).collect(),
                name: c.name,
            })
            .collect();
    }
    Some(out)
}

fn shown(tag: &str) -> String {
    format!("-{}", tag.trim().trim_start_matches('-'))
}
