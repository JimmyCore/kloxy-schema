//! PLC data from EWF's own representation: card `MMod_D`, channel rows `lMod_NNN`, boxes `LAbb_inp`
//! (`kxewf::session::plcnative`). The drawing rules: stations, slots and assignments are derived from it.
//!
//! * station and slot of a card are in the address of its channels (`AS2.Slot11.DI00`);
//! * the n-th CPU in the schematic (by page) is station `AS<n>`, module holders belong to the CPU before them;
//! * the channel of a row: class and number from the address (`AI01` = second AI channel of the card), else the row number.

use kxewf::session::plcnative::{parse_address, NatChannel, NativePlc};
use kxewf::session::Session;
use kxplc::{Catalog, ChannelUse, IoClass, ModuleKind, ModuleType, Placed, PlcProject, Station};
use std::collections::{BTreeMap, HashMap};

/// PLC data derived from the schematic and where each part is drawn.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub proj: PlcProject,
    /// Location of the CPU per station
    pub cpus: HashMap<u32, String>,
    /// Holder symbols per station, in the order of `Station::holders`
    pub holder_syms: HashMap<u32, Vec<kxmodel::PlacementId>>,
    /// Location of the card overview per (station, slot)
    pub cards: HashMap<(u32, u16), String>,
    /// Location of the box per (station, slot, channel)
    pub boxes: HashMap<(u32, u16, String), String>,
    /// Channel row (`Sym`) per (station, slot, channel)
    pub rows: HashMap<(u32, u16, String), kxmodel::PlacementId>,
    /// Channel rows and boxes whose page shows an old text
    pub mismatches: Vec<Mismatch>,
}

/// A channel row or box shows a different text on the page than its `Sym` record (an old state). The `Sym` record
/// rules: channel row and box share it.
#[derive(Clone, Debug)]
pub struct Mismatch {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    /// the symbol with the old text
    pub sym: kxmodel::PlacementId,
    pub lage: String,
    /// "Kanalzeile" or "Box"
    pub side: &'static str,
    /// Fields: "Adresse", "Datenpunkt", "Anlage", "Beschreibung"
    pub fields: Vec<&'static str>,
}

impl Derived {
    pub fn channel(&self, st: u32, slot: u16, ch: &str) -> String {
        self.boxes.get(&(st, slot, ch.to_ascii_uppercase())).cloned().unwrap_or_default()
    }
}

/// Catalog channel of a row: by class and number of the address, else by the row number.
fn catalog_channel<'a>(m: &'a ModuleType, ch: &NatChannel) -> Option<&'a kxplc::Channel> {
    if let Some((_, _, kind, n)) = parse_address(&ch.address) {
        if let Some(class) = IoClass::parse(&kind) {
            let mut of_class: Vec<&kxplc::Channel> = m.channels.iter().filter(|c| c.kind.serves(class)).collect();
            of_class.sort_by_key(|c| c.index);
            if let Some(c) = of_class.get(n as usize) {
                return Some(c);
            }
        }
    }
    let mut all: Vec<&kxplc::Channel> = m.channels.iter().collect();
    all.sort_by_key(|c| c.index);
    all.get(ch.index as usize).copied()
}

/// Whether a CPU or holder from the new library (`SPR…`) is drawn.
pub fn has_native_cpu(s: &Session, nat: &NativePlc) -> bool {
    let devs = s.devices();
    nat.devices.iter().any(|d| devs.placement(d.sym).is_some_and(|p| p.symbol.starts_with("SPR")))
}

