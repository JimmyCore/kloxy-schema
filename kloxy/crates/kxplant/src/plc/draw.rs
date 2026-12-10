//! Drawing the PLC in EWF's own representation:
//!
//! * a card page: card body `MMod_D` and one channel row `lMod_NNN` per channel (address
//!   `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>`, terminals), the supply of the card below;
//! * a box `LAbb_*` linked with a channel row: tag of the card, address, texts, terminals and references come along;
//!   a box that needs another terminal count is swapped for the fitting one on the same side of its wires.
//!
//! Functions work on the session; the core parses the command, makes the undo step and loads library symbols.

use super::ewf::{address, box_side};
use super::native::Derived;
use super::view::{ChannelChoice, PlcSelection};
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Turn};
use kxmodel::{Class, Devices, Field, PlacementId, PlacementInfo, Role};
use kxplc::layout::layout;
use kxplc::{Catalog, Channel, ModuleType};
use kxsdk::library::plc as ps;

/// A box of a channel row or reference (`LAbb_*`): the linked view of a channel.
pub fn is_linked_box(p: &PlacementInfo) -> bool {
    p.role == Role::Linked && matches!(p.class, Class::PlcChannel | Class::Break)
}

/// A channel row of a card page (`lMod_*`).
pub fn is_row(p: &PlacementInfo) -> bool {
    p.role == Role::LinkedPart && p.class == Class::PlcModule
}

/// Station from `AS1`, `1` or a station tag; without a value the only one (or 1 if there is none yet).
pub fn station_of(d: Option<&Derived>, arg: Option<&str>) -> Result<u32, String> {
    let stations: Vec<u32> = d.map(|d| d.proj.stations.iter().map(|s| s.id).collect()).unwrap_or_default();
    match arg.map(str::trim).filter(|s| !s.is_empty()) {
        None => match stations.len() {
            0 => Ok(1),
            1 => Ok(stations[0]),
            _ => Err("Station angeben (station=AS1).".into()),
        },
        Some(s) => {
            if let Ok(n) = s.to_ascii_uppercase().trim_start_matches("AS").parse::<u32>() {
                return Ok(n);
            }
            d.and_then(|d| d.proj.station_by_tag(s)).map(|st| st.id).ok_or_else(|| format!("Station {s} gibt es nicht."))
        }
    }
}

/// Next free slot of the station (by CPU and holders, else after the highest used number).
pub fn next_slot(cat: &Catalog, d: Option<&Derived>, station: u32) -> u16 {
    let used: Vec<u16> = d.map(|d| d.cards.keys().filter(|(s, _)| *s == station).map(|(_, x)| *x).collect()).unwrap_or_default();
    if let Some(st) = d.and_then(|d| d.proj.station(station)) {
        if let Some(s) = layout(cat, st).slots.iter().map(|s| s.slot).find(|s| !used.contains(s)) {
            return s;
        }
    }
    used.iter().max().map(|m| m + 1).unwrap_or(0)
}

/// What a card page drew.
#[derive(Clone, Debug, PartialEq)]
pub struct CardPage {
    pub card: PlacementId,
    pub tag: String,
    pub rows: usize,
}

