//! The PLC record of a project (`kxmodel::PlcRecord`) and the station data read from the drawing: what the record keeps
//! of a station, a card and a channel is laid over the stations the drawing and the seats give, and the other way round.

use crate::project::{ChannelUse, Placed, PlcProject, Station};
use kxmodel::{CardRec, PlacementId, PlcRecord, StationRec, UseRec};

/// The record of the stations in `proj`: what the drawing does not hold. A channel only counts when it carries a signal or
/// a field device; the controllers stay as they are in `before`.
pub fn record_of(proj: &PlcProject, before: &PlcRecord) -> PlcRecord {
    let mut rec = PlcRecord { controllers: before.controllers.clone(), ..Default::default() };
    for st in &proj.stations {
        rec.stations.push(StationRec { id: st.id, cpu: st.sym, name: st.name.clone(), bus_addr: st.bus_addr, head_config: st.head_config.clone(), head_settings: st.head_settings.clone() });
        for m in &st.modules {
            if let (Some(card), false) = (m.sym, m.config.is_empty() && m.settings.is_empty()) {
                rec.cards.push(CardRec { card, config: m.config.clone(), settings: m.settings.clone() });
            }
        }
        for u in st.uses.iter().filter(|u| u.signal.is_some() || !u.device.is_empty()) {
            let card = st.module_at(u.slot).and_then(|m| m.sym);
            rec.uses.push(UseRec { card, station: st.id, slot: u.slot, channel: u.channel.clone(), device: u.device.clone(), signal: u.signal });
        }
    }
    rec
}

/// The record of a project file of the earlier shape, which kept the whole station data.
pub fn record_of_legacy(legacy: &PlcProject, controllers: &[String]) -> PlcRecord {
    record_of(legacy, &PlcRecord { controllers: controllers.to_vec(), ..Default::default() })
}

/// Lays `rec` over the stations `proj` read from the drawing: name, bus address and settings of a station (found by the
/// placement of its CPU, a station without a drawn CPU by its number), jumpers and settings of a card (by its
/// placement), signal and field device of a channel (by its card, else by station and slot).
pub fn apply_record(proj: &mut PlcProject, rec: &PlcRecord) {
    for st in &mut proj.stations {
        let own = rec.stations.iter().find(|o| if st.sym.is_some() { o.cpu == st.sym } else { o.cpu.is_none() && o.id == st.id });
        let Some(o) = own else { continue };
        st.bus_addr = o.bus_addr;
        st.head_config = o.head_config.clone();
        st.head_settings = o.head_settings.clone();
        if !o.name.is_empty() {
            st.name = o.name.clone();
        }
        for m in &mut st.modules {
            if let Some(c) = rec.cards.iter().find(|c| Some(c.card) == m.sym) {
                m.config = c.config.clone();
                m.settings = c.settings.clone();
            }
        }
        let slot_of = |card: Option<PlacementId>, st: &Station| card.and_then(|c| st.modules.iter().find(|m: &&Placed| m.sym == Some(c)).map(|m| m.slot));
        let mut extra: Vec<ChannelUse> = Vec::new();
        for u in rec.uses.iter().filter(|u| u.station == o.id) {
            let slot = match u.card {
                Some(card) => slot_of(Some(card), st),
                None => Some(u.slot),
            };
            let Some(slot) = slot else { continue };
            match st.uses.iter_mut().find(|x| x.slot == slot && x.channel.eq_ignore_ascii_case(&u.channel)) {
                Some(x) => {
                    x.signal = u.signal;
                    x.device = u.device.clone();
                }
                None => extra.push(ChannelUse { slot, channel: u.channel.clone(), device: u.device.clone(), signal: u.signal, ..Default::default() }),
            }
        }
        st.uses.extend(extra);
    }
}

