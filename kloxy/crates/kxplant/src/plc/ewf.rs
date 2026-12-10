//! The PLC in EWF's own representation (card pages with card body and channel rows): channel addresses, changes of
//! the PLC data written into the drawing, rows that move with their card, card references in the CPU slots and the
//! supply of a card. Functions work on the session; the core makes the undo step and loads library symbols.

use super::native::Derived;
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use kxmodel::Field;
use kxplc::layout::layout;
use kxplc::{Catalog, Channel, ModuleType, PlcProject};
use kxsdk::library::plc as ps;
use std::collections::HashMap;

/// The side of its terminals a box on sheet `page` lies on: `1.0` when its outline is above the terminals, `-1.0`
/// below (the box is mirrored). `None` when it is not there.
pub fn box_side(m: &kxmodel::Sheet, sym: kxmodel::PlacementId) -> Option<f64> {
    let p = m.devices.iter().find(|d| d.placement == Some(sym))?;
    let r = p.frame.or(p.bbox)?;
    let pin = p.pins.first().map(|q| q.at[1]).unwrap_or(p.at[1]);
    Some(((r[1] + r[3]) / 2.0 - pin).signum())
}

/// A unit of a station as it is drawn: type, symbol, insertion point, slot.
type PlacedUnit<'a> = (&'a ModuleType, i64, [f64; 2], u16);

/// Address of a channel: `AS1.Slot05.AI00` (number within the channel's class on the card).
pub fn address(station: u32, slot: u16, m: &ModuleType, c: &Channel) -> String {
    let class = c.kind.main_class();
    let mut same: Vec<&Channel> = m.channels.iter().filter(|x| x.kind.serves(class)).collect();
    same.sort_by_key(|x| x.index);
    let n = same.iter().position(|x| x.name == c.name).unwrap_or(c.index as usize);
    format!("AS{station}.Slot{slot:02}.{}{n:02}", class.code())
}