/// Draws card `m` of `AS<station>` slot `slot` on the empty sheet `page`: the card body `card` on the left (tag and
/// type are left of it), one channel row per channel from top to bottom, the supply below. `breaks` are the break
/// point symbols (back, forward).
pub fn card_page(s: &mut Session, page: i64, card: &SymbolFile, m: &ModuleType, station: u32, slot: u16, breaks: Option<(&SymbolFile, &SymbolFile)>) -> Result<CardPage, String> {
    let frame = s.doc(page).map(|d| d.header().frame).ok_or("Blatt nicht geladen.")?;
    let at = [frame[0] + 160.0, frame[1] + frame[3] - 80.0];
    let range = kxsdk::ops::place(s, page, card, at, None).map_err(|e| format!("Karte konnte nicht gesetzt werden: {e}"))?;
    let card = s.model(page).and_then(|d| d.placement_of(range.iter().copied())).ok_or("Karte ohne Symbolnummer (kein Projekt?).")?;
    let tag = s.devices().device_of(card).map(|d| d.tag.clone()).unwrap_or_default();
    s.plc_setup_card(card, &m.typ);
    let mut rows = 0;
    let mut chans: Vec<&Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    for (k, c) in chans.iter().enumerate() {
        let ans = ps::row_terminals(m, c);
        let Ok(file) = SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&ps::row_symbol(ans.len()))) else { continue };
        let pt = [at[0] + 40.0, at[1] - ps::ROW_H * k as f64];
        let Ok(r) = kxsdk::ops::place(s, page, &file, pt, (!tag.is_empty()).then_some(tag.as_str())) else { continue };
        if let Some(row) = s.model(page).and_then(|d| d.placement_of(r.iter().copied())) {
            s.plc_setup_row(row, card, k as u16, &address(station, slot, m, c), &ans);
            rows += 1;
        }
    }
    let pins: Vec<(String, [f64; 2])> = {
        let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.trim().to_string()).unwrap_or_default();
        s.model(page).and_then(|d| d.group_by_placement(card).map(|g| g.pins.iter().map(|p| (label(&p.name), p.at)).collect())).unwrap_or_default()
    };
    let plan = supply(&pins, frame);
    let st = kxewf::session::default_line_style();
    for (name, y) in &plan.rails {
        s.add_line(page, [plan.x[0], *y], [plan.x[1], *y], &st);
        let Some((sp, sn)) = breaks else { continue };
        for (sym, x, next) in [(sn, plan.x[1], true), (sp, plan.x[0], false)] {
            let tag = s.break_tag_for(page, name, next);
            let Some(range) = s.place_symbol(page, sym, [x, *y], tag.as_deref()) else { continue };
            let pin = s.model(page).and_then(|d| d.device_of(*range.first()?).and_then(|g| g.texts.iter().find(|t| matches!(&t.field, Field::Pin) || t.field == Field::Label).map(|t| t.id)));
            if let Some(i) = pin {
                s.set_object_text(page, i, name);
            }
        }
    }
    for (a, b) in &plan.wires {
        s.add_wire(page, *a, *b, &st);
    }
    if !plan.rails.is_empty() {
        let _ = s.reassign_breaks();
        let _ = s.refresh_cross_refs();
    }
    Ok(CardPage { card, tag, rows })
}

/// The supply of a card as in the user's schematic.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Supply {
    /// The rails `L+` and `M` across the page: name and height.
    pub rails: Vec<(&'static str, f64)>,
    /// Left and right end of the rails.
    pub x: [f64; 2],
    pub wires: Vec<([f64; 2], [f64; 2])>,
}

/// Supply of a card with terminals `pins` (label, place) in `frame`: below the card the rails L+ and M across the
/// page, one wire down per group: "+" to L+, "−" to M, "L" (inputs) to "−". Other terminals (COM, GND, Uin) stay
/// open. Nothing for a card without "+" and "−".
pub fn supply(pins: &[(String, [f64; 2])], frame: [f64; 4]) -> Supply {
    let of = |want: &[&str]| -> Vec<[f64; 2]> {
        let mut v: Vec<[f64; 2]> = pins.iter().filter(|(l, _)| want.contains(&l.as_str())).map(|p| p.1).collect();
        v.sort_by(|a, b| a[0].total_cmp(&b[0]));
        v
    };
    let (plus, minus, l) = (of(&["+"]), of(&["-", "−"]), of(&["L"]));
    if plus.is_empty() && minus.is_empty() {
        return Supply::default();
    }
    let bottom = pins.iter().map(|p| p.1[1]).fold(f64::INFINITY, f64::min);
    let (y_plus, y_minus) = (bottom - 80.0, bottom - 200.0);
    let mut wires = Vec::new();
    // "+": the terminal closest to the group's "−" (the others are bridged on the card)
    if let Some(p) = plus.last() {
        wires.push((*p, [p[0], y_plus]));
    }
    if let Some(p) = minus.first() {
        wires.push((*p, [p[0], y_minus]));
        if let Some(q) = l.last() {
            let y = p[1] - 30.0;
            wires.push((*q, [q[0], y]));
            wires.push(([q[0], y], [p[0], y]));
        }
    }
    Supply { rails: vec![("L+", y_plus), ("M", y_minus)], x: [frame[0] + 40.0, frame[0] + frame[2] - 40.0], wires }
}

/// The box a box with symbol `symbol` becomes to show a channel row with `pins` terminals; `None` when it fits or is
/// not a box of the own library.
pub fn swap_for(symbol: &str, pins: usize) -> Option<&'static str> {
    let (have, want) = (symbol.trim(), ps::box_for(pins));
    (have != want && (ps::BOXES.contains(&have) || ps::OLD_UP.iter().any(|(o, _)| *o == have))).then_some(want)
}

