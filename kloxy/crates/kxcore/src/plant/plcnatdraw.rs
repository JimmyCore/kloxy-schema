//! Drawing the PLC in EWF's own representation:
//!
//! * placing a card = card page: card body `MMod_D` and one channel row `lMod_NNN` per channel (`mod` = card, address
//!   `AS<Station>.Slot<nn>.<DI|DO|AI|AO><nn>`, terminals), library "Firma SPS" (groups M and Z);
//! * a box `LAbb_*` from the library is linked with a channel row through "Kanal ▸ Karte ▸ Kanal"
//!   (`Session::plc_link`): tag of the card, address, texts, terminals and references come along.
//!
//! The PLC data follows the drawing (`kxplant::plc::native::derive`).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{derived, plc_catalog, slot_arg};
use crate::plant::plcdraw::{ChannelChoice, PlcSelection};
use crate::workspace::Workspace;
use kxmodel::Field;
use kxplant::plc::native::{has_native_cpu, Derived};
use kxplc::layout::layout;
use kxplc::{Catalog, Channel, ModuleKind, ModuleType};
use kxsdk::library::plc as ps;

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

/// Whether the schematic holds the PLC in EWF's own representation (at least one card page; loose boxes alone
/// do not count, they are in sample schematics too).
pub fn is_native(w: &Workspace) -> bool {
    w.session.as_ref().is_some_and(|s| {
        let nat = s.native_plc();
        !nat.cards.is_empty() || has_native_cpu(s, &nat)
    })
}

/// Whether `sym` is a box (`LAbb_*`).
pub fn is_box(w: &Workspace, sym: kxmodel::PlacementId) -> bool {
    w.session.as_ref().and_then(|s| s.devices().placement(sym).map(super::plcdraw::native_box)).unwrap_or(false)
}

/// Channel row of a card overview (`lMod_*`).
fn is_row(p: &kxmodel::PlacementInfo) -> bool {
    p.role == kxmodel::Role::LinkedPart && p.class == kxmodel::Class::PlcModule
}

/// Selected box or channel row: (page, symbol). Also channel rows in locked groups.
fn selected(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let s = w.session.as_ref()?;
    let m = s.model(w.sel_page)?;
    let sym = m.group_of(*w.selection.first()?)?.placement?;
    let devs = s.devices();
    let p = devs.placement(sym)?;
    (super::plcdraw::native_box(p) || is_row(p)).then_some((w.sel_page, sym))
}

/// The selected box: (page, symbol).
pub fn selected_box(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    selected(w).filter(|(_, s)| is_box(w, *s))
}

