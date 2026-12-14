//! What is wrong with the views of devices and with the register itself: a connection drawn twice, a part without a
//! device, a tag twice, a contact without its coil, a PLC channel taken twice.

use super::connections::{connections, shows_connections, views};
use kxmodel::norm::RuleId;
use kxmodel::{norm_tag, Class, DeviceId, Devices, PlacementId, PlacementInfo, Role, TagId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
pub enum DeviceFinding {
    /// the same connection drawn more than once: on more than one view of the device, or twice on one symbol (then the
    /// view is named twice)
    ShownTwice { device: DeviceId, name: String, views: Vec<PlacementId> },
    /// a part or a view that belongs to no device and no cable (no tag of its own, no main symbol)
    Loose { view: PlacementId },
    /// two devices or cables with the same tag in the same plant and place; `views` holds the first view of each
    TagTwice { tag: String, tagged: Vec<TagId>, views: Vec<PlacementId> },
    /// a contact of a coil whose coil is not there
    ContactNoCoil { view: PlacementId },
    /// a channel of a PLC card taken more than once: boxes on one row, or rows of one address; `views` holds all of them
    ChannelTwice { address: String, views: Vec<PlacementId> },
}

impl DeviceFinding {
    /// The rule that finds it.
    pub fn rule(&self) -> RuleId {
        match self {
            DeviceFinding::ShownTwice { .. } => RuleId::DevShownTwice,
            DeviceFinding::Loose { .. } => RuleId::DevLoose,
            DeviceFinding::TagTwice { .. } => RuleId::DevTagTwice,
            DeviceFinding::ContactNoCoil { .. } => RuleId::DevContactNoCoil,
            DeviceFinding::ChannelTwice { .. } => RuleId::DevChannelTwice,
        }
    }
}

/// Findings over all devices of a project: the connections drawn twice and the parts without a device first, then
/// the register rules; devices in id order.
pub fn findings(devs: &Devices) -> Vec<DeviceFinding> {
    let mut out = Vec::new();
    for d in devs.devices() {
        for s in connections(devs, d.id).into_iter().filter(|s| s.views.len() > 1) {
            out.push(DeviceFinding::ShownTwice { device: d.id, name: s.name, views: s.views });
        }
        out.extend(repeated_on_symbol(devs, d.id));
    }
    out.extend(devs.placements().iter().filter(|p| is_loose(devs, p)).map(|p| DeviceFinding::Loose { view: p.id }));
    out.extend(tags_twice(devs));
    out.extend(contacts_without_coil(devs));
    out.extend(channels_twice(devs));
    out
}

/// A connection name that two pins of one symbol both carry. Terminals and cable cores name their two ends alike; a
/// reference names the wire it continues.
fn repeated_on_symbol(devs: &Devices, device: DeviceId) -> Vec<DeviceFinding> {
    let mut out = Vec::new();
    for v in views(devs, device).into_iter().filter(|v| shows_connections(v) && !matches!(v.class, Class::Terminal | Class::Cable | Class::PlcChannel)) {
        let mut seen: BTreeMap<&str, usize> = BTreeMap::new();
        for name in v.pins.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
            *seen.entry(name).or_default() += 1;
        }
        out.extend(seen.into_iter().filter(|(_, n)| *n > 1).map(|(name, n)| DeviceFinding::ShownTwice { device, name: name.to_string(), views: vec![v.id; n] }));
    }
    out
}

/// Tag without sign, plant and place, in lower case: what tells two tags apart.
type TagKey = (String, String, String);

/// Devices and cables that share a tag, plant and place. References to a wire carry the tag of the device they come
/// from and are no devices of their own.
fn tags_twice(devs: &Devices) -> Vec<DeviceFinding> {
    let mut by_tag: BTreeMap<TagKey, Vec<(TagId, Option<PlacementId>)>> = BTreeMap::new();
    for t in devs.tagged() {
        let key = (norm_tag(t.tag()), t.plant().trim().to_lowercase(), t.place().trim().to_lowercase());
        if key.0.is_empty() || first_view(devs, t.placements()).is_some_and(|p| p.class.is_reference()) {
            continue;
        }
        by_tag.entry(key).or_default().push((t.id(), t.placements().first().copied()));
    }
    by_tag
        .into_iter()
        .filter(|(_, v)| v.len() > 1)
        .map(|(_, v)| {
            let shown = devs.tagged_by_id(v[0].0).map(|t| format!("-{}{}{}", t.tag().trim().trim_start_matches('-'), sign('=', t.plant()), sign('+', t.place()))).unwrap_or_default();
            DeviceFinding::TagTwice { tag: shown, tagged: v.iter().map(|x| x.0).collect(), views: v.iter().filter_map(|x| x.1).collect() }
        })
        .collect()
}