/// Writes a change of the PLC data of a schematic with card pages into the drawing (the drawing stays the
/// truth, the PLC commands work on its image `d.proj`):
///
/// * assignment: data point → `tx1`, function text → `tx3` of the channel row (the box follows), freed = empty;
/// * card moved: addresses of all channel rows (and boxes) to the new slot;
/// * card removed: unlink boxes, delete card body and channel rows.
///
/// CPU, holders and card type are drawn: changing them here is rejected. Jumpers, settings and signals are not in the
/// schematic; the caller keeps them in the project file. Returns the number of changes in the drawing. The caller sets the undo point, rolls back on error and then places the card references.
pub fn apply(s: &mut Session, cat: &Catalog, d: &Derived, after: &PlcProject) -> Result<usize, String> {
    let before = &d.proj;
    let mut n = 0usize;
    for b in &before.stations {
        let Some(a) = after.station(b.id) else { return Err("Eine Station entsteht mit ihrer CPU im Schema (CPU zeichnen oder löschen).".into()) };
        if a.head != b.head || a.holders != b.holders {
            return Err("CPU und Träger stehen im Schema: dort das Gerät setzen oder tauschen.".into());
        }
    }
    if after.stations.len() != before.stations.len() {
        return Err("Eine Station entsteht mit ihrer CPU im Schema (CPU zeichnen oder löschen).".into());
    }
    for b in &before.stations {
        let a = after.station(b.id).expect("oben geprüft");
        // card per symbol: slot before → after
        let mut moved: HashMap<u16, u16> = HashMap::new();
        let mut removed: Vec<&kxplc::Placed> = Vec::new();
        for pb in &b.modules {
            match a.modules.iter().find(|pa| pa.sym.is_some() && pa.sym == pb.sym) {
                None => removed.push(pb),
                Some(pa) => {
                    if pa.typ != pb.typ {
                        return Err("Kartentyp tauschen: Kartenblatt der neuen Karte zeichnen und das alte löschen.".into());
                    }
                    moved.insert(pb.slot, pa.slot);
                }
            }
        }
        if a.modules.iter().any(|pa| pa.sym.is_none() || !b.modules.iter().any(|pb| pb.sym == pa.sym)) {
            return Err("Eine Karte entsteht mit ihrem Kartenblatt (Stecken zeichnet es).".into());
        }
        // assignment: before/after per channel row
        let row = |slot_before: u16, ch: &str| d.rows.get(&(b.id, slot_before, ch.to_ascii_uppercase())).copied();
        let back: HashMap<u16, u16> = moved.iter().map(|(x, y)| (*y, *x)).collect();
        let mut want: HashMap<kxmodel::PlacementId, (String, String)> = HashMap::new();
        for u in &a.uses {
            let Some(sb) = back.get(&u.slot) else { continue };
            if let Some(r) = row(*sb, &u.channel) {
                want.insert(r, (u.dp.clone(), u.text.clone()));
            }
        }
        let mut had: HashMap<kxmodel::PlacementId, (String, String)> = HashMap::new();
        for u in &b.uses {
            if let Some(r) = row(u.slot, &u.channel) {
                had.insert(r, (u.dp.clone(), u.text.clone()));
            }
        }
        let mut rows: Vec<kxmodel::PlacementId> = want.keys().chain(had.keys()).copied().collect();
        rows.sort();
        rows.dedup();
        for r in rows {
            let (dp, text) = want.get(&r).cloned().unwrap_or_default();
            let old = had.get(&r).cloned().unwrap_or_default();
            if (dp.clone(), text.clone()) == old {
                continue;
            }
            if dp != old.0 {
                s.plc_set_text(r, "tx1", &dp);
                n += 1;
            }
            if text != old.1 {
                s.plc_set_text(r, "tx3", &text);
                n += 1;
            }
        }
        // moved: new addresses
        for (from, to) in moved.iter().filter(|(x, y)| x != y) {
            let Some(pm) = b.modules.iter().find(|p| p.slot == *from) else { continue };
            let Some(m) = cat.get(&pm.typ) else { continue };
            for c in &m.channels {
                if let Some(r) = row(*from, &c.name) {
                    let addr = address(b.id, *to, m, c);
                    s.plc_set_text(r, "txt", &addr);
                    n += 1;
                }
            }
        }
        // removed: unlink boxes, delete card and rows
        for pm in removed {
            let Some(card) = pm.sym else { continue };
            let rows: Vec<kxmodel::PlacementId> = d.rows.iter().filter(|((st, sl, _), _)| *st == b.id && *sl == pm.slot).map(|(_, r)| *r).collect();
            for r in &rows {
                s.plc_unlink(*r);
            }
            for sym in std::iter::once(card).chain(rows) {
                if let Some((pg, grp)) = sym_group(s, sym) {
                    s.delete_objects(pg, &grp);
                    n += 1;
                }
            }
        }
    }
    Ok(n)
}

/// Extends the selection by the channel rows of selected card bodies (`MMod_D`) on the same page: they move with the card,
/// as in the user's schematic (there as locked groups). A row alone stays selectable on its own.
pub fn with_rows(s: &Session, page: i64, mut sel: Vec<kxmodel::ElementId>) -> Vec<kxmodel::ElementId> {
    let Some(d) = s.model(page) else { return sel };
    let devs = s.devices();
    let cards: Vec<kxmodel::PlacementId> =
        d.devices.iter().filter(|g| g.class == kxmodel::Class::PlcModule && g.role == kxmodel::Role::Main && sel.contains(&g.symbol)).filter_map(|g| g.placement).collect();
    if cards.is_empty() {
        return sel;
    }
    let rows: Vec<&kxmodel::Placement> = d.devices.iter().filter(|g| g.class == kxmodel::Class::PlcModule && g.role == kxmodel::Role::LinkedPart && !sel.contains(&g.symbol)).collect();
    for g in rows {
        let card = g.placement.and_then(|r| devs.placement(r)?.card);
        if card.is_some_and(|c| cards.contains(&c)) {
            sel.extend(g.members.iter().copied());
        }
    }
    d.sort_by_order(&mut sel);
    sel.dedup();
    sel
}