/// Boxes of an earlier library with the terminals at the top: box, the I/O box it becomes and its channel row.
pub fn old_boxes(devs: &Devices) -> Vec<(PlacementId, &'static str, Option<PlacementId>)> {
    devs.placements().iter().filter_map(|p| ps::OLD_UP.iter().find(|(o, _)| *o == p.symbol.trim()).map(|(_, to)| (p.id, *to, p.master))).collect()
}

/// Links box `bx` with channel row `row`. With `swap_to` the box is first swapped for that symbol, keeping its
/// wires, its own texts and the side of its wires it hangs on. Returns the box (a new one after a swap).
pub fn relink(s: &mut Session, bx: PlacementId, row: Option<PlacementId>, swap_to: Option<&SymbolFile>) -> Result<PlacementId, String> {
    let mut bx = bx;
    if let Some(file) = swap_to {
        let own: Vec<(&str, String)> = s
            .devices()
            .placement(bx)
            .map(|p| p.texts.iter().filter(|(n, _)| (1..=3).contains(n)).map(|(n, v)| (["tx1", "tx2", "tx3"][*n as usize - 1], v.clone())).collect())
            .unwrap_or_default();
        let (page, _) = s.locate(bx).ok_or("Box nicht gefunden.")?;
        let m = s.model(page).ok_or("Blatt nicht geladen.")?;
        let before = box_side(&m, bx).unwrap_or(1.0);
        let elem = m.devices.iter().find(|d| d.placement == Some(bx)).map(|d| d.symbol).ok_or("Box nicht gefunden.")?;
        let range = s.swap_symbol(page, elem, file)?;
        let m = s.model(page).ok_or("Blatt nicht geladen.")?;
        bx = m.placement_of(range.iter().copied()).ok_or("Box ohne Symbolnummer.")?;
        if box_side(&m, bx).unwrap_or(1.0) != before {
            let ids = m.devices.iter().find(|d| d.placement == Some(bx)).map(|d| vec![d.symbol]).unwrap_or_default();
            kxsdk::ops::apply(s, page, |sheet| Edit::Turn { sheet, ids, turn: Turn::MirrorY }).map_err(|e| e.to_string())?;
        }
        for (k, v) in &own {
            s.plc_set_text(bx, k, v);
        }
    }
    if let Some(row) = row {
        s.plc_link(bx, row)?;
    }
    Ok(bx)
}

/// The channels a box on `page` can show: all channels of all drawn cards, the current one marked.
pub fn selection(devs: &Devices, cat: &Catalog, d: Option<&Derived>, page: i64, bx: PlacementId) -> Option<PlcSelection> {
    let r = devs.placement(bx)?;
    let row_of_box = r.master;
    let mut choices = Vec::new();
    let (mut tag, mut channel, mut station, mut slot) = (String::new(), String::new(), None, None);
    for (d, st) in d.iter().flat_map(|d| d.proj.stations.iter().map(move |st| (d, st))) {
        for pm in &st.modules {
            let Some(m) = cat.get(&pm.typ) else { continue };
            let mut chans: Vec<&Channel> = m.channels.iter().collect();
            chans.sort_by_key(|c| c.index);
            for c in chans {
                let key = (st.id, pm.slot, c.name.to_ascii_uppercase());
                let Some(&row) = d.rows.get(&key) else { continue };
                let rr = devs.placement(row);
                let current = row_of_box == Some(row);
                if current {
                    (tag, channel, station, slot) = (pm.tag.clone(), c.name.clone(), Some(st.id), Some(pm.slot));
                }
                let drawn = d.boxes.get(&key).cloned().unwrap_or_default();
                choices.push(ChannelChoice {
                    station: st.id,
                    slot: pm.slot,
                    card: pm.tag.clone(),
                    typ: pm.typ.clone(),
                    channel: c.name.clone(),
                    kind: c.kind.code().into(),
                    terminals: rr.map(|x| x.pins.join(", ")).unwrap_or_default(),
                    address: None,
                    dp: rr.map(|x| x.text(1).to_string()).unwrap_or_default(),
                    drawn: if current && drawn == r.location { String::new() } else { drawn },
                    fits: true,
                    current,
                });
            }
        }
    }
    Some(PlcSelection { role: "kanal".into(), page, tag, channel, station, slot, linked: row_of_box.is_some(), shape: String::new(), choices })
}
