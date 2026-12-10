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
use crate::workspace::Workspace;
use kxplant::plc::ewf::{self as ew, address};
use kxplant::plc::native::Derived;
use kxplant::plc::view::{ChannelChoice, PlcSelection};
use kxplc::layout::layout;
use kxplc::{Catalog, Channel, ModuleKind, ModuleType};
use kxsdk::library::plc as ps;

/// Whether `sym` is a box (`LAbb_*`).
pub fn is_box(w: &Workspace, sym: kxmodel::PlacementId) -> bool {
    w.doc.session.as_ref().and_then(|s| s.devices().placement(sym).map(super::plcdraw::native_box)).unwrap_or(false)
}

/// Channel row of a card overview (`lMod_*`).
fn is_row(p: &kxmodel::PlacementInfo) -> bool {
    p.role == kxmodel::Role::LinkedPart && p.class == kxmodel::Class::PlcModule
}

/// Selected box or channel row: (page, symbol). Also channel rows in locked groups.
fn selected(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let s = w.doc.session.as_ref()?;
    let m = s.model(w.view.sel_page())?;
    let sym = m.group_of(*w.view.selection().first()?)?.placement?;
    let devs = s.devices();
    let p = devs.placement(sym)?;
    (super::plcdraw::native_box(p) || is_row(p)).then_some((w.view.sel_page(), sym))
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
    if !w.doc.is_open() {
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
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.doc.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| format!("SPS AS{station} Steckplatz {slot} {}", m.typ));
    let form = match get(&args, &["formular", "vorlage"]).map(str::to_string).filter(|f| !f.is_empty()).or_else(|| crate::plant::pages::forms().first().map(|f| f.path.clone())) {
        Some(f) => f,
        None => return out(w, false, "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).", vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.doc.mark_side();
    let Some(h) = w.doc.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, _, fh] = h.frame;
    // card body on the left (tag and type are left of it), rows from top to bottom
    let at = [fx + 160.0, fy + fh - 80.0];
    fn load(w: &mut Workspace, id: &str) -> Option<std::rc::Rc<kxewf::library::SymbolFile>> {
        let path = w.doc.book.find(id)?.path.clone();
        w.doc.book.symbol(&path)
    }
    let Some(file) = load(w, &card_id) else { return out(w, false, format!("Symbol {card_id} nicht gefunden."), vec![num]) };
    let Some(range) = w.doc.session.as_mut().and_then(|s| kxsdk::ops::place(s, num, &file, at, None).ok()) else { return out(w, false, "Karte konnte nicht gesetzt werden.", vec![num]) };
    let card = w.doc.session.as_ref().and_then(|s| s.model(num)).and_then(|d| d.placement_of(range.iter().copied()));
    let Some(card) = card else { return out(w, false, "Karte ohne Symbolnummer (kein Projekt?).", vec![num]) };
    let tag = w.doc.session.as_ref().and_then(|s| s.devices().device_of(card).map(|d| d.tag.clone())).unwrap_or_default();
    if let Some(s) = w.doc.session.as_mut() {
        s.plc_setup_card(card, &m.typ);
    }
    let mut rows = 0;
    let mut chans: Vec<&Channel> = m.channels.iter().collect();
    chans.sort_by_key(|c| c.index);
    for (k, c) in chans.iter().enumerate() {
        let ans = ps::row_terminals(&m, c);
        let Ok(file) = kxewf::library::SymbolFile::parse(&kxewf::symwrite::symbol_bytes(&ps::row_symbol(ans.len()))) else { continue };
        let pt = [at[0] + 40.0, at[1] - ps::ROW_H * k as f64];
        let bmk = (!tag.is_empty()).then_some(tag.as_str());
        let Some(r) = w.doc.session.as_mut().and_then(|s| kxsdk::ops::place(s, num, &file, pt, bmk).ok()) else { continue };
        let row = w.doc.session.as_ref().and_then(|s| s.model(num)).and_then(|d| d.placement_of(r.iter().copied()));
        if let (Some(row), Some(s)) = (row, w.doc.session.as_mut()) {
            s.plc_setup_row(row, card, k as u16, &address(station, slot, &m, c), &ans);
            rows += 1;
        }
    }
    supply(w, num, card, &m, h.frame);
    sync_slot_refs(w);
    w.doc.touch_all();
    w.view.set_page(num);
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
    let devs = w.doc.session.as_ref()?.devices();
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
        let mine = w.doc.session.as_ref().and_then(|s| s.devices().placement(bx)?.master) == Some(row);
        if mine {
            return out(w, true, format!("{channel} ist schon mit dieser Box verknüpft."), vec![]);
        }
        return out(w, false, format!("{channel} ist schon gezeichnet (/{at}). Dort lösen oder die Box dort verwenden."), vec![]);
    }
    let devs = w.doc.session.as_ref().map(|s| s.devices()).unwrap_or_default();
    let want = devs.placement(row).map(|r| r.pins.len()).unwrap_or(1);
    let sign = devs.placement(bx).map(|r| r.symbol.clone()).unwrap_or_default();
    let target = ps::box_for(want);
    let swap_to = (sign.trim() != target && (ps::BOXES.contains(&sign.trim()) || ps::OLD_UP.iter().any(|(o, _)| *o == sign.trim()))).then_some(target);
    // own texts of the box (e.g. "Betrieb" from a template) survive the swap
    let own: Vec<(&str, String)> =
        devs.placement(bx).map(|p| p.texts.iter().filter(|(n, _)| (1..=3).contains(n)).map(|(n, v)| (["tx1", "tx2", "tx3"][*n as usize - 1], v.clone())).collect()).unwrap_or_default();
    w.doc.checkpoint();
    w.doc.mark_side();
    let mut bx = bx;
    if let Some(id) = swap_to {
        match swap_box(w, bx, id) {
            Ok(n) => bx = n,
            Err(e) => {
                w.rollback();
                return out(w, false, format!("Box konnte nicht getauscht werden: {e}"), vec![]);
            }
        }
        if let Some(s) = w.doc.session.as_mut() {
            for (k, v) in &own {
                s.plc_set_text(bx, k, v);
            }
        }
    }
    let res = w.doc.session.as_mut().map(|s| s.plc_link(bx, row)).unwrap_or(Err("Kein Schema.".into()));
    if let Err(e) = res {
        w.rollback();
        return out(w, false, e, vec![]);
    }
    w.doc.touch_all();
    w.follow_reset();
    let tag = d.proj.station(station).and_then(|st| st.modules.iter().find(|m| m.slot == slot)).map(|m| m.tag.clone()).unwrap_or_default();
    out(w, true, format!("Box verknüpft: {tag} {channel}."), vec![])
}