/// After saving renumbered the symbols: the record points to the new placements. A symbol that is gone releases what hung
/// on it. Returns whether something changed.
pub fn renumber_record(rec: &mut PlcRecord, map: &std::collections::HashMap<PlacementId, PlacementId>) -> bool {
    let before = rec.clone();
    for s in &mut rec.stations {
        s.cpu = s.cpu.and_then(|c| map.get(&c).copied());
    }
    rec.cards.retain_mut(|c| match map.get(&c.card) {
        Some(n) => {
            c.card = *n;
            true
        }
        None => false,
    });
    // a channel that hung on a card that is gone goes with it
    rec.uses.retain_mut(|u| match u.card {
        Some(c) => map.get(&c).map(|n| u.card = Some(*n)).is_some(),
        None => true,
    });
    *rec != before
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(n: i64) -> PlacementId {
        PlacementId::from_i64(n)
    }

    fn station() -> PlcProject {
        let m = |slot, sym| Placed { slot, typ: "PCD2.W340".into(), sym: Some(card(sym)), config: [("E3".to_string(), "T".to_string())].into(), ..Default::default() };
        let st = Station {
            id: 1,
            tag: "-A1".into(),
            name: "Heizung".into(),
            bus_addr: Some(7),
            sym: Some(card(10)),
            modules: vec![m(0, 11), Placed { slot: 1, typ: "PCD2.E110".into(), sym: Some(card(12)), ..Default::default() }],
            uses: vec![
                ChannelUse { slot: 0, channel: "E3".into(), dp: "L01.TF21".into(), signal: Some(kxmodel::Signal::Pt1000), device: "-B1".into(), ..Default::default() },
                ChannelUse { slot: 1, channel: "E0".into(), dp: "L01.XA01".into(), ..Default::default() },
            ],
            ..Default::default()
        };
        PlcProject { stations: vec![st] }
    }

    #[test]
    fn the_record_keeps_only_what_the_drawing_does_not_hold() {
        let rec = record_of(&station(), &PlcRecord { controllers: vec!["SPS1".into()], ..Default::default() });
        assert_eq!(rec.stations.len(), 1);
        assert_eq!((rec.stations[0].cpu, rec.stations[0].bus_addr, rec.stations[0].name.as_str()), (Some(card(10)), Some(7), "Heizung"));
        assert_eq!(rec.cards.len(), 1, "a card without settings leaves no record");
        assert_eq!(rec.uses.len(), 1, "a channel without signal and device leaves no record");
        assert_eq!((rec.uses[0].card, rec.uses[0].slot, rec.uses[0].device.as_str()), (Some(card(11)), 0, "-B1"));
        assert_eq!(rec.controllers, vec!["SPS1".to_string()]);
    }

    #[test]
    fn the_record_laid_over_the_drawn_stations_gives_back_the_station_data_in_the_new_slot() {
        let rec = record_of(&station(), &PlcRecord::default());
        // the drawing now has the same cards, the first one moved to slot 3, and the dp on the channel
        let mut drawn = station();
        drawn.stations[0].modules[0].slot = 3;
        drawn.stations[0].modules[0].config.clear();
        drawn.stations[0].uses = vec![ChannelUse { slot: 3, channel: "E3".into(), dp: "L01.TF21".into(), ..Default::default() }];
        drawn.stations[0].bus_addr = None;
        drawn.stations[0].name = "AS1".into();
        apply_record(&mut drawn, &rec);
        let st = &drawn.stations[0];
        assert_eq!((st.bus_addr, st.name.as_str()), (Some(7), "Heizung"));
        assert_eq!(st.modules[0].config.get("E3").map(String::as_str), Some("T"));
        assert_eq!((st.uses[0].signal, st.uses[0].device.as_str(), st.uses[0].slot), (Some(kxmodel::Signal::Pt1000), "-B1", 3));
    }

    #[test]
    fn a_legacy_project_file_converts_to_the_same_record() {
        assert_eq!(record_of_legacy(&station(), &["SPS1".into()]).controllers, vec!["SPS1".to_string()]);
        assert_eq!(record_of_legacy(&station(), &[]), record_of(&station(), &PlcRecord::default()));
    }

    #[test]
    fn renumbering_points_the_record_to_the_new_symbols_and_drops_what_hung_on_a_gone_one() {
        let mut rec = record_of(&station(), &PlcRecord::default());
        assert!(!renumber_record(&mut rec, &[(card(10), card(10)), (card(11), card(11))].into()), "the same numbers change nothing");
        assert!(renumber_record(&mut rec, &[(card(10), card(20)), (card(11), card(21))].into()));
        assert_eq!((rec.stations[0].cpu, rec.cards[0].card, rec.uses[0].card), (Some(card(20)), card(21), Some(card(21))));
        assert!(renumber_record(&mut rec, &[(card(20), card(20))].into()));
        assert!(rec.cards.is_empty() && rec.uses.is_empty(), "the card is gone with its settings and channels");
    }
}