/// Symbol group (or the object alone) around the `Symb` of symbol `sym`: page and indices.
fn sym_group(s: &mut Session, sym: kxmodel::PlacementId) -> Option<(i64, Vec<kxmodel::ElementId>)> {
    let (pg, _) = s.locate(sym)?;
    let d = s.model(pg)?;
    let g = d.group_by_placement(sym)?;
    Some((pg, g.members.clone()))
}

/// Insertion point of symbol `sym` on its page.
fn sym_pt(s: &mut Session, sym: kxmodel::PlacementId) -> Option<(i64, [f64; 2])> {
    let (pg, _) = s.locate(sym)?;
    s.model(pg)?.group_by_placement(sym).map(|g| (pg, g.at))
}

/// Places card references (`SPV001`, part symbol of the card) into the slots of the drawn CPUs of the new library:
/// one per plugged card, in the field of its slot; a reference in the wrong place (moved) or without a card
/// (removed) is dropped. `slot_ref` is the reference symbol of the library; without it references are only removed.
/// Part of the running change. Returns the number of placed and removed references.
pub fn sync_slot_refs(s: &mut Session, cat: &Catalog, d: &Derived, slot_ref: Option<&SymbolFile>) -> usize {
    // wanted: card → (page, point)
    let mut want: std::collections::BTreeMap<kxmodel::PlacementId, (i64, [f64; 2])> = std::collections::BTreeMap::new();
    // all slot fields: a reference in there without a card is left over (card deleted)
    let mut cells: Vec<(i64, [f64; 2])> = Vec::new();
    let devs = s.devices();
    for st in &d.proj.stations {
        // units with slots: CPU, then the holders; one field per slot in the unit's picture
        let l = layout(cat, st);
        let syms: Vec<Option<kxmodel::PlacementId>> = std::iter::once(st.sym).chain(d.holder_syms.get(&st.id).into_iter().flatten().map(|h| Some(*h))).collect();
        let mut units: Vec<Option<PlacedUnit>> = Vec::new();
        for (u, unit) in l.units.iter().enumerate() {
            let place = syms.get(u).copied().flatten().and_then(|sym| {
                let native = devs.placement(sym).is_some_and(|p| p.symbol.starts_with("SPR"));
                let m = cat.get(&unit.typ).filter(|_| native)?;
                let (pg, at) = sym_pt(s, sym)?;
                Some((m, pg, at, unit.first_slot))
            });
            if let Some((m, pg, at, _)) = place {
                cells.extend((0..m.slots as usize).filter_map(|k| ps::station_slot_ref_at(m, k)).map(|r| (pg, [at[0] + r[0], at[1] + r[1]])));
            }
            units.push(place);
        }
        for md in &st.modules {
            let Some(card) = md.sym else { continue };
            let Some(info) = l.slots.iter().find(|x| x.slot == md.slot) else { continue };
            let Some(Some((m, pg, at, first))) = units.get(info.unit) else { continue };
            let Some(rel) = ps::station_slot_ref_at(m, md.slot.saturating_sub(*first) as usize) else { continue };
            want.insert(card, (*pg, [at[0] + rel[0], at[1] + rel[1]]));
        }
    }
    // present: reference → card
    if s.project().is_none() {
        return 0;
    }
    let have: Vec<(kxmodel::PlacementId, Option<kxmodel::PlacementId>)> = devs.placements().iter().filter(|p| p.symbol == ps::SLOT_REF).map(|p| (p.id, p.master)).collect();
    let mut n = 0;
    let mut placed: Vec<kxmodel::PlacementId> = Vec::new();
    for (rf, card) in have {
        let here = sym_pt(s, rf);
        let keep = match (card.and_then(|c| want.get(&c)), here) {
            (Some((pg, at)), Some((hp, h))) => *pg == hp && (at[0] - h[0]).abs() < 0.5 && (at[1] - h[1]).abs() < 0.5 && !card.is_some_and(|c| placed.contains(&c)),
            _ => false,
        };
        if keep {
            placed.extend(card);
            continue;
        }
        // only references that hung on a card or sit in a slot field disappear; free ones stay
        let in_cell = here.is_some_and(|(hp, h)| cells.iter().any(|(pg, c)| *pg == hp && (c[0] - h[0]).abs() < 0.5 && (c[1] - h[1]).abs() < 0.5));
        if card.is_none() && !in_cell {
            continue;
        }
        if card.is_some() {
            let _ = s.unlink_sub(rf);
        }
        if let Some((pg, grp)) = sym_group(s, rf) {
            s.delete_objects(pg, &grp);
            n += 1;
        }
    }
    let Some(file) = slot_ref else { return n };
    for (card, (pg, at)) in want {
        if placed.contains(&card) {
            continue;
        }
        let Some(range) = s.place_symbol(pg, file, at, None) else { continue };
        let Some(rf) = s.model(pg).and_then(|d| d.placement_of(range.iter().copied())) else { continue };
        if s.link_sub(rf, card, None).is_ok() {
            n += 1;
        }
    }
    n
}