/// Station from `station=1`, `station=AS1` or the tag; without a value the only one (or AS1 if there is none yet).
fn station_arg(d: Option<&Derived>, args: &[(String, String)]) -> Result<u32, String> {
    let stations: Vec<u32> = d.map(|d| d.proj.stations.iter().map(|s| s.id).collect()).unwrap_or_default();
    match get(args, &["station", "as"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => match stations.len() {
            0 => Ok(1),
            1 => Ok(stations[0]),
            _ => Err("Station angeben (station=AS1).".into()),
        },
        Some(s) => {
            let up = s.to_ascii_uppercase();
            if let Ok(n) = up.trim_start_matches("AS").parse::<u32>() {
                return Ok(n);
            }
            d.and_then(|d| d.proj.station_by_tag(s)).map(|st| st.id).ok_or_else(|| format!("Station {s} gibt es nicht."))
        }
    }
}

// ------------------------------------------------------------------ Card page

/// Place a card: new card page with card body and all channel rows (`typ=PCD2.E110`, optionally `station=AS1`,
/// `steckplatz=6`, `blatt=…`, `titel=…`, `formular=…`). Without a slot the next free one of the station. One
/// undo step.
pub fn card_sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = crate::plant::plcdraw::ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let Some(typ) = get(&args, &["typ", "modul", "karte"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string) else {
        return out(w, false, "Karte angeben (typ=PCD2.E110).", vec![]);
    };
    let Some(m) = cat.get(&typ).cloned() else { return out(w, false, format!("{typ} ist im Katalog nicht bekannt."), vec![]) };
    if matches!(m.kind, ModuleKind::Cpu | ModuleKind::Holder | ModuleKind::Rio) || m.channels.is_empty() {
        return out(w, false, format!("{} hat keine Kanäle: nur E/A-Karten bekommen ein Kartenblatt.", m.typ), vec![]);
    }
    let d = derived(w, &cat);
    let station = match station_arg(d.as_ref(), &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot", "platz"]) {
        Ok(Some(s)) => s,
        Ok(None) => next_slot(&cat, d.as_ref(), station),
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Some(at) = d.as_ref().and_then(|d| d.cards.get(&(station, slot))) {
        return out(w, false, format!("Steckplatz {slot} von AS{station} ist belegt (Kartenblatt /{at})."), vec![]);
    }
    let dir = crate::base::settings::company_dir();
    let Some(card_id) = ps::native_id(&dir, &m.typ) else { return out(w, false, format!("Für {} gibt es kein Kartensymbol.", m.typ), vec![]) };
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| format!("SPS AS{station} Steckplatz {slot} {}", m.typ));
    let form = match get(&args, &["formular", "vorlage"]).map(str::to_string).filter(|f| !f.is_empty()).or_else(|| w.forms().first().map(|f| f.path.clone())) {
        Some(f) => f,
        None => return out(w, false, "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).", vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.mark_side();
    let Some(h) = w.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, _, fh] = h.frame;
    // card body on the left (tag and type are left of it), rows from top to bottom
    let at = [fx + 160.0, fy + fh - 80.0];
    fn load(w: &mut Workspace, id: &str) -> Option<std::rc::Rc<kxewf::library::SymbolFile>> {
        let path = w.book.find(id)?.path.clone();
        w.book.symbol(&path)
    }
    let Some(file) = load(w, &card_id) else { return out(w, false, format!("Symbol {card_id} nicht gefunden."), vec![num]) };
    let Some(range) = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, at, None)) else { return out(w, false, "Karte konnte nicht gesetzt werden.", vec![num]) };
    let card = w.session.as_ref().and_then(|s| s.model(num)).and_then(|d| d.placement_of(range.iter().copied()));
    let Some(card) = card else { return out(w, false, "Karte ohne Symbolnummer (kein Projekt?).", vec![num]) };
    let tag = w.session.as_ref().and_then(|s| s.devices().device_of(card).map(|d| d.tag.clone())).unwrap_or_default();
    if let Some(s) = w.session.as_mut() {
        s.plc_setup_card(card, &m.typ);
    }
    let mut rows = 0;
    let mut chans: Vec<&Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    for (k, c) in chans.iter().enumerate() {
        let ans = ps::row_terminals(&m, c);
        let id = if ans.len() >= 2 { ps::ROW_TWO } else { ps::ROW_ONE };
        let Some(file) = load(w, id) else { continue };
        let pt = [at[0] + 40.0, at[1] - ps::ROW_H * k as f64];
        let bmk = (!tag.is_empty()).then_some(tag.as_str());
        let Some(r) = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, pt, bmk)) else { continue };
        let row = w.session.as_ref().and_then(|s| s.model(num)).and_then(|d| d.placement_of(r.iter().copied()));
        if let (Some(row), Some(s)) = (row, w.session.as_mut()) {
            s.plc_setup_row(row, card, k as u16, &address(station, slot, &m, c), &ans);
            rows += 1;
        }
    }
    supply(w, num, card, &m, h.frame);
    sync_slot_refs(w);
    w.touch_all();
    w.view_page = num;
    let shown = if tag.is_empty() { m.typ.clone() } else { format!("-{} {}", tag.trim_start_matches(['-', '=', '+']), m.typ) };
    let mut o = out(w, true, format!("Blatt {num}: Karte {shown} in AS{station} Steckplatz {slot}, {rows} Kanalzeilen."), vec![num]);
    o.changed = vec![num];
    o
}