/// Swaps the box `bx` for the library box `id`, keeping the side it hangs on (a box mirrored below the wires stays
/// mirrored) and its wires. Returns the new box.
pub(crate) fn swap_box(w: &mut Workspace, bx: kxmodel::PlacementId, id: &str) -> Result<kxmodel::PlacementId, String> {
    let path = w.doc.book.find(id).map(|e| e.path.clone()).ok_or_else(|| format!("Symbol {id} fehlt in den Bibliotheken."))?;
    let file = w.doc.book.symbol(&path).ok_or_else(|| format!("Symbol {id} ist defekt."))?;
    let s = w.doc.session.as_mut().ok_or("Kein Schema.")?;
    let (page, _) = s.locate(bx).ok_or("Box nicht gefunden.")?;
    let m = s.model(page).ok_or("Blatt nicht geladen.")?;
    let before = ew::box_side(&m, bx).unwrap_or(1.0);
    let elem = m.devices.iter().find(|d| d.placement == Some(bx)).map(|d| d.symbol).ok_or("Box nicht gefunden.")?;
    let range = s.swap_symbol(page, elem, &file)?;
    let m = s.model(page).ok_or("Blatt nicht geladen.")?;
    let new = m.placement_of(range.iter().copied()).ok_or("Box ohne Symbolnummer.")?;
    if ew::box_side(&m, new).unwrap_or(1.0) != before {
        let ids = m.devices.iter().find(|d| d.placement == Some(new)).map(|d| vec![d.symbol]).unwrap_or_default();
        kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::Turn { sheet, ids, turn: kxmodel::edit::Turn::MirrorY }).map_err(|e| e.to_string())?;
    }
    w.doc.touch(page);
    Ok(new)
}

