//! Drawing the PLC in EWF's own representation:
//!
//! * a card page: card body `MMod_D` and one channel row `lMod_NNN` per channel (address
//!   `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>`, terminals), the supply of the card below;
//! * a box `LAbb_*` linked with a channel row: tag of the card, address, texts, terminals and references come along;
//!   a box that needs another terminal count is swapped for the fitting one on the same side of its wires.
//!
//! Functions work on any schematic through the operations of the model; the core parses the command, makes the undo step
//! and loads library symbols.

use super::ewf::{address, box_side};
use super::native::Derived;
use super::view::{ChannelChoice, PlcSelection};
use kxmodel::edit::{Edit, Schematic, SheetEdit, Turn};
use kxmodel::symbol::SymbolDefinition;
use kxmodel::{Class, Devices, ElementId, Field, PlacementId, PlacementInfo, Role, SheetId};
use kxplc::layout::layout;
use kxplc::{Catalog, Channel, ModuleType};
use kxsdk::api::library::plc as ps;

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

/// Where a placement is drawn: its sheet number, the sheet and its first part.
pub fn view_of(s: &mut dyn Schematic, p: PlacementId) -> Result<(i64, SheetId, ElementId), String> {
    let page = s.devices().placement(p).map(|i| i.page).ok_or("Symbol nicht gefunden.")?;
    let sheet = s.open_sheet(page).ok_or("Blatt nicht geladen.")?;
    let m = s.sheet(sheet).ok_or("Blatt nicht geladen.")?;
    let elem = m.group_by_placement(p).map(|g| g.symbol).ok_or("Symbol nicht gefunden.")?;
    Ok((page, sheet, elem))
}

