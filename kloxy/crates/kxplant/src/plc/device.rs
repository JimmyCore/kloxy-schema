//! A PLC card as a device: its channels are its connections, each drawn as a channel row on the card page and as
//! boxes in the circuit.

use super::native::Derived;
use super::view::is_box;
use kxmodel::{Class, Devices, PlacementId, Role};
use kxplc::Catalog;
use kxsdk::api::library::plc as ps;

/// A channel of a card: its terminals and where it is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ChannelConn {
    pub station: u32,
    pub slot: u16,
    /// channel name (`E0`, `A3`)
    pub channel: String,
    /// main class of the channel (`DI`, `AO` …)
    pub kind: String,
    /// terminals of the channel as printed on the card
    pub terminals: Vec<String>,
    /// the channel row on the card page
    pub row: Option<PlacementId>,
    /// the boxes that show the channel in the circuit
    pub boxes: Vec<PlacementId>,
}

/// Station and slot of the card that `view` belongs to: the card itself, one of its channel rows or a box linked to
/// one of them.
pub fn card_of(d: &Derived, devs: &Devices, view: PlacementId) -> Option<(u32, u16)> {
    let p = devs.placement(view)?;
    let row = if is_box(p) { devs.placement(p.master?)? } else { p };
    let card = match (row.role, row.class) {
        (Role::Main, Class::PlcModule) => row.id,
        _ => row.card?,
    };
    d.proj.stations.iter().find_map(|st| st.modules.iter().find(|m| m.sym == Some(card)).map(|m| (st.id, m.slot)))
}

/// The channels of the card in `station`, `slot`, in channel order, with the row and boxes that draw them.
pub fn channels(d: &Derived, devs: &Devices, cat: &Catalog, station: u32, slot: u16) -> Vec<ChannelConn> {
    let Some(m) = d.proj.station(station).and_then(|st| st.module_at(slot)).and_then(|p| cat.get(&p.typ)) else { return vec![] };
    let mut chans: Vec<&kxplc::Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    chans
        .into_iter()
        .map(|c| {
            let row = d.rows.get(&(station, slot, c.name.to_ascii_uppercase())).or_else(|| d.rows.get(&(station, slot, c.name.clone()))).copied();
            let boxes = row.map(|r| devs.placements().iter().filter(|p| p.master == Some(r) && is_box(p)).map(|p| p.id).collect()).unwrap_or_default();
            ChannelConn { station, slot, channel: c.name.clone(), kind: c.kind.main_class().code().to_string(), terminals: ps::row_terminals(m, c), row, boxes }
        })
        .collect()
}