/// `plc.card` in a schematic with card pages: I/O card = card page; CPU or holder on the pointer (device with
/// slots, `MMod_K`/`MGer_K`; the n-th CPU in the schematic is station `AS<n>`).
pub fn card_or_cpu(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let typ = get(&args, &["typ", "modul", "karte"]).map(str::trim).unwrap_or("").to_string();
    let kind = plc_catalog().get(&typ).map(|m| m.kind);
    if !matches!(kind, Some(ModuleKind::Cpu | ModuleKind::Holder)) {
        return card_sheet(w, arg);
    }
    if let Err(e) = crate::plant::plcdraw::ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let Some(id) = ps::native_id(&crate::base::settings::company_dir(), &typ) else { return out(w, false, format!("Für {typ} gibt es kein Symbol."), vec![]) };
    let mut o = crate::commands::exec_arg(w, "tool.place", Some(&id));
    if o.ok {
        o.message = format!("{typ}: Klick ins Blatt setzt das Gerät.");
    }
    o
}

/// Next free slot of the station (by CPU and holders, else after the highest used number).
fn next_slot(cat: &Catalog, d: Option<&Derived>, station: u32) -> u16 {
    let used: Vec<u16> = d.map(|d| d.cards.keys().filter(|(s, _)| *s == station).map(|(_, x)| *x).collect()).unwrap_or_default();
    if let Some(st) = d.and_then(|d| d.proj.station(station)) {
        let l = layout(cat, st);
        if let Some(s) = l.slots.iter().map(|s| s.slot).find(|s| !used.contains(s)) {
            return s;
        }
    }
    used.iter().max().map(|m| m + 1).unwrap_or(0)
}

// ------------------------------------------------------------------ Linking a box

/// Choice for the context menu and channel choice when a box is selected: all channels of all drawn cards.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    let (page, sym) = selected_box(w)?;
    let cat = plc_catalog();
    let d = derived(w, &cat);
    let devs = w.session.as_ref()?.devices();
    let r = devs.placement(sym)?;
    let row_of_box = r.master;
    let here = r.location.clone();
    let mut choices = Vec::new();
    let (mut tag, mut channel, mut station, mut slot) = (String::new(), String::new(), None, None);
    if let Some(d) = &d {
        for st in &d.proj.stations {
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
                        drawn: if current && drawn == here { String::new() } else { drawn },
                        fits: true,
                        current,
                    });
                }
            }
        }
    }
    Some(PlcSelection { role: "kanal".into(), page, tag, channel, station, slot, linked: row_of_box.is_some(), shape: String::new(), choices })
}

/// `plc.link` for a box: link with the channel row `station=1;steckplatz=5;kanal=AI0`. If the channel needs another
/// terminal count, a box of the own library is swapped for the fitting one (top/bottom stays).
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some((_, bx)) = selected_box(w) else { return out(w, false, "Erst eine SPS-Box im Blatt wählen.", vec![]) };
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Im Schema ist noch keine SPS-Karte gezeichnet (Karte setzen erzeugt das Kartenblatt).", vec![]) };
    let station = match station_arg(Some(&d), &args) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot", "platz"]) {
        Ok(Some(s)) => s,
        Ok(None) => return out(w, false, "Steckplatz angeben (steckplatz=5).", vec![]),
        Err(e) => return out(w, false, e, vec![]),
    };
    let channel = get(&args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_ascii_uppercase();
    let Some(&row) = d.rows.get(&(station, slot, channel.clone())) else {
        return out(w, false, format!("AS{station} Steckplatz {slot} hat keine Kanalzeile {channel}."), vec![]);
    };
    if let Some(at) = d.boxes.get(&(station, slot, channel.clone())) {
        let mine = w.session.as_ref().and_then(|s| s.devices().placement(bx)?.master) == Some(row);
        if mine {
            return out(w, true, format!("{channel} ist schon mit dieser Box verknüpft."), vec![]);
        }
        return out(w, false, format!("{channel} ist schon gezeichnet (/{at}). Dort lösen oder die Box dort verwenden."), vec![]);
    }
    let devs = w.session.as_ref().map(|s| s.devices()).unwrap_or_default();
    let want = devs.placement(row).map(|r| r.pins.len()).unwrap_or(1);
    let sign = devs.placement(bx).map(|r| r.symbol.clone()).unwrap_or_default();
    let swap_to = match (sign.as_str(), want >= 2) {
        (ps::BOX_DOWN, true) => Some(ps::BOX_DOWN_TWO),
        (ps::BOX_DOWN_TWO, false) => Some(ps::BOX_DOWN),
        (ps::BOX_UP, true) => Some(ps::BOX_UP_TWO),
        (ps::BOX_UP_TWO, false) => Some(ps::BOX_UP),
        _ => None,
    };
    // own texts of the box (e.g. "Betrieb" from a template) survive the swap
    let own: Vec<(&str, String)> = w
        .session
        .as_ref()
        .and_then(|s| s.devices().placement(bx).map(|p| p.texts.iter().filter(|(n, _)| (1..=3).contains(n)).map(|(n, v)| (["tx1", "tx2", "tx3"][*n as usize - 1], v.clone())).collect()))
        .unwrap_or_default();
    w.checkpoint();
    w.mark_side();
    let mut bx = bx;
    if let Some(id) = swap_to {
        let o = crate::draw::insert::swap(w, Some(id));
        if !o.ok {
            w.rollback();
            return out(w, false, format!("Box konnte nicht getauscht werden: {}", o.message), vec![]);
        }
        w.fold_last_step();
        match selected_box(w) {
            Some((_, s)) => bx = s,
            None => {
                w.rollback();
                return out(w, false, "Auswahl ist verloren gegangen.", vec![]);
            }
        }
        if let Some(s) = w.session.as_mut() {
            for (k, v) in &own {
                s.plc_set_text(bx, k, v);
            }
        }
    }
    let res = w.session.as_mut().map(|s| s.plc_link(bx, row)).unwrap_or(Err("Kein Schema.".into()));
    if let Err(e) = res {
        w.rollback();
        return out(w, false, e, vec![]);
    }
    w.touch_all();
    w.follow_reset();
    let tag = d.proj.station(station).and_then(|st| st.modules.iter().find(|m| m.slot == slot)).map(|m| m.tag.clone()).unwrap_or_default();
    out(w, true, format!("Box verknüpft: {tag} {channel}."), vec![])
}