/// Supply of the card as in the user's schematic: below the card the rails L+ and M across the page (break points
/// at both ends), one wire down per group: "+" to L+, "−" to M, "L" (inputs) to "−". Other terminals
/// (COM, GND, Uin) stay open. `breaks` are the break point symbols (back, forward). Returns the number of wires.
pub fn card_supply(s: &mut Session, page: i64, card: kxmodel::PlacementId, m: &ModuleType, frame: [f64; 4], breaks: Option<(&SymbolFile, &SymbolFile)>) -> usize {
    let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.trim().to_string()).unwrap_or_default();
    let pins: Vec<(String, [f64; 2])> = {
        let Some((pg, _)) = s.locate(card) else { return 0 };
        let Some(d) = s.model(pg) else { return 0 };
        let Some(g) = d.group_by_placement(card) else { return 0 };
        g.pins.iter().map(|p| (label(&p.name), p.at)).collect()
    };
    let of = |want: &[&str]| -> Vec<[f64; 2]> {
        let mut v: Vec<[f64; 2]> = pins.iter().filter(|(l, _)| want.contains(&l.as_str())).map(|p| p.1).collect();
        v.sort_by(|a, b| a[0].total_cmp(&b[0]));
        v
    };
    let (plus, minus, l) = (of(&["+"]), of(&["-", "−"]), of(&["L"]));
    if plus.is_empty() && minus.is_empty() {
        return 0;
    }
    let bottom = pins.iter().map(|p| p.1[1]).fold(f64::INFINITY, f64::min);
    let (y_plus, y_minus) = (bottom - 80.0, bottom - 200.0);
    let (x0, x1) = (frame[0] + 40.0, frame[0] + frame[2] - 40.0);
    let st = kxewf::session::default_line_style();
    for (name, y) in [("L+", y_plus), ("M", y_minus)] {
        s.add_line(page, [x0, y], [x1, y], &st);
        if let Some((sp, sn)) = breaks {
            for (sym, x, next) in [(sn, x1, true), (sp, x0, false)] {
                let tag = s.break_tag_for(page, name, next);
                if let Some(range) = s.place_symbol(page, sym, [x, y], tag.as_deref()) {
                    let pin = s.model(page).and_then(|d| d.device_of(*range.first()?).and_then(|g| g.texts.iter().find(|t| matches!(&t.field, Field::Pin) || t.field == Field::Label).map(|t| t.id)));
                    if let Some(i) = pin {
                        s.set_object_text(page, i, name);
                    }
                }
            }
        }
    }
    let mut n = 0;
    // "+": the terminal closest to the group's "−" (the others are bridged on the card)
    if let Some(p) = plus.last() {
        s.add_wire(page, *p, [p[0], y_plus], &st);
        n += 1;
    }
    if let Some(p) = minus.first() {
        s.add_wire(page, *p, [p[0], y_minus], &st);
        n += 1;
        if let Some(q) = l.last() {
            let y = p[1] - 30.0;
            s.add_wire(page, *q, [q[0], y], &st);
            s.add_wire(page, [q[0], y], [p[0], y], &st);
            n += 2;
        }
    }
    let _ = s.reassign_breaks();
    let _ = s.refresh_cross_refs();
    n
}