/// PLC data from the schematic, if it holds cards (or a CPU of the new library) in EWF representation.
pub fn derive(s: &Session, cat: &Catalog) -> Option<Derived> {
    let nat: NativePlc = s.native_plc();
    if nat.cards.is_empty() && !has_native_cpu(s, &nat) {
        return None;
    }
    let kind_of = |typ: &str| cat.get(typ).map(|m| m.kind);
    let looks_cpu = |typ: &str| kind_of(typ) == Some(ModuleKind::Cpu) || (kind_of(typ).is_none() && typ.to_ascii_uppercase().contains(".M"));
    let cpus: Vec<_> = nat.devices.iter().filter(|d| looks_cpu(&d.typ)).collect();
    let holders: Vec<_> = nat.devices.iter().filter(|d| kind_of(&d.typ) == Some(ModuleKind::Holder)).collect();
    let mut d = Derived::default();
    let mut stations: BTreeMap<u32, Station> = BTreeMap::new();
    let new_station = |st: u32, d: &mut Derived| {
        let cpu = cpus.get(st as usize - 1).copied();
        let (from, to) = (cpu.map(|c| c.page).unwrap_or(0), cpus.get(st as usize).map(|c| c.page).unwrap_or(i64::MAX));
        let head = cpu.map(|c| c.typ.clone()).unwrap_or_default();
        if let Some(c) = cpu {
            d.cpus.insert(st, c.lage.clone());
        }
        d.holder_syms.insert(st, holders.iter().filter(|h| h.page >= from && h.page < to).map(|h| h.sym).collect());
        Station {
            id: st,
            tag: cpu.map(|c| c.tag.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| format!("AS{st}")),
            name: format!("AS{st}"),
            family: cat.get(&head).map(|m| m.family.clone()).unwrap_or_default(),
            head,
            holders: holders.iter().filter(|h| h.page >= from && h.page < to).map(|h| h.typ.clone()).collect(),
            sym: cpu.map(|c| c.sym),
            ..Default::default()
        }
    };
    // every drawn CPU is a station, even without a card (e.g. from the template "SPS-Station")
    for k in 1..=cpus.len() as u32 {
        let st = new_station(k, &mut d);
        stations.insert(k, st);
    }
    for card in &nat.cards {
        let Some((st, slot, _, _)) = card.channels.iter().find_map(|c| parse_address(&c.address)) else { continue };
        stations.entry(st).or_insert_with(|| new_station(st, &mut d));
        let station = stations.get_mut(&st).unwrap();
        if station.family.is_empty() {
            station.family = cat.get(&card.typ).map(|m| m.family.clone()).unwrap_or_default();
        }
        station.modules.push(Placed { slot, typ: card.typ.clone(), tag: card.tag.clone(), sym: Some(card.sym), ..Default::default() });
        d.cards.insert((st, slot), card.lage.clone());
        let Some(m) = cat.get(&card.typ) else { continue };
        for ch in &card.channels {
            let Some(c) = catalog_channel(m, ch) else { continue };
            let key = (st, slot, c.name.to_ascii_uppercase());
            d.rows.insert(key.clone(), ch.row);
            if !ch.stale.is_empty() {
                d.mismatches.push(Mismatch { station: st, slot, channel: c.name.clone(), sym: ch.row, lage: ch.lage.clone(), side: "Kanalzeile", fields: ch.stale.clone() });
            }
            if let Some(b) = &ch.boxed {
                d.boxes.insert(key, b.lage.clone());
                if !b.stale.is_empty() {
                    d.mismatches.push(Mismatch { station: st, slot, channel: c.name.clone(), sym: b.sym, lage: b.lage.clone(), side: "Box", fields: b.stale.clone() });
                }
            }
            if ch.dp.is_empty() && ch.text.is_empty() {
                continue;
            }
            let class = parse_address(&ch.address).and_then(|(_, _, k, _)| IoClass::parse(&k)).or(Some(c.kind.main_class()));
            // function text = description (`tx3`); the plant (`tx2`) is in the box and the row above
            station.uses.push(ChannelUse { slot, channel: c.name.clone(), dp: ch.dp.clone(), class, text: ch.text.clone(), ..Default::default() });
        }
    }
    d.proj = PlcProject { stations: stations.into_values().collect() };
    Some(d)
}

/// PLC data of the schematic with what the drawing does not hold taken from `stored` (the project file): bus
/// address, jumpers and settings of CPUs and cards, signal and field device of channels. A station or card is found
/// by its symbol (a station without a drawn CPU by its number), a channel by card and name. Nothing drawn gives an
/// empty project.
pub fn derive_with(s: &Session, cat: &Catalog, stored: &PlcProject) -> Derived {
    let mut d = derive(s, cat).unwrap_or_default();
    for st in &mut d.proj.stations {
        let Some(old) = stored.stations.iter().find(|o| if st.sym.is_some() { o.sym == st.sym } else { o.sym.is_none() && o.id == st.id }) else { continue };
        st.bus_addr = old.bus_addr;
        st.head_config = old.head_config.clone();
        st.head_settings = old.head_settings.clone();
        if !old.name.is_empty() {
            st.name = old.name.clone();
        }
        let slots: HashMap<kxmodel::PlacementId, u16> = st.modules.iter().filter_map(|m| Some((m.sym?, m.slot))).collect();
        let slot_of = |sym: Option<kxmodel::PlacementId>| sym.and_then(|y| slots.get(&y).copied());
        let mut extra: Vec<ChannelUse> = Vec::new();
        for u in &old.uses {
            let old_card = old.modules.iter().find(|m| m.slot == u.slot).and_then(|m| m.sym);
            let slot = if st.modules.is_empty() && old.modules.is_empty() { Some(u.slot) } else { slot_of(old_card) };
            let Some(slot) = slot else { continue };
            match st.uses.iter_mut().find(|x| x.slot == slot && x.channel.eq_ignore_ascii_case(&u.channel)) {
                Some(x) => {
                    x.signal = u.signal;
                    x.device = u.device.clone();
                }
                None if u.signal.is_some() || !u.device.is_empty() => extra.push(ChannelUse { slot, dp: String::new(), text: String::new(), ..u.clone() }),
                None => {}
            }
        }
        st.uses.extend(extra);
        for m in &mut st.modules {
            if let Some(o) = old.modules.iter().find(|o| o.sym.is_some() && o.sym == m.sym) {
                m.config = o.config.clone();
                m.settings = o.settings.clone();
            }
        }
    }
    d
}