/// A plant or place with its sign; nothing when it is empty.
fn sign(mark: char, v: &str) -> String {
    if v.trim().is_empty() {
        String::new()
    } else {
        format!("{mark}{}", v.trim())
    }
}

fn first_view<'a>(devs: &'a Devices, placements: &[PlacementId]) -> Option<&'a PlacementInfo> {
    placements.iter().filter_map(|p| devs.placement(*p)).next()
}

/// Contact blocks of a coil, contactor or protective device (part symbols of those families) whose coil is not in the
/// project: the symbol has no main symbol, and its device has none on any sheet.
fn contacts_without_coil(devs: &Devices) -> Vec<DeviceFinding> {
    let has_main = |p: &PlacementInfo| p.device.is_some_and(|d| devs.placements_of(d).any(|o| o.role == Role::Main && o.id != p.id));
    devs.placements()
        .iter()
        .filter(|p| matches!(p.role, Role::Part | Role::Linked) && matches!(p.class, Class::Coil | Class::Protection | Class::Switch))
        .filter(|p| p.master.is_none_or(|m| m == p.id || devs.placement(m).is_none()) && !has_main(p))
        .map(|p| DeviceFinding::ContactNoCoil { view: p.id })
        .collect()
}

/// Channels of PLC cards that are taken twice: several boxes on one row, and rows of one card with the same address.
fn channels_twice(devs: &Devices) -> Vec<DeviceFinding> {
    let mut out = Vec::new();
    let mut boxes: BTreeMap<PlacementId, Vec<PlacementId>> = BTreeMap::new();
    for p in devs.placements().iter().filter(|p| p.class == Class::PlcChannel && p.role == Role::Linked) {
        if let Some(row) = p.master.filter(|m| devs.placement(*m).is_some_and(|r| r.card.is_some())) {
            boxes.entry(row).or_default().push(p.id);
        }
    }
    for (row, list) in boxes.into_iter().filter(|(_, l)| l.len() > 1) {
        let address = address_of(devs.placement(row));
        let mut views = vec![row];
        views.extend(list);
        out.push(DeviceFinding::ChannelTwice { address, views });
    }
    let mut rows: BTreeMap<(PlacementId, String), Vec<PlacementId>> = BTreeMap::new();
    for p in devs.placements().iter().filter(|p| p.class == Class::PlcModule && p.role == Role::LinkedPart) {
        let (Some(card), address) = (p.card, address_of(Some(p))) else { continue };
        if !address.is_empty() {
            rows.entry((card, address.to_lowercase())).or_default().push(p.id);
        }
    }
    for ((_, _), list) in rows.into_iter().filter(|(_, l)| l.len() > 1) {
        let address = address_of(devs.placement(list[0]));
        out.push(DeviceFinding::ChannelTwice { address, views: list });
    }
    out
}

/// The address of a channel row as written; empty when it has none.
fn address_of(p: Option<&PlacementInfo>) -> String {
    p.and_then(|p| p.channel.as_ref()).and_then(|c| c.address.as_ref()).map(|a| a.value.trim().to_string()).unwrap_or_default()
}

/// A part or view symbol that belongs to no device and no cable.
pub fn is_loose(devs: &Devices, p: &PlacementInfo) -> bool {
    p.role != kxmodel::Role::Main && p.role != kxmodel::Role::Other && shows_connections(p) && devs.tagged_of(p.id).is_none()
}

/// The loose views drawn on `page`.
pub fn loose_on(devs: &Devices, page: i64) -> Vec<PlacementId> {
    devs.placements().iter().filter(|p| p.page == page && is_loose(devs, p)).map(|p| p.id).collect()
}
