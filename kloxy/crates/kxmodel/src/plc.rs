//! What a project keeps of its PLC besides what the drawing and the seats say: names, bus addresses, jumpers and
//! settings of CPUs and cards, signal and field device of channels, the controllers of the I/O list. The stations, the
//! cards in their slots and the data points on the channels are read from the drawing.

use crate::{PlacementId, Signal};
use std::collections::BTreeMap;

/// The PLC data of a project that the drawing does not hold.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct PlcRecord {
    /// name, bus address and settings per station
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub stations: Vec<StationRec>,
    /// jumpers and settings per card
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub cards: Vec<CardRec>,
    /// signal and field device per channel
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub uses: Vec<UseRec>,
    /// the controllers (names or tags) of the data point list
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub controllers: Vec<String>,
}

impl PlcRecord {
    /// The record with every placement id replaced by `to`; what `to` has no answer for is left out (a station then has no
    /// drawn CPU, a card or a use of a card goes). For carrying the record into a store that numbers its placements differently.
    pub fn map_placements(&self, to: &dyn Fn(PlacementId) -> Option<PlacementId>) -> PlcRecord {
        PlcRecord {
            stations: self.stations.iter().map(|s| StationRec { cpu: s.cpu.and_then(to), ..s.clone() }).collect(),
            cards: self.cards.iter().filter_map(|c| to(c.card).map(|card| CardRec { card, ..c.clone() })).collect(),
            uses: self
                .uses
                .iter()
                .filter_map(|u| match u.card {
                    Some(card) => to(card).map(|card| UseRec { card: Some(card), ..u.clone() }),
                    None => Some(u.clone()),
                })
                .collect(),
            controllers: self.controllers.clone(),
        }
    }

    /// Nothing recorded.
    pub fn is_empty(&self) -> bool {
        self.stations.is_empty() && self.cards.is_empty() && self.uses.is_empty() && self.controllers.is_empty()
    }
}

/// What a station keeps that its CPU does not show. A station is found by the placement of its CPU; one without a
/// drawn CPU by its number.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct StationRec {
    pub id: u32,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub cpu: Option<PlacementId>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub name: String,
    /// bus address (E-Line RIO, S-Bus/Modbus)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub bus_addr: Option<u16>,
    /// settings of channels of the head itself (RIO): channel to option
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "BTreeMap::is_empty"))]
    pub head_config: BTreeMap<String, String>,
    /// settings of the head itself (RIO): protocol, termination
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "BTreeMap::is_empty"))]
    pub head_settings: BTreeMap<String, String>,
}

/// Jumpers and settings of a card, found by the placement of its card symbol.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct CardRec {
    pub card: PlacementId,
    /// channel to setting (`E3` to `T`)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "BTreeMap::is_empty"))]
    pub config: BTreeMap<String, String>,
    /// settings of the card: key to value
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "BTreeMap::is_empty"))]
    pub settings: BTreeMap<String, String>,
}

/// Signal and field device of a channel: of a channel of the card `card`, else of slot `slot` of the station.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[cfg_attr(feature = "serde", serde(deny_unknown_fields))]
pub struct UseRec {
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub card: Option<PlacementId>,
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub device: String,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub signal: Option<Signal>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_follows_the_placements_to_another_numbering_and_drops_what_has_none() {
        let id = PlacementId::from_i64;
        let rec = PlcRecord {
            stations: vec![StationRec { id: 1, cpu: Some(id(1)), name: "A".into(), ..Default::default() }, StationRec { id: 2, cpu: Some(id(9)), ..Default::default() }],
            cards: vec![CardRec { card: id(2), config: Default::default(), settings: Default::default() }, CardRec { card: id(9), config: Default::default(), settings: Default::default() }],
            uses: vec![
                UseRec { card: Some(id(2)), station: 1, slot: 0, channel: "E0".into(), device: "-B1".into(), signal: None },
                UseRec { card: Some(id(9)), station: 1, slot: 1, channel: "E0".into(), device: String::new(), signal: None },
                UseRec { card: None, station: 1, slot: 2, channel: "E0".into(), device: String::new(), signal: None },
            ],
            controllers: vec!["SPS1".into()],
        };
        let to = |p: PlacementId| (p.as_i64() < 9).then(|| id(p.as_i64() + 100));
        let mapped = rec.map_placements(&to);
        assert_eq!(mapped.stations.iter().map(|s| s.cpu).collect::<Vec<_>>(), vec![Some(id(101)), None]);
        assert_eq!(mapped.cards.iter().map(|c| c.card).collect::<Vec<_>>(), vec![id(102)]);
        assert_eq!(mapped.uses.iter().map(|u| (u.card, u.slot)).collect::<Vec<_>>(), vec![(Some(id(102)), 0), (None, 2)]);
        assert_eq!(mapped.controllers, rec.controllers);
        assert_eq!(rec.map_placements(&Some), rec, "the same numbering changes nothing");
    }
}
