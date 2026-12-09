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

mod follow;
mod link;
mod pages;
mod plug;

pub use follow::*;
pub use link::*;
pub use pages::*;
pub use plug::*;

// Adapters for the open project: without a session there is nothing drawn.

fn drawn(w: &Workspace) -> Vec<Drawn> {
    w.doc.session.as_ref().map(pdr::drawn).unwrap_or_default()
}

fn parts(w: &Workspace, page: i64, sym: kxmodel::PlacementId) -> (HashMap<Field, ElementId>, Vec<ElementId>) {
    w.doc.session.as_ref().map(|s| pdr::parts(s, page, sym)).unwrap_or_default()
}

fn already(w: &Workspace, st: &Station, b: &PlcBind, skip: Option<kxmodel::PlacementId>) -> Option<String> {
    pdr::already(w.doc.session.as_ref()?, st, b, skip)
}

pub(crate) fn loose(w: &Workspace) -> Vec<LooseBox> {
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    w.doc.session.as_ref().map(|s| pdr::loose(s, &plc_catalog(), &proj, &symbol_types())).unwrap_or_default()
}

/// On the click into the page: a CPU becomes a new PLC, an E-Line module a station of its own, a card goes into the
/// first fitting slot of the planned PLC. Returns the binding for the new symbol.
fn do_plug(w: &mut Workspace, p: &Plug) -> Result<PlcBind, String> {
    let cat = plc_catalog();
    if !crate::plant::io::ensure_kp(w) {
        return Err("Keine Projektdatei.".into());
    }
    w.doc.mark_side();
    let mut proj = w.doc.kp.as_ref().expect("ensure_kp").plc.clone();
    let m = cat.get(&p.typ).ok_or_else(|| format!("{} ist im Katalog nicht bekannt.", p.typ))?.clone();
    if m.kind == kxplc::ModuleKind::Cpu {
        let id = proj.next_id();
        proj.stations.push(Station { id, tag: proj.next_tag(), family: m.family.clone(), head: m.typ.clone(), ..Default::default() });
        w.doc.kp.as_mut().expect("ensure_kp").plc = proj;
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
    w.doc.kp.as_mut().expect("ensure_kp").plc = proj;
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
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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
    if w.doc.is_open() {
        let _ = ensure_symbols(w);
    }
}

/// Creates or renews the library "Firma SPS" and reloads the symbols if needed.
pub(crate) fn ensure_symbols(w: &mut Workspace) -> Result<(), String> {
    let cat = plc_catalog();
    let (_, written) = ps::ensure_library(&crate::base::settings::company_dir(), &cat).map_err(|e| format!("SPS-Symbole konnten nicht angelegt werden: {e}"))?;
    if written || w.doc.book.find(ps::TILE_ONE).is_none() {
        w.doc.reload_libraries(&crate::base::symbols::library_paths());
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
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if let Err(e) = ensure_symbols(w) {
        return out(w, false, e, vec![]);
    }
    let cat = plc_catalog();
    let proj = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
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

/// Sets a text only if it differs. Returns whether something changed.
fn put(w: &mut Workspace, page: i64, i: Option<ElementId>, t: &str) -> bool {
    let changed = w.doc.session.as_mut().is_some_and(|s| pf::put(s, page, i, t));
    if changed {
        w.doc.touch(page);
    }
    changed
}
