//! SPS-Daten aus EWF eigener Darstellung: Karte `MMod_D`, Kanalzeilen `lMod_NNN`, Boxen `LAbb_inp`
//! (`msformat::session::plcnative`). Die Zeichnung gilt: Stationen, Steckplätze und Belegung werden aus ihr abgeleitet.
//!
//! * Station und Steckplatz einer Karte stehen in der Adresse ihrer Kanäle (`AS2.Slot11.DI00`);
//! * die n-te CPU im Schema (nach Blatt) ist die Station `AS<n>`, Modulträger gehören zur CPU davor;
//! * der Kanal einer Zeile: Klasse und Nummer aus der Adresse (`AI01` = zweiter AI-Kanal der Karte), sonst die Zeilennummer.

use crate::workspace::Workspace;
use msformat::session::plcnative::{parse_address, NatChannel, NativePlc};
use msplc::{Catalog, ChannelUse, IoClass, ModuleKind, ModuleType, Placed, PlcProject, Station};
use std::collections::{BTreeMap, HashMap};

/// Aus dem Schema abgeleitete SPS-Daten und wo jedes Teil gezeichnet ist.
#[derive(Clone, Debug, Default)]
pub struct Derived {
    pub proj: PlcProject,
    /// Lage der CPU je Station
    pub cpus: HashMap<u32, String>,
    /// Symbole der Träger je Station, in der Reihenfolge von `Station::holders`
    pub holder_syms: HashMap<u32, Vec<i64>>,
    /// Lage des Kartenblatts je (Station, Steckplatz)
    pub cards: HashMap<(u32, u16), String>,
    /// Lage der Box je (Station, Steckplatz, Kanal)
    pub boxes: HashMap<(u32, u16, String), String>,
    /// Kanalzeile (`Sym`) je (Station, Steckplatz, Kanal)
    pub rows: HashMap<(u32, u16, String), i64>,
    /// Kanalzeilen und Boxen, deren Blatt einen alten Text zeigt
    pub mismatches: Vec<Mismatch>,
}

/// Eine Kanalzeile oder Box zeigt auf dem Blatt einen anderen Text als ihr `Sym`-Satz (alter Stand). Der `Sym`-Satz gilt:
/// Kanalzeile und Box teilen ihn.
#[derive(Clone, Debug)]
pub struct Mismatch {
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    /// das Symbol mit dem alten Text
    pub sym: i64,
    pub lage: String,
    /// „Kanalzeile“ oder „Box“
    pub side: &'static str,
    /// Felder: „Adresse“, „Datenpunkt“, „Anlage“, „Beschreibung“
    pub fields: Vec<&'static str>,
}

impl Derived {
    pub fn channel(&self, st: u32, slot: u16, ch: &str) -> String {
        self.boxes.get(&(st, slot, ch.to_ascii_uppercase())).cloned().unwrap_or_default()
    }
}

/// Kanal des Katalogmodells für eine Zeile: über Klasse und Nummer der Adresse, sonst über die Zeilennummer.
fn catalog_channel<'a>(m: &'a ModuleType, ch: &NatChannel) -> Option<&'a msplc::Channel> {
    if let Some((_, _, kind, n)) = parse_address(&ch.address) {
        if let Some(class) = IoClass::parse(&kind) {
            let mut of_class: Vec<&msplc::Channel> = m.channels.iter().filter(|c| c.kind.serves(class)).collect();
            of_class.sort_by_key(|c| c.index);
            if let Some(c) = of_class.get(n as usize) {
                return Some(c);
            }
        }
    }
    let mut all: Vec<&msplc::Channel> = m.channels.iter().collect();
    all.sort_by_key(|c| c.index);
    all.get(ch.index as usize).copied()
}

/// Ob eine CPU oder ein Träger aus der neuen Bibliothek (`SPR…`) gezeichnet ist.
pub fn has_native_cpu(w: &Workspace, nat: &NativePlc) -> bool {
    let Some(p) = w.session.as_ref().and_then(|s| s.project()) else { return false };
    nat.devices.iter().any(|d| p.sym(d.sym).and_then(|r| r.get_str("sign")).is_some_and(|g| g.trim().starts_with("SPR")))
}

/// SPS-Daten aus dem Schema, wenn es Karten (oder eine CPU der neuen Bibliothek) in EWF Darstellung enthält.
pub fn derive(w: &Workspace, cat: &Catalog) -> Option<Derived> {
    let nat: NativePlc = w.session.as_ref()?.native_plc();
    if nat.cards.is_empty() && !has_native_cpu(w, &nat) {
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
    // jede gezeichnete CPU ist eine Station, auch ohne Karte (z.B. aus der Vorlage „SPS-Station“)
    for k in 1..=cpus.len() as u32 {
        let st = new_station(k, &mut d);
        stations.insert(k, st);
    }
    for card in &nat.cards {
        let Some((st, slot, _, _)) = card.channels.iter().find_map(|c| parse_address(&c.address)) else { continue };
        if !stations.contains_key(&st) {
            let s = new_station(st, &mut d);
            stations.insert(st, s);
        }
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
            // Funktionstext = Beschreibung (`tx3`); die Anlage (`tx2`) steht in Box und Zeile darüber
            station.uses.push(ChannelUse { slot, channel: c.name.clone(), dp: ch.dp.clone(), class, text: ch.text.clone(), ..Default::default() });
        }
    }
    d.proj = PlcProject { stations: stations.into_values().collect(), ..Default::default() };
    Some(d)
}
