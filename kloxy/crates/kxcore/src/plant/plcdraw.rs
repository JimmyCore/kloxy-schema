//! PLC in the schematic, shown like distributed devices after IEC 61082-1:
//!
//! - **Station** (`SPC…`): main representation of the CPU with one row per slot. Each row points to the
//!   card overview of the plugged card ("-A1.3 PCD3.W340  /31.2").
//! - **Card overview** (`SPU…`): main representation of a card with all terminals. One contact slot per channel whose
//!   text is the place where the channel is drawn ("/12.3").
//! - **Channel box** (`SPK…`): secondary representation of a channel where the field device is connected. Same
//!   tag as the card (with plant and place of the card, IEC 81346): the box goes into the slot of its channel,
//!   takes the terminal numbers from there and shows the place of the overview.
//!
//! The drawing rules: PLC and card are bound to their symbol (`Station::sym`, `Placed::sym`), their
//! tag comes from the page (also by path), their type from the symbol (swapping in the schematic). A deleted
//! symbol takes its card along; a new one (placed, pasted, undone) is adopted ([`follow_drawing`] after
//! every change, [`on_open`] on opening). A card plugs itself only into the single fitting PLC; a PLC never
//! comes about without its symbol. Channel boxes hang on their card through the contact slot of the card overview.
//!
//! The link is in the schematic itself (tags, contact slots, fields): EWF compatible. [`sync`] updates
//! all PLC symbols to the PLC data (after every hardware change, by hand with `plc.refresh`).

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::plc::{plc_catalog, slot_arg, station_id};
use crate::workspace::Workspace;
use kxmodel::{ElementId, Field};
use kxplant::plc::drawn::{self as pdr, already_msg, full_tag, home, plain_tag, takes, Drawn, LooseBox};
use kxplant::plc::follow as pf;
use kxplant::plc::plug::{plan_plug, plug, plug_auto, symbol_for, PlcBind, Plug};
use kxplant::plc::view::{self as pv, PlcSelection};
use kxplc::layout::layout;
use kxplc::{Catalog, ModuleType, PlcProject, Station};
use kxsdk::library::plc::{self as ps, PlcRole};
use std::collections::HashMap;

// Adapters for the open project: without a session there is nothing drawn.

fn drawn(w: &Workspace) -> Vec<Drawn> {
    w.session.as_ref().map(pdr::drawn).unwrap_or_default()
}

fn parts(w: &Workspace, page: i64, sym: kxmodel::PlacementId) -> (HashMap<Field, ElementId>, Vec<ElementId>) {
    w.session.as_ref().map(|s| pdr::parts(s, page, sym)).unwrap_or_default()
}

fn already(w: &Workspace, st: &Station, b: &PlcBind, skip: Option<kxmodel::PlacementId>) -> Option<String> {
    pdr::already(w.session.as_ref()?, st, b, skip)
}

pub(crate) fn loose(w: &Workspace) -> Vec<LooseBox> {
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    w.session.as_ref().map(|s| pdr::loose(s, &plc_catalog(), &proj, &symbol_types())).unwrap_or_default()
}

/// On the click into the page: a CPU becomes a new PLC, an E-Line module a station of its own, a card goes into the
/// first fitting slot of the planned PLC. Returns the binding for the new symbol.
fn do_plug(w: &mut Workspace, p: &Plug) -> Result<PlcBind, String> {
    let cat = plc_catalog();
    if !crate::plant::io::ensure_kp(w) {
        return Err("Keine Projektdatei.".into());
    }
    w.mark_side();
    let mut proj = w.kp.as_ref().expect("ensure_kp").plc.clone();
    let m = cat.get(&p.typ).ok_or_else(|| format!("{} ist im Katalog nicht bekannt.", p.typ))?.clone();
    if m.kind == kxplc::ModuleKind::Cpu {
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: proj.next_tag(), family: m.family.clone(), head: m.typ.clone(), ..Default::default() });
        w.kp.as_mut().expect("ensure_kp").plc = proj;
        crate::plant::io::save_kp(w)?;
        return Ok(PlcBind { station: id, slot: None, channel: None, plug: None });
    }
    let (station, slot) = if m.kind == kxplc::ModuleKind::Rio {
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: proj.next_tag(), family: m.family.clone(), head: m.typ.clone(), ..Default::default() });
        (id, 0)
    } else {
        let id = p.station.filter(|id| proj.station(*id).is_some()).ok_or_else(|| format!("Keine passende SPS für {}.", m.typ))?;
        (id, plug_auto(&cat, &mut proj, id, &m.typ)?.0)
    };
    w.kp.as_mut().expect("ensure_kp").plc = proj;
    crate::plant::io::save_kp(w)?;
    Ok(PlcBind { station, slot: Some(slot), channel: None, plug: None })
}