/// `plc.unlink` for a box or channel row: unlink both sides.
pub fn unlink(w: &mut Workspace) -> CommandOut {
    let Some((_, sym)) = selected(w) else { return out(w, false, "Erst eine SPS-Box oder Kanalzeile wählen.", vec![]) };
    w.checkpoint();
    w.mark_side();
    let n = w.session.as_mut().map(|s| s.plc_unlink(sym)).unwrap_or(0);
    if n == 0 {
        w.drop_checkpoint();
        return out(w, false, "Nicht verknüpft.", vec![]);
    }
    w.touch_all();
    w.follow_reset();
    out(w, true, "Kanal gelöst.", vec![])
}

// ------------------------------------------------------------------ Data → drawing

/// Writes a change of the PLC data of a schematic with card pages into the drawing (the drawing stays the
/// truth, the PLC commands work on its image `d.proj`):
///
/// * assignment: data point → `tx1`, function text → `tx3` of the channel row (the box follows), freed = empty;
/// * card moved: addresses of all channel rows (and boxes) to the new slot;
/// * card removed: unlink boxes, delete card body and channel rows.
///
/// CPU, holders, card type, jumpers and settings are not in the schematic like that: rejected. Returns the number of
/// changes. The caller sets the undo point and rolls back on error.
pub fn apply(w: &mut Workspace, cat: &Catalog, d: &Derived, after: &kxplc::PlcProject) -> Result<usize, String> {
    use std::collections::HashMap;
    let before = &d.proj;
    let mut n = 0usize;
    let mut drawable = false;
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
            drawable = true;
            if let Some(s) = w.session.as_mut() {
                if dp != old.0 {
                    s.plc_set_text(r, "tx1", &dp);
                    n += 1;
                }
                if text != old.1 {
                    s.plc_set_text(r, "tx3", &text);
                    n += 1;
                }
            }
        }
        // moved: new addresses
        for (from, to) in moved.iter().filter(|(x, y)| x != y) {
            drawable = true;
            let Some(pm) = b.modules.iter().find(|p| p.slot == *from) else { continue };
            let Some(m) = cat.get(&pm.typ) else { continue };
            for c in &m.channels {
                if let Some(r) = row(*from, &c.name) {
                    let addr = address(b.id, *to, m, c);
                    if let Some(s) = w.session.as_mut() {
                        s.plc_set_text(r, "txt", &addr);
                        n += 1;
                    }
                }
            }
        }
        // removed: unlink boxes, delete card and rows
        for pm in removed {
            drawable = true;
            let Some(card) = pm.sym else { continue };
            let rows: Vec<kxmodel::PlacementId> = d.rows.iter().filter(|((st, sl, _), _)| *st == b.id && *sl == pm.slot).map(|(_, r)| *r).collect();
            let Some(s) = w.session.as_mut() else { continue };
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
    if !drawable {
        return Err("Brücken, Einstellungen, Gerät und Signal stehen nicht im Schema; dort nur Datenpunkt und Beschreibung.".into());
    }
    sync_slot_refs(w);
    Ok(n)
}

