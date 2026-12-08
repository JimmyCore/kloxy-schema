//! Plugging cards into PLC stations and choosing the symbol for a station, card or channel.

use super::drawn::takes;
use kxplc::check::{check, CheckContext, Severity};
use kxplc::layout::layout;
use kxplc::{Catalog, Placed, PlcProject, Station};
use kxsdk::library::plc as ps;
use std::path::Path;

/// Checks that reject plugging a module.
pub const PLUG_CHECKS: [&str; 6] = ["PLC001", "PLC002", "PLC003", "PLC004", "PLC006", "PLC025"];

/// Errors of a station (only these codes), as text for the rejection.
pub fn station_errors(cat: &Catalog, proj: &PlcProject, id: u32, codes: &[&str]) -> Vec<String> {
    check(cat, proj, &CheckContext::default()).into_iter().filter(|f| f.station == Some(id) && f.severity == Severity::Error && codes.contains(&f.code)).map(|f| f.message).collect()
}

/// Plugs a module into a station: into `slot` or the first fitting free slot. Checks like `plc.module`.
/// Returns the slot and a message.
pub fn plug(cat: &Catalog, proj: &mut PlcProject, id: u32, typ: &str, slot: Option<u16>, tag: &str, force: bool) -> Result<(u16, String), String> {
    let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?;
    let l = layout(cat, proj.station(id).ok_or("Station gibt es nicht.")?);
    if l.rio {
        return Err("E-Line-Module haben keine Steckplätze: die Kanäle gehören dem Modul selbst.".into());
    }
    let st = proj.station_mut(id).expect("eben geprüft");
    let slot = match slot {
        Some(s) => s,
        None => l
            .slots
            .iter()
            .map(|s| s.slot)
            .find(|s| {
                st.module_at(*s).is_none() && m.allowed_slots.is_none_or(|(a, b)| (a..=b).contains(s)) && !(m.is_analogue() && l.slot(*s).and_then(|x| x.base) == Some(kxplc::layout::WATCHDOG_BASE))
            })
            .ok_or_else(|| format!("{}: kein passender freier Steckplatz in {}. Modulträger ergänzen oder einen Steckplatz freimachen.", m.typ, st.tag))?,
    };
    if let Some(p) = st.module_at(slot) {
        return Err(format!("Steckplatz {slot} ist mit {} belegt.", p.typ));
    }
    st.modules.push(Placed { slot, typ: m.typ.clone(), tag: tag.to_string(), ..Default::default() });
    st.modules.sort_by_key(|p| p.slot);
    let stag = st.tag.clone();
    let errs = station_errors(cat, proj, id, &PLUG_CHECKS);
    if !errs.is_empty() && !force {
        return Err(format!("Nicht gesteckt: {}", errs.join(" ")));
    }
    let base = l.slot(slot).and_then(|s| s.base).map(|b| format!(", Basisadresse {b}")).unwrap_or_default();
    Ok((slot, format!("{} in {stag} Steckplatz {slot} gesteckt{base}.", m.typ)))
}

/// What the next placed PLC symbol represents: the station (`slot` empty), a card (`channel` empty) or a channel.
#[derive(Clone, Debug, PartialEq)]
pub struct PlcBind {
    pub station: u32,
    pub slot: Option<u16>,
    pub channel: Option<String>,
    /// Placing a card or CPU (`plc.card`): plug it or create the PLC only on the click
    pub plug: Option<Plug>,
}

/// A card that is plugged when its overview is placed.
#[derive(Clone, Debug, PartialEq)]
pub struct Plug {
    pub typ: String,
    pub station: Option<u32>,
}

/// Where a card goes when placed: the chosen or first fitting PLC (E-Line: a station of its own, `None`).
/// Checks on a copy whether a fitting slot is free (with a module holder). Without a fitting PLC an error.
pub fn plan_plug(cat: &Catalog, proj: &PlcProject, typ: &str, want: Option<u32>) -> Result<(Option<u32>, String), String> {
    let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?;
    match m.kind {
        kxplc::ModuleKind::Rio => return Ok((None, format!("{} wird eine eigene Station {}", m.typ, proj.next_tag()))),
        kxplc::ModuleKind::Io | kxplc::ModuleKind::Comm | kxplc::ModuleKind::Memory => {}
        _ => return Err(format!("{} ist keine E/A-Karte. Karten (E/A, Kommunikation, Speicher) und E-Line-Module lassen sich setzen.", m.typ)),
    }
    let fits = |st: &&Station| takes(st, m) && !layout(cat, st).rio;
    // the chosen station if the card fits, else the first fitting one
    let target = want.and_then(|id| proj.station(id)).filter(fits).or_else(|| proj.stations.iter().find(fits));
    match target {
        Some(st) => {
            let mut p = proj.clone();
            let (slot, holder) = plug_auto(cat, &mut p, st.id, &m.typ)?;
            let extra = holder.map(|h| format!(", dafür kommt ein Modulträger {h} dazu")).unwrap_or_default();
            Ok((Some(st.id), format!("{} kommt in {} Steckplatz {slot}{extra}", m.typ, st.module_tag(slot))))
        }
        // never a PLC by itself: place the PLC first (search for the CPU or a symbol from the library)
        None => Err(format!("Keine passende SPS für {}.", m.typ)),
    }
}

/// Plugs a card into the first fitting free slot; if none is free, the usual module holder of the family is added
/// (first in the catalog). Returns the slot and the added holder.
pub fn plug_auto(cat: &Catalog, proj: &mut PlcProject, id: u32, typ: &str) -> Result<(u16, Option<String>), String> {
    let first = match plug(cat, &mut proj.clone(), id, typ, None, "", false) {
        Ok(_) => return plug(cat, proj, id, typ, None, "", false).map(|(s, _)| (s, None)),
        Err(e) => e,
    };
    let family = proj.station(id).map(|s| s.family.clone()).unwrap_or_default();
    for h in cat.holders(&family) {
        let mut p = proj.clone();
        p.station_mut(id).expect("Station geprüft").holders.push(h.typ.clone());
        if let Ok((slot, _)) = plug(cat, &mut p, id, typ, None, "", false) {
            *proj = p;
            return Ok((slot, Some(h.typ.clone())));
        }
    }
    Err(first)
}

/// Symbol id and text for station, card or channel.
pub fn symbol_for(company: &Path, cat: &Catalog, st: &Station, b: &PlcBind) -> Result<(String, String), String> {
    let Some(slot) = b.slot else {
        return ps::overview_id(company, &st.head).map(|id| (id, format!("Station {} ({})", st.tag, st.head))).ok_or_else(|| format!("Für {} gibt es kein Stationssymbol.", st.head));
    };
    let l = layout(cat, st);
    let m = kxplc::assign::module_type(cat, st, &l, slot).ok_or_else(|| format!("In Steckplatz {slot} von {} steckt kein Modul.", st.tag))?;
    match &b.channel {
        Some(c) => {
            let ch = m.channel(c).ok_or_else(|| format!("{} hat keinen Kanal {c}.", m.typ))?;
            Ok((ps::tile_for(m, ch).0.to_string(), format!("{} {}", st.module_tag(slot), ch.name)))
        }
        None => ps::overview_id(company, &m.typ).map(|id| (id, format!("Kartenübersicht {} ({})", st.module_tag(slot), m.typ))).ok_or_else(|| format!("Für {} gibt es keine Kartenübersicht.", m.typ)),
    }
}