/// `plc.card`: CPU or card from the catalog on the pointer (`typ=PCD3.E110`, optionally `station=-A1`). Only the
/// click into the page creates the PLC or plugs the card; Esc leaves nothing behind. Without a fitting PLC an error.
pub fn card(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if super::plcnatdraw::is_native(w) {
        return super::plcnatdraw::card_or_cpu(w, arg);
    }
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let Some(typ) = get(&args, &["typ", "modul", "karte"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string) else {
        return out(w, false, "Karte angeben (typ=PCD3.E110).", vec![]);
    };
    let Some(m) = cat.get(&typ).cloned() else { return out(w, false, format!("{typ} ist im Katalog nicht bekannt."), vec![]) };
    let want = match get(&args, &["station"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(_) => match station_id(&proj, &args) {
            Ok(id) => Some(id),
            Err(e) => return out(w, false, e, vec![]),
        },
        None => None,
    };
    // where the card goes (a CPU becomes a PLC itself): check now, plug only on the click into the page,
    // Esc leaves nothing behind
    let (target, note) = if m.kind == kxplc::ModuleKind::Cpu {
        (None, format!("SPS {} {}", proj.next_tag(), m.typ))
    } else {
        match plan_plug(&cat, &proj, &m.typ, want) {
            Ok(x) => x,
            Err(e) => return out(w, false, e, vec![]),
        }
    };
    let Some(sym) = ps::overview_id(&crate::base::settings::company_dir(), &m.typ) else { return out(w, false, format!("Für {} gibt es kein Symbol.", m.typ), vec![]) };
    let mut o = crate::commands::exec_arg(w, "tool.place", Some(&sym));
    if o.ok {
        w.tool.plc_bind = Some(PlcBind { station: target.unwrap_or(0), slot: None, channel: None, plug: Some(Plug { typ: m.typ.clone(), station: target }) });
        o.message = format!("{note}: Klick ins Blatt setzt sie.");
    }
    o
}

/// On opening a project (app): bring the library "Firma SPS" up to date. Errors stay silent (the
/// PLC commands report them then).
pub fn ensure_symbols_now(w: &mut Workspace) {
    if w.is_open() {
        let _ = ensure_symbols(w);
    }
}

/// Creates or renews the library "Firma SPS" and reloads the symbols if needed.
pub(crate) fn ensure_symbols(w: &mut Workspace) -> Result<(), String> {
    let cat = plc_catalog();
    let (_, written) = ps::ensure_library(&crate::base::settings::company_dir(), &cat).map_err(|e| format!("SPS-Symbole konnten nicht angelegt werden: {e}"))?;
    if written || w.book.find(ps::TILE_ONE).is_none() {
        w.reload_libraries(&crate::base::symbols::library_paths());
    }
    Ok(())
}

fn bind_args(proj: &PlcProject, cat: &Catalog, args: &[(String, String)]) -> Result<PlcBind, String> {
    let id = station_id(proj, args)?;
    let st = proj.station(id).expect("station_id prüft");
    let slot = slot_arg(args, &["steckplatz", "slot"])?;
    let channel = get(args, &["kanal", "channel"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if channel.is_some() && slot.is_none() {
        return Err("Zum Kanal den Steckplatz angeben (steckplatz=2).".into());
    }
    let channel = match (&channel, slot) {
        (Some(c), Some(s)) => {
            let m = kxplc::assign::module_type(cat, st, &layout(cat, st), s).ok_or_else(|| format!("In Steckplatz {s} steckt kein Modul."))?;
            Some(m.channel(c).map(|c| c.name.clone()).ok_or_else(|| format!("{} hat keinen Kanal {c}.", m.typ))?)
        }
        _ => None,
    };
    Ok(PlcBind { station: id, slot, channel, plug: None })
}

/// `plc.place`: hang a symbol on the pointer: `station=-A1` the station, with `steckplatz=2` the card overview, with
/// `kanal=E3` the channel box. The click places it; [`apply_bind`] fills in tag, terminals, texts and references.
pub fn place(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let r = bind_args(&proj, &cat, &args).and_then(|b| {
        let st = proj.station(b.station).expect("bind_args prüft");
        if let Some(l) = already(w, st, &b, None) {
            return Err(already_msg(st, &b, &l));
        }
        symbol_for(&crate::base::settings::company_dir(), &cat, st, &b).map(|(sym, what)| (sym, what, b))
    });
    match r {
        Err(e) => out(w, false, e, vec![]),
        Ok((sym, what, bind)) => {
            let mut o = crate::commands::exec_arg(w, "tool.place", Some(&sym));
            if o.ok {
                w.tool.plc_bind = Some(bind);
                o.message = format!("{what} am Zeiger: Klick ins Blatt setzt es, Esc bricht ab.");
            }
            o
        }
    }
}

// ------------------------------------------------------------------ Reading: what is in the schematic

/// Sets a text only if it differs. Returns whether something changed.
fn put(w: &mut Workspace, page: i64, i: Option<ElementId>, t: &str) -> bool {
    let changed = w.session.as_mut().is_some_and(|s| pf::put(s, page, i, t));
    if changed {
        w.touch(page);
    }
    changed
}

// ------------------------------------------------------------------ Texts from the data

// ------------------------------------------------------------------ Following up

/// Module type per symbol id of the company library (read once per pass).
fn symbol_types() -> HashMap<String, String> {
    ps::symbol_types(&crate::base::settings::company_dir())
}

/// After every change in the schematic (place, paste, delete, move, undo; in the step of the change): the
/// PLC data follows the drawing. Deleted symbols take their card along, new PLC and card symbols are
/// adopted, tags (by path) and channel boxes follow. Returns the number of changes.
pub(crate) fn follow_drawing(w: &mut Workspace) -> usize {
    let has_data = w.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty());
    if !has_data && drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return 0;
    }
    follow_with(w, false)
}

fn follow_with(w: &mut Workspace, strict: bool) -> usize {
    let mut n = drop_deleted(w, strict) + bind_identity(w);
    n += adopt(w).len();
    n + boxes_follow_cards(w)
}

/// On opening (without undo): library up to date, then as after a change. Data whose symbol is not (or no longer)
/// in the schematic (the drawing was not saved) is dropped; unbound data gets bound.
pub fn on_open(w: &mut Workspace) {
    if !w.is_open() {
        return;
    }
    let _ = ensure_symbols(w);
    let any = w.kp.as_ref().is_some_and(|k| !k.plc.stations.is_empty()) || drawn(w).iter().any(|d| d.role != PlcRole::Channel);
    if any && follow_with(w, true) > 0 {
        w.touch_all();
    }
}

/// New PLC data into the sidecar (part of the current undo step).
fn set_plc(w: &mut Workspace, proj: PlcProject) {
    w.mark_side();
    if let Some(kp) = w.kp.as_mut() {
        kp.plc = proj;
    }
    let _ = crate::plant::io::save_kp(w);
}

/// Cards and PLCs whose symbol is gone are dropped (`kxplant::plc::follow::drop_deleted`).
fn drop_deleted(w: &mut Workspace, strict: bool) -> usize {
    let (Some(s), Some(kp)) = (w.session.as_ref(), w.kp.as_ref()) else { return 0 };
    let Some(proj) = pf::drop_deleted(s, &kp.plc, &plc_catalog(), &symbol_types(), strict) else { return 0 };
    set_plc(w, proj);
    1
}

/// Stations and cards stay bound to their symbol (`kxplant::plc::follow::bind_identity`). Returns the number of changes.
fn bind_identity(w: &mut Workspace) -> usize {
    let (Some(s), Some(kp)) = (w.session.as_ref(), w.kp.as_ref()) else { return 0 };
    let Some((proj, unfix)) = pf::bind_identity(s, &kp.plc, &kp.fixed_tags, &plc_catalog(), &symbol_types()) else { return 0 };
    if let Some(kp) = w.kp.as_mut() {
        kp.fixed_tags.retain(|f| !unfix.contains(f));
    }
    set_plc(w, proj);
    1
}

/// After saving: if it renumbered the symbols (after deleting), stations and cards point to
/// their symbol again. The project file is written too.
pub(crate) fn follow_renumbering(w: &mut Workspace) {
    let Some(map) = w.session.as_mut().and_then(|s| s.sym_renumbered.take()) else { return };
    let Some(kp) = w.kp.as_mut() else { return };
    if pf::renumber(&mut kp.plc, &map) {
        let _ = crate::plant::io::save_kp(w);
    }
}

/// Channel boxes follow their card through the contact slot (`kxplant::plc::follow::boxes_follow_cards`).
fn boxes_follow_cards(w: &mut Workspace) -> usize {
    let Some(proj) = w.kp.as_ref().map(|k| k.plc.clone()) else { return 0 };
    let Some(s) = w.session.as_mut() else { return 0 };
    let pages = pf::boxes_follow_cards(s, &proj, &plc_catalog());
    for p in &pages {
        w.touch(*p);
    }
    pages.len()
}

/// Updates all PLC symbols to the PLC data: first the bindings and the boxes, then the texts, slots and rows
/// (`kxplant::plc::follow::sync`). Returns the number of changes. Without an undo step of its own (runs in the
/// caller's step).
pub fn sync(w: &mut Workspace) -> usize {
    let mut n = bind_identity(w);
    n += boxes_follow_cards(w);
    let Some(proj) = w.kp.as_ref().map(|k| k.plc.clone()) else { return n };
    let Some(s) = w.session.as_mut() else { return n };
    let (m, all) = pf::sync(s, &proj, &plc_catalog());
    if all {
        w.touch_all();
    }
    n + m
}

/// After placing a PLC symbol: tag (with plant and place where the station is drawn), then
/// [`sync`] for texts, slot and references. Returns the message.
pub(crate) fn apply_bind(w: &mut Workspace, page: i64, range: &[ElementId], b: &PlcBind) -> String {
    let cat = plc_catalog();
    // placing a card: plug it only now (Esc before leaves the data untouched)
    let plugged;
    let b = match &b.plug {
        Some(p) => match do_plug(w, p) {
            Ok(x) => {
                plugged = x;
                &plugged
            }
            Err(e) => return format!("Karte nicht gesteckt: {e}"),
        },
        None => b,
    };
    let Some(st) = w.kp.as_ref().and_then(|k| k.plc.station(b.station)).cloned() else { return "Station gibt es nicht mehr.".into() };
    let l = layout(&cat, &st);
    let Some(sym) = w.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.placement_of(range.iter().copied())) else {
        return String::new();
    };
    let all = drawn(w);
    let slots: Vec<String> = l.slots.iter().map(|s| plain_tag(&st.module_tag(s.slot))).collect();
    let (txt, what) = match b.slot {
        None => (plain_tag(&st.tag), format!("Station {}", st.tag)),
        Some(s) => (
            plain_tag(&st.module_tag(s)),
            match &b.channel {
                Some(c) => format!("{} {c}", st.module_tag(s)),
                None => format!("Kartenübersicht {}", st.module_tag(s)),
            },
        ),
    };
    let (f, _) = parts(w, page, sym);
    let tag = match home(&all.iter().filter(|d| d.sym != sym).cloned().collect::<Vec<_>>(), &st, &slots) {
        Some((anl, ort)) => full_tag(&anl, &ort, &txt),
        None => format!("-{txt}"),
    };
    put(w, page, f.get(&Field::Tag).copied(), &tag);
    if let Some(ch) = &b.channel {
        put(w, page, f.get(&Field::Desc).copied(), ch);
    }
    // bind station and card to their symbol (the tag may change afterwards, the data follows)
    if b.channel.is_none() {
        w.mark_side();
        if let Some(stm) = w.kp.as_mut().and_then(|k| k.plc.station_mut(b.station)) {
            match b.slot {
                None => stm.sym = Some(sym),
                Some(_) if l.rio => stm.sym = Some(sym),
                Some(s) => {
                    if let Some(p) = stm.module_at_mut(s) {
                        p.sym = Some(sym);
                    }
                }
            }
        }
        let _ = crate::plant::io::save_kp(w);
    }
    sync(w);
    let linked = match b.slot {
        Some(_) if b.channel.is_some() => {
            if drawn(w).iter().any(|d| d.role == PlcRole::Card && d.txt == txt) {
                ", mit der Kartenübersicht verknüpft"
            } else {
                ", Kartenübersicht noch nicht gezeichnet"
            }
        }
        _ => "",
    };
    w.touch(page);
    format!("{what} gesetzt{linked}.")
}

/// `plc.refresh`: update all PLC symbols to the PLC data (one undo step).
pub fn refresh(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    // schematic with card pages: channel rows and boxes with an old text on the page show the `Sym` record again
    if let Some(d) = super::plc::derived(w, &plc_catalog()) {
        w.checkpoint();
        let refs = super::plcnatdraw::sync_slot_refs(w);
        if d.mismatches.is_empty() && refs == 0 {
            w.drop_checkpoint();
            return out(w, true, "SPS aktuell.", vec![]);
        }
        let n: usize = w.session.as_mut().map(|s| d.mismatches.iter().map(|m| s.plc_show_sym_texts(m.sym)).sum()).unwrap_or(0);
        w.touch_all();
        // Only displays brought up to the data: what becomes visible (e.g. a double data point that an
        // old page text hid) is a finding, not a result of a change. The channel text repair must not
        // renumber it.
        w.follow_reset();
        let msg = match (n, refs) {
            (n, 0) => format!("{n} Texte nachgeführt."),
            (0, r) => format!("{r} Kartenverweise nachgeführt."),
            (n, r) => format!("{n} Texte und {r} Kartenverweise nachgeführt."),
        };
        return out(w, true, msg, vec![]);
    }
    w.checkpoint();
    w.mark_side();
    let mut took = adopt(w);
    // a PLC without symbol, cards and assignment: nothing is lost, it only confuses
    if let Some(kp) = w.kp.as_mut() {
        let empty: Vec<String> =
            kp.plc.stations.iter().filter(|s| s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()).map(|s| format!("{} {} entfernt", s.tag, s.head)).collect();
        if !empty.is_empty() {
            kp.plc.stations.retain(|s| !(s.sym.is_none() && s.modules.is_empty() && s.uses.is_empty() && s.holders.is_empty()));
            let _ = crate::plant::io::save_kp(w);
            took.extend(empty);
        }
    }
    let n = sync(w) + took.len();
    // say what does not work: cards without a PLC
    let open: Vec<String> = loose(w).into_iter().filter(|b| b.card).map(|b| format!("{} {}: {}", b.tag, b.typ, b.why)).collect();
    let open = if open.is_empty() { String::new() } else { format!(" Nicht gesteckt: {}.", open.join(", ")) };
    if n == 0 {
        w.drop_checkpoint();
        return out(w, true, format!("SPS-Symbole sind aktuell.{open}"), vec![]);
    }
    let mut msg = format!("SPS-Symbole nachgeführt ({n} Änderungen).{open}");
    if !took.is_empty() {
        msg = format!("{}. {msg}", took.join(", "));
    }
    out(w, true, msg, vec![])
}

/// After placing a PLC symbol from the library: adopt and update. A message if something was adopted.
pub(crate) fn adopt_placed(w: &mut Workspace) -> Option<String> {
    let took = adopt(w);
    if took.is_empty() {
        return None;
    }
    sync(w);
    Some(format!("{} gesetzt.", took.join(", ")))
}

/// Loads principle pages (by title or choice) so that [`on_principle`] sees them. Loads each only once.
pub fn load_principle(w: &mut Workspace) {
    let Some(s) = w.session.as_mut() else { return };
    let want: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| s.doc(*n).is_none() && s.is_principle_sheet(*n)).collect();
    for n in want {
        let _ = s.ensure_loaded(n);
    }
}