/// Extends the selection by the channel rows of selected card bodies (`MMod_D`) on the same page: they move with the card,
/// as in the user's schematic (there as locked groups). A row alone stays selectable on its own.
pub fn with_rows(w: &Workspace, page: i64, mut sel: Vec<kxmodel::ElementId>) -> Vec<kxmodel::ElementId> {
    let Some(s) = w.session.as_ref() else { return sel };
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
fn sym_group(s: &mut kxewf::session::Session, sym: kxmodel::PlacementId) -> Option<(i64, Vec<kxmodel::ElementId>)> {
    let (pg, _) = s.locate(sym)?;
    let d = s.model(pg)?;
    let g = d.group_by_placement(sym)?;
    Some((pg, g.members.clone()))
}

/// Insertion point of symbol `sym` on its page.
fn sym_pt(s: &mut kxewf::session::Session, sym: kxmodel::PlacementId) -> Option<(i64, [f64; 2])> {
    let (pg, _) = s.locate(sym)?;
    s.model(pg)?.group_by_placement(sym).map(|g| (pg, g.at))
}

/// Places card references (`SPV001`, part symbol of the card) into the slots of the drawn CPUs of the new library:
/// one per plugged card, in the field of its slot; a reference in the wrong place (moved) or without a card
/// (removed) is dropped. Part of the running change. Returns the number of placed and removed references.
pub fn sync_slot_refs(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return 0 };
    let Some(s) = w.session.as_mut() else { return 0 };
    // wanted: card → (page, point)
    let mut want: std::collections::BTreeMap<kxmodel::PlacementId, (i64, [f64; 2])> = std::collections::BTreeMap::new();
    // all slot fields: a reference in there without a card is left over (card deleted)
    let mut cells: Vec<(i64, [f64; 2])> = Vec::new();
    let devs = s.devices();
    for st in &d.proj.stations {
        // units with slots: CPU, then the holders; one field per slot in the unit's picture
        let l = layout(&cat, st);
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
    let Some(path) = w.book.find(ps::SLOT_REF).map(|e| e.path.clone()) else { return n };
    let Some(file) = w.book.symbol(&path) else { return n };
    let Some(s) = w.session.as_mut() else { return n };
    for (card, (pg, at)) in want {
        if placed.contains(&card) {
            continue;
        }
        let Some(range) = s.place_symbol(pg, &file, at, None) else { continue };
        let Some(rf) = s.model(pg).and_then(|d| d.placement_of(range.iter().copied())) else { continue };
        if s.link_sub(rf, card, None).is_ok() {
            n += 1;
        }
    }
    n
}

/// Supply of the card as in the user's schematic: below the card the rails L+ and M across the page (break points
/// at both ends), one wire down per group: "+" to L+, "−" to M, "L" (inputs) to "−". Other terminals
/// (COM, GND, Uin) stay open. Returns the number of wires.
fn supply(w: &mut Workspace, page: i64, card: kxmodel::PlacementId, m: &ModuleType, frame: [f64; 4]) -> usize {
    let label = |id: &str| m.terminals.iter().find(|t| t.id == id).map(|t| t.label.trim().to_string()).unwrap_or_default();
    let pins: Vec<(String, [f64; 2])> = {
        let Some(s) = w.session.as_mut() else { return 0 };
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
    let breaks = w.break_symbols();
    let Some(s) = w.session.as_mut() else { return 0 };
    let st = kxewf::session::default_line_style();
    for (name, y) in [("L+", y_plus), ("M", y_minus)] {
        s.add_line(page, [x0, y], [x1, y], &st);
        if let Some((sp, sn)) = &breaks {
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
