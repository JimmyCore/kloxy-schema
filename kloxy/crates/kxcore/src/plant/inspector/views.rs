//! The views section of a device in the inspector: its connections by its device type and options, where each is
//! drawn (for a PLC card: its channels), and the devices a part symbol can be linked to.

use kxcatalog::{DeviceType, Origin};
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
    /// what it carries (`L`, `Schliesser`), empty when not known
    pub role: &'static str,
    /// label of the option that brings it, empty when the type always has it
    pub option: String,
    /// drawn, but the device type does not know it
    pub drawn_only: bool,
    /// the type's value is estimated, to be confirmed
    pub estimated: bool,
}

/// An option of the device type and whether it is chosen.
#[derive(Serialize, Clone, Debug)]
pub struct OptionRow {
    pub key: String,
    pub label: String,
    pub on: bool,
}

/// A channel of a PLC card: its terminals, the channel row and the boxes that show it.
#[derive(Serialize, Clone, Debug)]
pub struct ChannelRow {
    /// channel name (`E0`)
    pub name: String,
    /// main class (`DI`, `AO` …)
    pub kind: String,
    /// terminals as printed (`X0.0, X0.1`)
    pub terminals: String,
    pub at: Vec<ViewRef>,
    /// argument of `plc.place` that hangs a box of this channel on the pointer
    pub place: String,
    /// the box that `plc.place` hangs on the pointer
    pub symbol: &'static str,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct ViewsDetail {
    /// tag of the device; empty when the symbol belongs to no device
    pub tag: String,
    /// device type (`Yonos PICO 25/1-6`), empty when the device has none
    pub device_type: String,
    /// options of the device type
    pub options: Vec<OptionRow>,
    /// connections of the device as drawn
    pub conns: Vec<ConnRow>,
    /// a part symbol: tags of the devices it can be linked to, the likeliest first
    pub offer: Vec<String>,
    /// a part symbol: it shows a view of another device's main symbol, so its tag links rather than renames
    pub part: bool,
    /// symbol that shows a further connection (device terminal)
    pub terminal: &'static str,
    /// a PLC card (or one of its rows or boxes): the channels of the card, in channel order
    pub channels: Vec<ChannelRow>,
}

/// How many devices the tag field offers.
const OFFER: usize = 30;

/// The views section for the symbol `view`; none for symbols that are no part of a device (graphics, references).
/// `ty` is the type of its device with the options `chosen`.
pub(super) fn views(devs: &Devices, view: PlacementId, ty: Option<&DeviceType>, chosen: &[String]) -> Option<ViewsDetail> {
    let p = devs.placement(view)?;
    if matches!(p.role, Role::Other) {
        return None;
    }
    let mut out = ViewsDetail { part: p.role != Role::Main, terminal: kxsdk::api::library::electrical::DEVICE_TERMINAL, ..Default::default() };
    if out.part {
        out.offer = kxsdk::api::devices::link_candidates(devs, view).into_iter().take(OFFER).filter_map(|d| devs.tagged_by_id(d)).map(|d| shown(d.tag())).collect();
    }
    if let Some(d) = devs.device_of(view) {
        out.tag = shown(&d.tag);
        out.conns = kxsdk::api::devices::typed_connections(devs, d.id, ty, chosen)
            .into_iter()
            .map(|c| ConnRow {
                at: c.views.iter().filter_map(|v| devs.placement(*v)).map(|v| ViewRef { label: format!("/{}", v.location), page: v.page, sym: v.id, here: v.id == view }).collect(),
                role: c.role.label(),
                option: c.option.map(|o| o.1).unwrap_or_default(),
                drawn_only: c.drawn_only && ty.is_some(),
                estimated: c.origin == Origin::Estimated,
                name: c.name,
            })
            .collect();
        if let Some(t) = ty {
            out.device_type = if t.name.is_empty() { t.typ.clone() } else { format!("{} {}", t.typ, t.name) };
            out.options = t
                .options
                .iter()
                .filter(|o| !kxsdk::api::devices::mounting::is_addon_key(&o.key))
                .map(|o| OptionRow { key: o.key.clone(), label: o.label.clone(), on: chosen.iter().any(|k| k.eq_ignore_ascii_case(&o.key)) })
                .collect();
        }
    }
    Some(out)
}

/// The channels of the PLC card that `view` belongs to (the card, a channel row or a box); empty for other symbols.
pub(super) fn plc_channels(w: &crate::workspace::Workspace, devs: &Devices, view: PlacementId) -> Vec<ChannelRow> {
    let plc = devs.placement(view).is_some_and(|p| matches!(p.class, kxmodel::Class::PlcModule | kxmodel::Class::PlcChannel));
    if !plc {
        return vec![];
    }
    let cat = crate::plant::plc::plc_catalog();
    let Some(d) = crate::plant::plc::derived(w, &cat) else { return vec![] };
    let Some((station, slot)) = kxplant::plc::device::card_of(&d, devs, view) else { return vec![] };
    let at = |p: PlacementId| devs.placement(p).map(|v| ViewRef { label: format!("/{}", v.location), page: v.page, sym: v.id, here: v.id == view });
    kxplant::plc::device::channels(&d, devs, &cat, station, slot)
        .into_iter()
        .map(|c| ChannelRow {
            at: c.row.into_iter().chain(c.boxes.iter().copied()).filter_map(at).collect(),
            place: format!("station={station};steckplatz={slot};kanal={}", c.channel),
            symbol: kxsdk::api::library::plc::box_for(c.terminals.len()),
            terminals: c.terminals.join(", "),
            kind: c.kind,
            name: c.channel,
        })
        .collect()
}

fn shown(tag: &str) -> String {
    format!("-{}", tag.trim().trim_start_matches('-'))
}