/// `plc.select`: select a channel box (`sym=…`) and jump to it.
pub fn select(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let Some(sym) = get(&args, &["sym"]).and_then(|s| s.parse::<kxmodel::PlacementId>().ok()) else { return out(w, false, "sym fehlt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let _ = w.session.as_mut().map(|s| s.ensure_loaded(d.page));
    let Some(m) = w.session.as_ref().and_then(|s| s.model(d.page)) else { return out(w, false, "Symbol nicht gefunden.", vec![]) };
    let sel: Vec<ElementId> = match m.placement(sym) {
        Some(dev) => dev.members.clone(),
        None => m.texts_of(sym).map(|t| t.id).collect(),
    };
    if sel.is_empty() {
        return out(w, false, "Symbol nicht gefunden.", vec![]);
    }
    let items = w.page_items(d.page);
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for it in items.iter().filter(|it| it.obj.is_some_and(|o| sel.contains(&o))) {
        if let kxewf::draw::Prim::Path { pts, .. } = &it.prim {
            for p in pts {
                bb = [bb[0].min(p[0]), bb[1].min(p[1]), bb[2].max(p[0]), bb[3].max(p[1])];
            }
        }
    }
    w.select_ids(d.page, sel.clone());
    let focus = (bb[0] < bb[2]).then(|| [(bb[0] + bb[2]) / 2.0, (bb[1] + bb[3]) / 2.0]);
    w.goto = Some(crate::draw::xlink::Goto { page: d.page, selection: sel, focus, flash: focus.map(|_| bb), scroll: true, ..Default::default() });
    out(w, true, format!("/{}", d.lage), vec![])
}

/// Adopts drawn PLC and card symbols without data (`kxplant::plc::follow::adopt`) and writes their tags. Returns the
/// adopted ones. Without an undo step of its own.
pub(crate) fn adopt(w: &mut Workspace) -> Vec<String> {
    if drawn(w).iter().all(|d| d.role == PlcRole::Channel) {
        return Vec::new();
    }
    if w.kp.is_none() && !crate::plant::io::ensure_kp(w) {
        return Vec::new();
    }
    bind_identity(w);
    let (Some(s), Some(kp)) = (w.session.as_ref(), w.kp.as_ref()) else { return Vec::new() };
    let a = pf::adopt(s, &kp.plc, &plc_catalog(), &symbol_types());
    if a.took.is_empty() {
        return a.took;
    }
    set_plc(w, a.proj);
    for (page, sym, tag) in a.retag {
        let _ = w.session.as_mut().map(|s| s.ensure_loaded(page));
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get(&Field::Tag).copied(), &tag);
    }
    a.took
}

// ------------------------------------------------------------------ Right click: plug card, unlink box

/// A PLC the selected card would go into: slot (with module holder), else why not.
pub(crate) struct PlugTarget {
    pub station: u32,
    pub label: String,
    pub slot: Option<u16>,
    pub holder: Option<String>,
    pub why: &'static str,
}

/// Type of the card of a card symbol.
fn card_type(w: &Workspace, sym: kxmodel::PlacementId) -> Option<ModuleType> {
    let sign = w.session.as_ref()?.devices().placement(sym)?.symbol.clone();
    let t = symbol_types().get(&sign).cloned()?;
    plc_catalog().get(&t).cloned()
}

pub(crate) fn plug_targets(w: &Workspace, sym: kxmodel::PlacementId) -> Vec<PlugTarget> {
    let cat = plc_catalog();
    let Some(m) = card_type(w, sym) else { return vec![] };
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    proj.stations
        .iter()
        .filter(|st| !layout(&cat, st).rio)
        .map(|st| {
            let label = format!("{} {}", st.tag, st.head);
            if !takes(st, &m) {
                return PlugTarget { station: st.id, label, slot: None, holder: None, why: "passt nicht" };
            }
            let mut p = proj.clone();
            match plug_auto(&cat, &mut p, st.id, &m.typ) {
                Ok((slot, holder)) => PlugTarget { station: st.id, label, slot: Some(slot), holder, why: "" },
                Err(_) => PlugTarget { station: st.id, label, slot: None, holder: None, why: "voll" },
            }
        })
        .collect()
}

/// Free slots a plugged card can move to.
pub(crate) fn free_slots(w: &Workspace, station: u32, slot: u16) -> Vec<u16> {
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let Some(st) = proj.station(station) else { return vec![] };
    let Some(typ) = st.module_at(slot).map(|p| p.typ.clone()) else { return vec![] };
    layout(&cat, st)
        .slots
        .iter()
        .map(|s| s.slot)
        .filter(|s| *s != slot && st.module_at(*s).is_none())
        .filter(|s| {
            let mut p = proj.clone();
            p.station_mut(station).expect("Station da").modules.retain(|x| x.slot != slot);
            plug(&cat, &mut p, station, &typ, Some(*s), "", false).is_ok()
        })
        .collect()
}

/// `plc.plug`: plug the selected card overview into a PLC (`station=…`, optionally `steckplatz=…`). The symbol
/// stays the card; its tag rules.
pub fn plug_selected(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let cat = plc_catalog();
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(d) = drawn(w).into_iter().find(|d| d.sym == sym && d.role == PlcRole::Card) else { return out(w, false, "Keine Karte gewählt.", vec![]) };
    let Some(m) = card_type(w, sym) else { return out(w, false, "Kartentyp unbekannt.", vec![]) };
    let mut proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    // already plugged (other PLC): take it out, settings and assignment move along
    let mut moved: Option<(kxplc::project::Placed, Vec<kxplc::project::ChannelUse>)> = None;
    for st in proj.stations.iter_mut() {
        if let Some(i) = st.modules.iter().position(|p| p.sym == Some(sym)) {
            let p = st.modules.remove(i);
            let uses: Vec<_> = st.uses.iter().filter(|u| u.slot == p.slot).cloned().collect();
            st.uses.retain(|u| u.slot != p.slot);
            moved = Some((p, uses));
        }
    }
    let id = match station_id(&proj, &args) {
        Ok(id) => id,
        Err(e) => return out(w, false, e, vec![]),
    };
    let slot = match slot_arg(&args, &["steckplatz", "slot"]) {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !proj.station(id).is_some_and(|st| takes(st, &m)) {
        return out(w, false, format!("{} passt nicht in diese SPS.", m.typ), vec![]);
    }
    let r = match slot {
        Some(s) => plug(&cat, &mut proj, id, &m.typ, Some(s), "", false).map(|(s, _)| s),
        None => plug_auto(&cat, &mut proj, id, &m.typ).map(|(s, _)| s),
    };
    let slot = match r {
        Ok(s) => s,
        Err(e) => return out(w, false, e, vec![]),
    };
    if !crate::plant::io::ensure_kp(w) {
        return out(w, false, "Keine Projektdatei.", vec![]);
    }
    w.checkpoint();
    w.mark_side();
    let st = proj.station_mut(id).expect("eben gesteckt");
    if let Some(p) = st.module_at_mut(slot) {
        p.sym = Some(sym);
        if !d.txt.is_empty() {
            p.tag = format!("-{}", d.txt);
        }
        if let Some((old, _)) = &moved {
            p.config = old.config.clone();
            p.settings = old.settings.clone();
        }
    }
    if let Some((_, uses)) = moved {
        st.uses.extend(uses.into_iter().map(|mut u| {
            u.slot = slot;
            u
        }));
    }
    let tag = st.module_tag(slot);
    let stag = st.tag.clone();
    w.kp.as_mut().expect("ensure_kp").plc = proj;
    let _ = crate::plant::io::save_kp(w);
    if d.txt.is_empty() {
        let (f, _) = parts(w, page, sym);
        put(w, page, f.get(&Field::Tag).copied(), &full_tag(&d.anl, &d.ort, &plain_tag(&tag)));
    }
    sync(w);
    crate::plant::io::invalidate(w);
    out(w, true, format!("{tag} {} in {stag} Steckplatz {slot}.", m.typ), vec![page])
}

/// `plc.unlink`: unlink the selected channel box from its channel (tag, channel and texts empty).
pub fn unlink_selected(w: &mut Workspace, _arg: Option<&str>) -> CommandOut {
    if super::plcnatdraw::is_native(w) && w.session.as_ref().is_some() {
        let o = super::plcnatdraw::unlink(w);
        if o.ok || super::plcnatdraw::selected_box(w).is_some() {
            return o;
        }
    }
    let Some((page, sym)) = selected_sym(w) else { return out(w, false, "Keine Kanal-Box gewählt.", vec![]) };
    if !drawn(w).iter().any(|d| d.sym == sym && d.role == PlcRole::Channel) {
        return out(w, false, "Keine Kanal-Box gewählt.", vec![]);
    }
    w.checkpoint();
    let (f, _) = parts(w, page, sym);
    let mut n = 0;
    for k in [Field::Desc, Field::Text(1), Field::Text(2), Field::Text(3), Field::Text(4), Field::Tag] {
        n += put(w, page, f.get(&k).copied(), "") as usize;
    }
    if n == 0 {
        w.drop_checkpoint();
        return out(w, true, "Die Box hat keinen Kanal.", vec![]);
    }
    if let Some(s) = w.session.as_mut() {
        let _ = s.refresh_contact_mirror();
    }
    w.touch_all();
    out(w, true, "Kanal gelöst.", vec![page])
}

// ------------------------------------------------------------------ Linking and selection

fn selected_sym(w: &Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    let m = w.session.as_ref()?.model(w.sel_page)?;
    let sym = m.device_of(*w.selection.first()?)?.placement?;
    Some((w.sel_page, sym))
}

/// Box of an EWF channel row (`LAbb_*`): linked representation of a reference or channel.
pub(crate) fn native_box(p: &kxmodel::PlacementInfo) -> bool {
    p.role == kxmodel::Role::Linked && matches!(p.class, kxmodel::Class::PlcChannel | kxmodel::Class::Break)
}

/// Double click: if a channel box is under the pointer it is selected and `true` returned (the UI
/// then opens the channel choice).
pub(crate) fn pick_box_at(w: &mut Workspace, ev: &crate::draw::tools::InputEv) -> bool {
    let items = w.page_items(ev.page);
    let found = {
        let Some(s) = w.session.as_ref() else { return false };
        let Some(m) = s.model(ev.page) else { return false };
        let devs = s.devices();
        // on a line or text of the box, else anywhere in its frame (one clicks into the middle)
        let inside = || {
            items.iter().find_map(|it| match (&it.prim, it.obj) {
                (kxewf::draw::Prim::Path { pts, closed: true, .. }, Some(o)) if pts.len() >= 3 => {
                    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
                    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
                    let on = (x0..=x1).contains(&ev.x) && (y0..=y1).contains(&ev.y);
                    let plc = m
                        .device_of(o)
                        .filter(|d| d.symbol == o)
                        .and_then(|d| d.placement)
                        .and_then(|sym| devs.placement(sym))
                        .is_some_and(|p| (ps::role_of(&p.symbol) == Some(PlcRole::Channel) && ps::is_plc_symbol(&p.symbol)) || native_box(p));
                    (on && plc).then_some(o)
                }
                _ => None,
            })
        };
        let as_box = |o: ElementId| {
            let d = m.device_of(o)?;
            let p = devs.placement(d.placement?)?;
            let sign = p.symbol.as_str();
            let native = native_box(p);
            ((ps::is_plc_symbol(sign) && ps::role_of(sign) == Some(PlcRole::Channel)) || native).then(|| d.members.clone())
        };
        crate::base::geometry::hit(&items, [ev.x, ev.y], ev.tol * 1.5, |o| m.has(o)).and_then(as_box).or_else(|| inside().and_then(as_box))
    };
    match found {
        Some(ids) => {
            w.select_ids(ev.page, ids);
            true
        }
        None => false,
    }
}

/// The selected PLC symbol: a channel row box of the EWF representation or a drawn PLC symbol.
pub fn selection(w: &Workspace) -> Option<PlcSelection> {
    if super::plcnatdraw::selected_box(w).is_some() {
        return super::plcnatdraw::selection(w);
    }
    let (page, sym) = selected_sym(w)?;
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    pv::symbol_selection(w.session.as_ref()?, &plc_catalog(), &proj, page, sym)
}

/// `plc.link`: link the selected PLC symbol with station, card or channel (`station=-A1;steckplatz=0;kanal=E3`).
/// If the shape of the box does not fit the channel (two pins needed, relay), it is swapped.
pub fn link(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if super::plcnatdraw::selected_box(w).is_some() {
        return super::plcnatdraw::link(w, arg);
    }
    let Some(sel) = selection(w) else { return out(w, false, "Erst ein SPS-Symbol im Blatt wählen (Kanal-Box, Kartenübersicht oder Station).", vec![]) };
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let b = match bind_args(&proj, &cat, &args) {
        Ok(b) => b,
        Err(e) => return out(w, false, e, vec![]),
    };
    let want = matches!((sel.role.as_str(), &b.slot, &b.channel), ("kanal", Some(_), Some(_)) | ("karte", Some(_), None) | ("station", None, None));
    if !want {
        return out(
            w,
            false,
            match sel.role.as_str() {
                "kanal" => "Eine Kanal-Box braucht Steckplatz und Kanal.",
                "karte" => "Eine Kartenübersicht braucht den Steckplatz (ohne Kanal).",
                _ => "Ein Stationssymbol braucht nur die Station.",
            },
            vec![],
        );
    }
    let st = proj.station(b.station).expect("bind_args prüft").clone();
    if let Some(l) = already(w, &st, &b, selected_sym(w).map(|x| x.1)) {
        return out(w, false, already_msg(&st, &b, &l), vec![]);
    }
    let (sym_id, _) = match symbol_for(&crate::base::settings::company_dir(), &cat, &st, &b) {
        Ok(x) => x,
        Err(e) => return out(w, false, e, vec![]),
    };
    let sign = selected_sym(w).and_then(|(_, s)| Some(w.session.as_ref()?.devices().placement(s)?.symbol.clone())).unwrap_or_default();
    // the direction must fit (DI box only on inputs, DO box only on outputs); the shape is swapped
    if let (Some(slot), Some(c)) = (b.slot, &b.channel) {
        let kind = kxplc::assign::module_type(&cat, &st, &layout(&cat, &st), slot).and_then(|m| m.channel(c)).map(|ch| ch.kind);
        if let Some(k) = kind {
            if !ps::box_fits(sign.trim(), k) {
                let name = w.book.find(sign.trim()).map(|e| e.name.clone()).unwrap_or_else(|| sign.trim().to_string());
                return out(w, false, format!("{name}-Box passt nicht auf {c} ({}).", k.code()), vec![]);
            }
        }
    }
    w.checkpoint();
    w.mark_side();
    // wrong shape (or another card): swap the symbol, the location stays
    if sign.trim() != sym_id {
        let o = crate::draw::insert::swap(w, Some(&sym_id));
        if !o.ok {
            w.rollback();
            return out(w, false, format!("Symbol konnte nicht getauscht werden: {}", o.message), vec![]);
        }
        // the swap is a step of its own: fold it into this one (one undo step for linking)
        w.fold_last_step();
    }
    let Some((page, sym)) = selected_sym(w) else {
        w.rollback();
        return out(w, false, "Auswahl ist verloren gegangen.", vec![]);
    };
    let range = w.session.as_ref().and_then(|s| s.model(page)).and_then(|m| m.placement(sym).map(|d| d.members.clone()));
    let Some(range) = range else {
        w.rollback();
        return out(w, false, "Symbol nicht gefunden.", vec![]);
    };
    let msg = apply_bind(w, page, &range, &b);
    out(w, true, msg.replace(" gesetzt", " verknüpft"), vec![page])
}

// ------------------------------------------------------------------ Pages

fn form_arg(w: &Workspace, args: &[(String, String)]) -> Result<String, String> {
    get(args, &["formular", "vorlage"])
        .map(str::to_string)
        .filter(|f| !f.is_empty())
        .or_else(|| w.forms().first().map(|f| f.path.clone()))
        .ok_or_else(|| "Kein Formular gefunden (Ordner „Formulare“ neben den Symbolbibliotheken).".to_string())
}

/// Places symbols (id, point, binding) on the page. Returns the count.
fn put_symbols(w: &mut Workspace, num: i64, jobs: Vec<(String, [f64; 2], PlcBind)>) -> usize {
    let mut placed = 0;
    for (sym, at, b) in jobs {
        let Some(info) = w.book.find(&sym) else { continue };
        let Some(file) = w.book.symbol(&info.path) else { continue };
        let range = w.session.as_mut().and_then(|s| s.place_symbol(num, &file, at, None));
        if let Some(r) = range {
            apply_bind(w, num, &r, &b);
            placed += 1;
        }
    }
    placed
}

/// `plc.sheet`: new page for a card (`station=-A1;steckplatz=2`): the card overview on the left, all
/// channels as boxes on the right with room for terminals and field devices above. `art=station`: hardware overview of the station
/// (station symbol and all card overviews). `blatt=31;titel=…;formular=…` optional.
pub fn sheet(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // schematic in EWF representation (or a card with type asked for): card page with channel rows
    let whole = get(&args, &["art"]).is_some_and(|a| a.trim().eq_ignore_ascii_case("station"));
    if !whole && (super::plcnatdraw::is_native(w) || get(&args, &["typ"]).is_some()) {
        return super::plcnatdraw::card_sheet(w, arg);
    }
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let id = match station_id(&proj, &args) {
        Ok(i) => i,
        Err(e) => return out(w, false, e, vec![]),
    };
    let st = proj.station(id).expect("station_id prüft").clone();
    let l = layout(&cat, &st);
    let whole = get(&args, &["art"]).is_some_and(|a| a.trim().eq_ignore_ascii_case("station"));
    let slot = match slot_arg(&args, &["steckplatz", "slot"]) {
        Ok(s) => s.unwrap_or(0),
        Err(e) => return out(w, false, e, vec![]),
    };
    let m = if whole { None } else { kxplc::assign::module_type(&cat, &st, &l, slot).cloned() };
    if !whole {
        match &m {
            None => return out(w, false, format!("In Steckplatz {slot} steckt kein Modul."), vec![]),
            Some(m) if m.channels.is_empty() => return out(w, false, format!("{} hat keine Kanäle (Kommunikations- oder Speichermodul): Kartenübersicht mit „Setzen“ einzeln setzen.", m.typ), vec![]),
            _ => {}
        }
    }
    let num = get(&args, &["blatt", "nummer"]).and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or_else(|| w.next_page_num());
    let title = get(&args, &["titel"]).map(str::to_string).unwrap_or_else(|| match &m {
        Some(m) => format!("SPS-Karte {} {}", st.module_tag(slot), m.typ),
        None => format!("SPS-Station {} {}", st.tag, st.head),
    });
    let form = match form_arg(w, &args) {
        Ok(f) => f,
        Err(e) => return out(w, false, e, vec![]),
    };
    if let Err(e) = w.page_new(num, &title, &form) {
        return out(w, false, e, vec![]);
    }
    w.mark_side();
    let Some(h) = w.session.as_ref().and_then(|s| s.doc(num)).map(|d| d.header()) else { return out(w, false, "Blatt nicht geladen.", vec![]) };
    let [fx, fy, fw, fh] = h.frame;
    let (left, top) = (fx + 40.0, fy + fh - 60.0);
    let dir = crate::base::settings::company_dir();
    let mut jobs: Vec<(String, [f64; 2], PlcBind)> = Vec::new();
    match &m {
        Some(m) => {
            let card = PlcBind { station: id, slot: Some(slot), channel: None, plug: None };
            // overview on the left; if it is already elsewhere (hardware overview), the boxes start on the left
            let here = already(w, &st, &card, None).is_none();
            if let (true, Some(ov)) = (here, ps::overview_id(&dir, &m.typ)) {
                jobs.push((ov, [left, top], card));
            }
            // boxes right of the overview, 220 pt above for terminals and field device
            let (x0, step_x, step_y) = (if here { left + 540.0 } else { left + 40.0 }, 140.0, 340.0);
            let per_row = (((fx + fw - 40.0) - x0 - 120.0) / step_x).floor().max(0.0) as usize + 1;
            for (k, ch) in m.channels.iter().enumerate() {
                let (sym, _) = ps::tile_for(m, ch);
                let at = [x0 + step_x * (k % per_row) as f64, top - 220.0 - step_y * (k / per_row) as f64];
                jobs.push((sym.to_string(), at, PlcBind { station: id, slot: Some(slot), channel: Some(ch.name.clone()), plug: None }));
            }
        }
        None => {
            if let Some(cpu) = ps::overview_id(&dir, &st.head) {
                jobs.push((cpu, [left, top], PlcBind { station: id, slot: None, channel: None, plug: None }));
            }
            // card overviews in slot order to the right, in columns from top to bottom
            let (mut x, mut y) = (left + 400.0, top);
            for s in &l.slots {
                let Some(mt) = kxplc::assign::module_type(&cat, &st, &l, s.slot) else { continue };
                let Some(ov) = ps::overview_id(&dir, &mt.typ) else { continue };
                let hgt = 58.0 + 20.0 * mt.terminals.len().max(1) as f64 + 18.0;
                if y - hgt < fy + 120.0 && y < top {
                    x += 520.0;
                    y = top;
                }
                if x + 480.0 > fx + fw {
                    break;
                }
                jobs.push((ov, [x, y], PlcBind { station: id, slot: Some(s.slot), channel: None, plug: None }));
                y -= hgt + 40.0;
            }
        }
    }
    let before = jobs.len();
    let jobs: Vec<_> = jobs.into_iter().filter(|(_, _, b)| already(w, &st, b, None).is_none()).collect();
    let skipped = before - jobs.len();
    let placed = put_symbols(w, num, jobs);
    w.touch(num);
    w.view_page = num;
    let note = match skipped {
        0 => String::new(),
        1 => " 1 Symbol war schon gezeichnet und ist verknüpft.".to_string(),
        n => format!(" {n} Symbole waren schon gezeichnet und sind verknüpft."),
    };
    let mut o = out(w, true, format!("Blatt {num} „{title}“ mit {placed} SPS-Symbolen erstellt.{note}"), vec![num]);
    o.changed = vec![num];
    o
}

// ------------------------------------------------------------------ Screen hints

/// Grey hints in empty fields of the PLC symbols of a page (screen only).
pub fn hints(s: &kxewf::session::Session, page: i64) -> Vec<kxewf::draw::Item> {
    let (Some(d), Some(m)) = (s.doc(page), s.model(page)) else { return vec![] };
    let roles: HashMap<kxmodel::PlacementId, PlcRole> = s.devices().on_page(page).filter_map(|p| Some((p.id, ps::role_of(&p.symbol)?))).collect();
    if roles.is_empty() {
        return vec![];
    }
    let mut out = Vec::new();
    for t in m.dev_texts().filter(|t| t.text.trim().is_empty()) {
        let Some(role) = t.placement.and_then(|x| roles.get(&x)) else { continue };
        let Some(label) = ps::hint(*role, &t.field) else { continue };
        if let Some(prim) = d.obj(t.id).and_then(|o| kxewf::draw::hint_prim(o, label)) {
            out.push(kxewf::draw::Item { prim, obj: Some(t.id) });
        }
    }
    out.sort_by_key(|it| it.obj);
    out
}