/// Boxes of an earlier library with the terminals at the top become the I/O box, mirrored: same look, same wires,
/// same link. Returns how many.
pub(crate) fn convert_old_boxes(w: &mut Workspace) -> usize {
    let old: Vec<(kxmodel::PlacementId, &str, Option<kxmodel::PlacementId>)> = w
        .doc
        .session
        .as_ref()
        .map(|s| s.devices().placements().iter().filter_map(|p| ps::OLD_UP.iter().find(|(o, _)| *o == p.symbol.trim()).map(|(_, to)| (p.id, *to, p.master))).collect())
        .unwrap_or_default();
    let mut n = 0;
    for (bx, to, row) in old {
        let file = w.doc.book.find(to).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
        let (Some(file), Some(s)) = (file, w.doc.session.as_mut()) else { continue };
        let Some((page, _)) = s.locate(bx) else { continue };
        let Some(elem) = s.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == Some(bx)).map(|d| d.symbol)) else { continue };
        let Ok(range) = s.swap_symbol(page, elem, &file) else { continue };
        let Some((elem, new)) = s.model(page).and_then(|m| m.devices.iter().find(|d| range.contains(&d.symbol)).map(|d| (d.symbol, d.placement))) else { continue };
        if kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::Turn { sheet, ids: vec![elem], turn: kxmodel::edit::Turn::MirrorY }).is_ok() {
            n += 1;
        }
        // the swap starts a fresh box: the link to its channel row is made again
        if let (Some(new), Some(row)) = (new, row) {
            let _ = s.plc_link(new, row);
        }
        w.doc.touch(page);
    }
    n
}

/// `plc.unlink` for a box or channel row: unlink both sides.
pub fn unlink(w: &mut Workspace) -> CommandOut {
    let Some((_, sym)) = selected(w) else { return out(w, false, "Erst eine SPS-Box oder Kanalzeile wählen.", vec![]) };
    w.doc.checkpoint();
    w.doc.mark_side();
    let n = w.doc.session.as_mut().map(|s| s.plc_unlink(sym)).unwrap_or(0);
    if n == 0 {
        w.doc.drop_checkpoint();
        return out(w, false, "Nicht verknüpft.", vec![]);
    }
    w.doc.touch_all();
    w.follow_reset();
    out(w, true, "Kanal gelöst.", vec![])
}

// ------------------------------------------------------------------ Data → drawing

/// Writes a change of the PLC data into the drawing (`kxplant::plc::ewf::apply`), then the card references.
pub fn apply(w: &mut Workspace, cat: &Catalog, d: &Derived, after: &kxplc::PlcProject) -> Result<usize, String> {
    let Some(s) = w.doc.session.as_mut() else { return Err("Kein Schema geöffnet.".into()) };
    let n = ew::apply(s, cat, d, after)?;
    sync_slot_refs(w);
    Ok(n)
}

/// Extends the selection by the channel rows of selected card bodies (`kxplant::plc::ewf::with_rows`).
pub fn with_rows(w: &Workspace, page: i64, sel: Vec<kxmodel::ElementId>) -> Vec<kxmodel::ElementId> {
    match w.doc.session.as_ref() {
        Some(s) => ew::with_rows(s, page, sel),
        None => sel,
    }
}

/// Places the card references into the slots of the drawn CPUs (`kxplant::plc::ewf::sync_slot_refs`).
pub fn sync_slot_refs(w: &mut Workspace) -> usize {
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return 0 };
    let file = w.doc.book.find(ps::SLOT_REF).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
    let Some(s) = w.doc.session.as_mut() else { return 0 };
    ew::sync_slot_refs(s, &cat, &d, file.as_deref())
}

/// Supply of the card below it (`kxplant::plc::ewf::card_supply`). Returns the number of wires.
fn supply(w: &mut Workspace, page: i64, card: kxmodel::PlacementId, m: &ModuleType, frame: [f64; 4]) -> usize {
    let breaks = w.doc.break_symbols();
    let Some(s) = w.doc.session.as_mut() else { return 0 };
    ew::card_supply(s, page, card, m, frame, breaks.as_ref().map(|(a, b)| (&**a, &**b)))
}