/// Sets a channel text (`Field::Desc` is the address, `Field::Text(1..=3)` the data point, plant and function) of the
/// channel row or box `p`; its partner follows. A symbol without that text field only has it in the register.
pub fn set_channel_text(s: &mut dyn Schematic, p: PlacementId, field: Field, text: &str) -> Result<(), String> {
    let (page, _, device) = view_of(s, p)?;
    match kxsdk::api::ops::apply(s, page, |sheet| Edit::SetDeviceText { sheet, device, field, text: text.to_string() }) {
        Ok(_) | Err(kxmodel::edit::EditError::WrongElement(_, "ein Gerät ohne dieses Textfeld")) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Releases the channel row or box `p` from its partner; the number of partners released.
pub fn unlink(s: &mut dyn Schematic, p: PlacementId) -> Result<usize, String> {
    let had = s.devices().placement(p).and_then(|i| i.master).is_some();
    let (page, _, view) = view_of(s, p)?;
    kxsdk::api::ops::apply(s, page, |sheet| Edit::LinkChannel { sheet, view, row: None }).map_err(String::from)?;
    Ok(usize::from(had))
}

/// Draws card `m` of `AS<station>` slot `slot` on the empty sheet `page`: the card body `card` on the left (tag and
/// type are left of it), one channel row per channel from top to bottom, the supply below. `breaks` are the break
/// point symbols (back, forward); `row_symbol` gives the symbol of a channel row with the given number of terminals.
pub fn card_page(
    s: &mut dyn Schematic,
    page: i64,
    card: &SymbolDefinition,
    m: &ModuleType,
    (station, slot): (u32, u16),
    breaks: Option<(&SymbolDefinition, &SymbolDefinition)>,
    row_symbol: &dyn Fn(usize) -> Option<SymbolDefinition>,
) -> Result<CardPage, String> {
    let sheet = s.open_sheet(page).ok_or("Blatt nicht geladen.")?;
    let frame = s.sheet(sheet).map(|d| d.header.frame).ok_or("Blatt nicht geladen.")?;
    let at = [frame[0] + 160.0, frame[1] + frame[3] - 80.0];
    let range = kxsdk::api::ops::place(s, page, card, at, None).map_err(|e| format!("Karte konnte nicht gesetzt werden: {e}"))?;
    let placement = |s: &dyn Schematic, range: &[ElementId]| s.sheet(sheet).and_then(|d| d.placement_of(range.iter().copied()));
    let card = placement(s, &range).ok_or("Karte ohne Symbolnummer (kein Projekt?).")?;
    let first = *range.first().ok_or("Karte ohne Symbolnummer (kein Projekt?).")?;
    kxsdk::api::ops::apply(s, page, |sheet| Edit::SetArticle { sheet, device: first, article: m.typ.clone() }).map_err(String::from)?;
    let tag = s.devices().device_of(card).map(|d| d.tag.clone()).unwrap_or_default();
    let mut rows = 0;
    let mut chans: Vec<&Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    for (k, c) in chans.iter().enumerate() {
        let ans = ps::row_terminals(m, c);
        let Some(file) = row_symbol(ans.len()) else { continue };
        let pt = [at[0] + 40.0, at[1] - ps::ROW_H * k as f64];
        let Ok(r) = kxsdk::api::ops::place(s, page, &file, pt, (!tag.is_empty()).then_some(tag.as_str())) else { continue };
        let Some(row) = r.first().copied() else { continue };
        let (index, address) = (k as u16, address(station, slot, m, c));
        if kxsdk::api::ops::apply(s, page, |sheet| Edit::SeatChannel { sheet, row, card, index, address, pins: ans }).is_ok() {
            rows += 1;
        }
    }
    let pins: Vec<(String, [f64; 2])> = {
        let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.trim().to_string()).unwrap_or_default();
        s.sheet(sheet).and_then(|d| d.group_by_placement(card).map(|g| g.pins.iter().map(|p| (label(&p.name), p.at)).collect())).unwrap_or_default()
    };
    let plan = supply(&pins, frame);
    for (name, y) in &plan.rails {
        // Without continuation markers a rail with no connected terminal is floating.
        if breaks.is_none() && !plan.wires.iter().any(|(_, end)| end[1] == *y) {
            continue;
        }
        kxsdk::api::ops::add_wires(s, page, &[([plan.x[0], *y], [plan.x[1], *y])], None, false);
        let Some((sp, sn)) = breaks else { continue };
        for (sym, x, next) in [(sn, plan.x[1], true), (sp, plan.x[0], false)] {
            kxsdk::api::wiring::rails::put_break(s, (page, sheet), &kxsdk::api::ops::symbol(sym), [x, *y], name, next);
        }
    }
    for (a, b) in &plan.wires {
        kxsdk::api::ops::add_wires(s, page, &[(*a, *b)], None, false);
    }
    if !plan.rails.is_empty() {
        let _ = s.apply_sheet(&SheetEdit::LinkBreaks);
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
pub fn relink(s: &mut dyn Schematic, bx: PlacementId, row: Option<PlacementId>, swap_to: Option<&SymbolDefinition>) -> Result<PlacementId, String> {
    let mut bx = bx;
    if let Some(file) = swap_to {
        let own: Vec<(u8, String)> = s.devices().placement(bx).map(|p| p.texts.iter().filter(|(n, _)| (1..=3).contains(n)).cloned().collect()).unwrap_or_default();
        // a linked box has its row as a part symbol, and a swap refuses those: it lets go first and is linked again below
        if s.devices().placement(bx).is_some_and(|p| p.master.is_some()) {
            unlink(s, bx)?;
        }
        let (page, sheet, elem) = view_of(s, bx)?;
        let before = s.sheet(sheet).and_then(|m| box_side(&m, bx)).unwrap_or(1.0);
        let done = kxsdk::api::ops::apply(s, page, |sheet| Edit::Swap { sheet, device: elem, symbol: kxsdk::api::ops::symbol(file) }).map_err(String::from)?;
        let m = s.sheet(sheet).ok_or("Blatt nicht geladen.")?;
        bx = m.placement_of(done.new.iter().copied()).ok_or("Box ohne Symbolnummer.")?;
        if box_side(&m, bx).unwrap_or(1.0) != before {
            let ids = m.group_by_placement(bx).map(|d| vec![d.symbol]).unwrap_or_default();
            kxsdk::api::ops::apply(s, page, |sheet| Edit::Turn { sheet, ids, turn: Turn::MirrorY }).map_err(String::from)?;
        }
        for (n, v) in &own {
            set_channel_text(s, bx, Field::Text(*n), v)?;
        }
    }
    if let Some(row) = row {
        let (page, _, view) = view_of(s, bx)?;
        kxsdk::api::ops::apply(s, page, |sheet| Edit::LinkChannel { sheet, view, row: Some(row) }).map_err(String::from)?;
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
    Some(PlcSelection { target: box_target(page, bx), role: "kanal".into(), page, tag, channel, station, slot, linked: row_of_box.is_some(), shape: String::new(), choices })
}

/// Bind a menu action to a specific placement without sending a 64-bit ID as a JS number.
pub fn box_target(page: i64, placement: PlacementId) -> String {
    format!("{page}/{}", placement.as_i64())
}
