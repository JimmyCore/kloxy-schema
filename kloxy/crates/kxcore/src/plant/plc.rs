//! PLC hardware as commands: create stations, plug modules, assign channels, set jumpers,
//! assign automatically. Data and checks come from `kxplc`; here they are only read, compared and saved in the sidecar
//! (`KProject::plc`).
//!
//! Principle: wrong assignments are **rejected**, not reported later (data point AO on an AI channel, Pt1000 on
//! 0–10 V, double use, analogue module on base address 240 …). `trotzdem=ja` allows a rejected change; it
//! then shows as a finding. Every command is one undo step (the sidecar part belongs to the step).
//!
//! Parameters come as `key=value;…` (see each function). `station=` takes the number or the tag.

use crate::base::args::{get, parse_args, yes};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxmodel::Field;
use kxplant::plc::native::{derive, Derived};
use kxplant::plc::plug::{plug, station_errors, PLUG_CHECKS};
use kxplant::plc::view::{self as pv, ModuleSummary, PlcOverview};
use kxplc::check::Severity;
use kxplc::layout::layout;
use kxplc::{auto_assign, check_use, AutoOptions, Catalog, ChannelUse, Demand, IoClass, ModuleKind, ModuleType, PlcProject, Signal, Station};
use std::collections::BTreeMap;

/// PLC data derived from the drawing of the open project.
pub(crate) fn derived(w: &Workspace, cat: &Catalog) -> Option<Derived> {
    derive(w.doc.session.as_ref()?, cat)
}

// ------------------------------------------------------------------ Catalog

/// Folder of the company's own module data: `<company>/SPS`.
pub fn company_plc_dir() -> std::path::PathBuf {
    crate::base::settings::company_dir().join("SPS")
}

/// Shipped manufacturer data plus the company's own (the same order number replaces).
pub fn plc_catalog() -> Catalog {
    Catalog::with_company(&company_plc_dir()).0
}

/// Search in the module catalog. `family` limits to what fits into a station of that family.
pub fn catalog_search(query: &str, family_id: Option<&str>, kind: Option<&str>, class: Option<&str>, signal: Option<&str>, with_old: bool) -> Vec<ModuleSummary> {
    pv::search(&plc_catalog(), query, family_id, kind, class, signal, with_old)
}

/// A model with all data (terminals, channels, settings, rules, source).
pub fn module_detail(typ: &str) -> Option<ModuleType> {
    plc_catalog().get(typ).cloned()
}

/// Data points of the plant model that need a channel, with the signal from the product catalog.
pub fn demands(w: &Workspace) -> Vec<Demand> {
    let Some(kp) = w.doc.kp.as_ref() else { return Vec::new() };
    if kp.plant.aggregates.is_empty() {
        return Vec::new();
    }
    let (_, cat) = crate::plant::principle::open_catalog(None);
    pv::demands(&kp.plant, &cat)
}

/// Everything for the "Steuerung" tab of the open project.
pub fn overview(w: &Workspace) -> PlcOverview {
    let plc = w.doc.kp.as_ref().map(|k| k.plc.clone()).unwrap_or_default();
    let types = kxsdk::library::plc::symbol_types(&crate::base::settings::company_dir());
    pv::overview(w.doc.session.as_ref(), &plc, &demands(w), &plc_catalog(), &types, selection(w))
}

// ------------------------------------------------------------------ Changes

/// I/O assignment of a schematic with card pages: data point and function text are in the channel row (`sTx1`, `sTx3`);
/// the box follows (`Session::set_object_text`). One undo step.
fn assign_native(w: &mut Workspace, d: &Derived, args: &[(String, String)]) -> CommandOut {
    let plan = (|| -> Result<(kxmodel::PlacementId, Field, String, String), String> {
        let id = station_id(&d.proj, args)?;
        let slot = slot_arg(args, &["steckplatz", "slot", "platz"])?.unwrap_or(0);
        let channel = get(args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_ascii_uppercase();
        let feld = get(args, &["feld", "field"]).map(|s| s.trim().to_lowercase()).ok_or("Feld angeben (feld=dp, text).")?;
        let wert = get(args, &["wert", "value"]).unwrap_or("").trim().to_string();
        let field = match feld.as_str() {
            "dp" | "datenpunkt" => Field::Text(1),
            "text" | "funktionstext" => Field::Text(3),
            _ => return Err("Gerät und Signal stehen in diesem Schema nicht an der Kanalzeile.".into()),
        };
        let row = *d.rows.get(&(id, slot, channel.clone())).ok_or_else(|| format!("{channel} hat keine Kanalzeile im Schema."))?;
        let tag = d.proj.station(id).map(|s| s.module_tag(slot)).unwrap_or_default();
        Ok((row, field, wert, format!("{tag} {channel}")))
    })();
    let (row, field, wert, what) = match plan {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    let found = w.doc.session.as_mut().and_then(|s| {
        let (pg, _) = s.locate(row)?;
        let m = s.model(pg)?;
        // the channel row is usually in a locked group
        let t = m.dev_texts().chain(m.locked_devices.iter().flat_map(|d| &d.texts)).filter(|t| t.placement == Some(row) && t.field == field).min_by_key(|t| (m.pos_of(t.id), t.id))?;
        Some((pg, t.id))
    });
    let Some((pg, i)) = found else { return out(w, false, "Die Kanalzeile hat dieses Feld nicht.", vec![]) };
    w.doc.checkpoint();
    if let Some(s) = w.doc.session.as_mut() {
        if let Err(e) = crate::base::edits::set_text(s, pg, i, &wert) {
            w.doc.drop_checkpoint();
            return out(w, false, e.to_string(), vec![]);
        }
    }
    w.doc.touch_all();
    out(w, true, format!("{what}: {}", if wert.is_empty() { "geleert".to_string() } else { wert }), vec![])
}

/// A step on the PLC hardware: undo point with sidecar, `f` on a copy, on success take it over and
/// save. Errors leave everything as it was.
fn edit(w: &mut Workspace, f: impl FnOnce(&Catalog, &mut PlcProject) -> Result<String, String>) -> CommandOut {
    if !w.doc.is_open() || w.doc.ensure_kp().is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let cat = plc_catalog();
    // schematic with card pages in EWF representation: the drawing rules, the data model is only derived
    if let Some(d) = derived(w, &cat) {
        let mut proj = d.proj.clone();
        return match f(&cat, &mut proj) {
            Err(e) => out(w, false, e, vec![]),
            Ok(msg) if proj == d.proj => out(w, true, msg, vec![]),
            Ok(msg) => {
                w.doc.checkpoint();
                w.doc.mark_side();
                match super::plcnatdraw::apply(w, &cat, &d, &proj) {
                    Ok(_) => {
                        w.doc.touch_all();
                        w.follow_reset();
                        invalidate(w);
                        out(w, true, msg, vec![])
                    }
                    Err(e) => {
                        w.rollback();
                        out(w, false, e, vec![])
                    }
                }
            }
        };
    }
    let before = w.doc.kp.as_ref().expect("ensure_kp: Projektdatei vorhanden").plc.clone();
    let mut proj = before.clone();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) => {
            if proj == before {
                return out(w, true, msg, vec![]);
            }
            w.doc.checkpoint();
            w.doc.mark_side();
            w.doc.kp.as_mut().expect("ensure_kp: Projektdatei vorhanden").plc = proj;
            let mut msg = msg;
            if let Err(e) = save_kp(w) {
                msg = format!("{msg} {e}");
            }
            // drawn PLC symbols follow the data (texts, addresses, references)
            let n = super::plcdraw::sync(w);
            if n > 0 {
                msg = format!("{msg} Schema nachgeführt.");
            }
            invalidate(w);
            out(w, true, msg, vec![])
        }
    }
}

pub(crate) fn station_id(proj: &PlcProject, args: &[(String, String)]) -> Result<u32, String> {
    let s = get(args, &["station", "steuerung", "as"]).map(str::trim).filter(|s| !s.is_empty());
    match s {
        None if proj.stations.len() == 1 => Ok(proj.stations[0].id),
        None => Err("Station angeben (station=-A1).".into()),
        Some(s) => {
            if let Ok(id) = s.parse::<u32>() {
                if proj.station(id).is_some() {
                    return Ok(id);
                }
            }
            proj.station_by_tag(s).map(|st| st.id).ok_or_else(|| format!("Station {s} gibt es nicht."))
        }
    }
}

pub(crate) fn slot_arg(args: &[(String, String)], keys: &[&str]) -> Result<Option<u16>, String> {
    match get(args, keys).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => s.parse::<u16>().map(Some).map_err(|_| format!("Steckplatz „{s}“ ist keine Zahl.")),
    }
}

fn forced(args: &[(String, String)]) -> bool {
    get(args, &["trotzdem", "erzwingen"]).is_some_and(yes)
}

/// `plc.station`: `aktion=neu|aendern|loeschen`. New: `familie=saia.pcd3;kopf=PCD3.M5540;kennzeichen=-A1;name=…;traeger=PCD3.C100,PCD3.C200;bus=11`.
/// Change: `station=-A1` and the fields to change (empty `traeger=` removes all holders).
pub fn station(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("neu").to_lowercase();
    // schematic with card pages: a new station is its CPU in the schematic
    if matches!(action.as_str(), "neu" | "anlegen") && super::plcnatdraw::is_native(w) {
        let typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).unwrap_or("").to_string();
        return super::plcnatdraw::card_or_cpu(w, Some(&format!("typ={typ}")));
    }
    edit(w, |cat, proj| match action.as_str() {
        "neu" | "anlegen" => {
            let head_typ = get(&args, &["kopf", "cpu", "typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Kopfgerät angeben (kopf=PCD3.M5540 oder ein E-Line-Modul).")?;
            let head = cat.get(head_typ).ok_or_else(|| format!("{head_typ} ist im Katalog nicht bekannt."))?;
            if !matches!(head.kind, ModuleKind::Cpu | ModuleKind::Rio) {
                return Err(format!("{} ist keine CPU und kein E-Line-Modul.", head.typ));
            }
            let fam = get(&args, &["familie", "family"]).map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&head.family).to_string();
            if fam != head.family {
                return Err(format!("{} gehört zur Familie {}, nicht {fam}.", head.typ, head.family));
            }
            let tag = get(&args, &["kennzeichen", "tag", "bmk"]).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).unwrap_or_else(|| proj.next_tag());
            if proj.station_by_tag(&tag).is_some() {
                return Err(format!("Kennzeichen {tag} hat schon eine Station."));
            }
            let holders = list(get(&args, &["traeger", "träger", "holders"]));
            let bus_addr = match get(&args, &["bus", "adresse", "busadresse"]).map(str::trim).filter(|s| !s.is_empty()) {
                Some(s) => Some(s.parse::<u16>().map_err(|_| format!("Busadresse „{s}“ ist keine Zahl."))?),
                None => None,
            };
            let id = proj.next_id();
            proj.stations.push(Station {
                id,
                tag: tag.clone(),
                name: get(&args, &["name", "bezeichnung"]).unwrap_or("").to_string(),
                family: fam,
                head: head.typ.clone(),
                holders,
                bus_addr,
                ..Default::default()
            });
            let errs = station_errors(cat, proj, id, &["PLC001", "PLC004", "PLC005", "PLC022", "PLC023"]);
            if !errs.is_empty() && !forced(&args) {
                return Err(format!("Station nicht angelegt: {}", errs.join(" ")));
            }
            let st = proj.station(id).expect("eben angelegt");
            let l = layout(cat, st);
            Ok(if l.rio { format!("Station {tag} ({}) angelegt.", head.typ) } else { format!("Station {tag} ({}) angelegt, {} Steckplätze.", head.typ, l.slot_count()) })
        }
        "aendern" | "ändern" => {
            let id = station_id(proj, &args)?;
            let st = proj.station_mut(id).expect("station_id prüft");
            if let Some(t) = get(&args, &["kennzeichen", "tag", "bmk"]).map(str::trim).filter(|s| !s.is_empty()) {
                st.tag = t.to_string();
            }
            if let Some(n) = get(&args, &["name", "bezeichnung"]) {
                st.name = n.to_string();
            }
            if let Some(h) = get(&args, &["kopf", "cpu"]).map(str::trim).filter(|s| !s.is_empty()) {
                st.head = cat.get(h).map(|m| m.typ.clone()).ok_or_else(|| format!("{h} ist im Katalog nicht bekannt."))?;
            }
            if let Some(t) = get(&args, &["traeger", "träger", "holders"]) {
                st.holders = list(Some(t));
            }
            if let Some(b) = get(&args, &["bus", "adresse", "busadresse"]) {
                st.bus_addr = if b.trim().is_empty() { None } else { Some(b.trim().parse::<u16>().map_err(|_| format!("Busadresse „{b}“ ist keine Zahl."))?) };
            }
            let tag = st.tag.clone();
            let errs = station_errors(cat, proj, id, &["PLC001", "PLC002", "PLC004", "PLC005", "PLC006", "PLC022", "PLC023"]);
            if !errs.is_empty() && !forced(&args) {
                return Err(format!("Nicht geändert: {}", errs.join(" ")));
            }
            Ok(format!("Station {tag} geändert."))
        }
        "loeschen" | "löschen" | "entfernen" => {
            let id = station_id(proj, &args)?;
            let i = proj.stations.iter().position(|s| s.id == id).expect("station_id prüft");
            let st = proj.stations.remove(i);
            Ok(format!("Station {} gelöscht ({} Module, {} Zuordnungen).", st.tag, st.modules.len(), st.uses.len()))
        }
        other => Err(format!("Aktion „{other}“ unbekannt (neu, aendern, loeschen).")),
    })
}

fn list(v: Option<&str>) -> Vec<String> {
    v.unwrap_or("").split([',', ' ']).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

/// `plc.module`: `aktion=stecken|entfernen|umstecken|tauschen;station=-A1;steckplatz=2;typ=PCD3.W340;nach=5;kennzeichen=-A1.2`.
/// Plugging without a slot takes the first free one.
pub fn module(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("stecken").to_lowercase();
    // schematic with card pages: plugging a card means drawing its card page
    if action == "stecken" && super::plcnatdraw::is_native(w) {
        return super::plcnatdraw::card_sheet(w, arg);
    }
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        if l.rio {
            return Err("E-Line-Module haben keine Steckplätze: die Kanäle gehören dem Modul selbst.".into());
        }
        let slot = slot_arg(&args, &["steckplatz", "slot", "platz"])?;
        let checks = PLUG_CHECKS;
        match action.as_str() {
            "stecken" | "neu" => {
                let typ = get(&args, &["typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Modul angeben (typ=PCD3.W340).")?;
                plug(cat, proj, id, typ, slot, get(&args, &["kennzeichen", "tag"]).unwrap_or(""), forced(&args)).map(|(_, msg)| msg)
            }
            "entfernen" | "loeschen" | "löschen" => {
                let slot = slot.ok_or("Steckplatz angeben.")?;
                let st = proj.station_mut(id).expect("station_id prüft");
                let i = st.modules.iter().position(|p| p.slot == slot).ok_or_else(|| format!("Steckplatz {slot} ist leer."))?;
                let p = st.modules.remove(i);
                let n = st.uses.len();
                st.uses.retain(|u| u.slot != slot);
                let gone = n - st.uses.len();
                Ok(if gone > 0 { format!("{} aus Steckplatz {slot} entfernt, {gone} Zuordnung(en) gelöst.", p.typ) } else { format!("{} aus Steckplatz {slot} entfernt.", p.typ) })
            }
            "umstecken" | "verschieben" => {
                let from = slot.ok_or("Steckplatz angeben.")?;
                let to = slot_arg(&args, &["nach", "ziel"])?.ok_or("Ziel angeben (nach=5).")?;
                let st = proj.station_mut(id).expect("station_id prüft");
                if st.module_at(to).is_some() {
                    return Err(format!("Steckplatz {to} ist belegt."));
                }
                let p = st.module_at_mut(from).ok_or_else(|| format!("Steckplatz {from} ist leer."))?;
                p.slot = to;
                let typ = p.typ.clone();
                for u in st.uses.iter_mut().filter(|u| u.slot == from) {
                    u.slot = to;
                }
                st.modules.sort_by_key(|p| p.slot);
                let errs = station_errors(cat, proj, id, &checks);
                if !errs.is_empty() && !forced(&args) {
                    return Err(format!("Nicht umgesteckt: {}", errs.join(" ")));
                }
                Ok(format!("{typ} von Steckplatz {from} nach {to} umgesteckt, Adressen folgen."))
            }
            "tauschen" => {
                let slot = slot.ok_or("Steckplatz angeben.")?;
                let typ = get(&args, &["typ", "modul"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Neues Modul angeben (typ=…).")?;
                let m = cat.get(typ).ok_or_else(|| format!("{typ} ist im Katalog nicht bekannt."))?.clone();
                let st = proj.station_mut(id).expect("station_id prüft");
                let p = st.module_at_mut(slot).ok_or_else(|| format!("Steckplatz {slot} ist leer."))?;
                let old = std::mem::replace(&mut p.typ, m.typ.clone());
                p.config.retain(|ch, k| m.channel(ch).is_some_and(|c| c.option(k).is_some()));
                // assignments that no longer work on the new module
                let snapshot = st.clone();
                let lost: Vec<(String, String)> = snapshot
                    .uses
                    .iter()
                    .filter(|u| u.slot == slot)
                    .filter(|u| check_use(cat, &snapshot, slot, &u.channel, u.class, u.signal).iter().any(|f| f.severity == Severity::Error))
                    .map(|u| (u.channel.clone(), u.dp.clone()))
                    .collect();
                let lost_text: Vec<String> = lost.iter().map(|(c, d)| format!("{c} {d}")).collect();
                if !lost.is_empty() && !forced(&args) {
                    return Err(format!("{old} → {}: passt nicht für {}. Mit trotzdem=ja werden diese Zuordnungen gelöst.", m.typ, lost_text.join(", ")));
                }
                st.uses.retain(|u| !(u.slot == slot && lost.iter().any(|(c, d)| c == &u.channel && d == &u.dp)));
                let errs = station_errors(cat, proj, id, &checks);
                if !errs.is_empty() && !forced(&args) {
                    return Err(format!("Nicht getauscht: {}", errs.join(" ")));
                }
                Ok(if lost.is_empty() { format!("{old} gegen {} getauscht, alle Zuordnungen bleiben.", m.typ) } else { format!("{old} gegen {} getauscht, gelöst: {}.", m.typ, lost_text.join(", ")) })
            }
            other => Err(format!("Aktion „{other}“ unbekannt (stecken, entfernen, umstecken, tauschen).")),
        }
    })
}

/// `plc.assign`: `aktion=zuweisen|loesen;station=-A1;steckplatz=0;kanal=E3;dp=L01.TF21.X01;geraet=-B1;klasse=AI;signal=Pt1000;text=…`.
/// Without values, class and signal come from the plant model (data point). A missing jumper is set
/// (`bruecke=nein` prevents that). `ersetzen=ja` overwrites a used channel, `verschieben=ja` moves the
/// data point from another channel.
pub fn assign(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let action = get(&args, &["aktion", "action"]).unwrap_or("zuweisen").to_lowercase();
    if matches!(action.as_str(), "aendern" | "ändern") {
        if let Some(d) = derived(w, &plc_catalog()) {
            return assign_native(w, &d, &args);
        }
    }
    let dem = demands(w);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot", "platz"])?.unwrap_or(0);
        let channel = get(&args, &["kanal", "channel"]).map(str::trim).unwrap_or("").to_string();
        match action.as_str() {
            "loesen" | "lösen" | "frei" => {
                let dp = get(&args, &["dp", "datenpunkt"]).map(str::trim).unwrap_or("");
                let st = proj.station_mut(id).expect("station_id prüft");
                let n = st.uses.len();
                st.uses.retain(|u| !((!channel.is_empty() && u.slot == slot && u.channel.eq_ignore_ascii_case(&channel)) || (!dp.is_empty() && u.dp == dp)));
                match n - st.uses.len() {
                    0 => Err("Nichts zu lösen.".into()),
                    k => Ok(format!("{k} Zuordnung(en) gelöst.")),
                }
            }
            "zuweisen" | "neu" => {
                if channel.is_empty() {
                    return Err("Kanal angeben (kanal=E3).".into());
                }
                let dp = get(&args, &["dp", "datenpunkt"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Datenpunkt angeben (dp=L01.TF21.X01).")?.to_string();
                let soll = dem.iter().find(|d| d.dp == dp);
                let class = match get(&args, &["klasse", "class"]).map(str::trim).filter(|s| !s.is_empty()) {
                    Some(c) => Some(IoClass::parse(c).ok_or_else(|| format!("Klasse „{c}“ unbekannt (DI, DO, AI, AO)."))?),
                    None => soll.map(|d| d.class),
                };
                let signal = match get(&args, &["signal"]).map(str::trim).filter(|s| !s.is_empty()) {
                    Some(s) => Some(Signal::from_code(s).or_else(|| Signal::parse_loose(s)).ok_or_else(|| format!("Signal „{s}“ unbekannt."))?),
                    None => soll.and_then(|d| d.signal),
                };
                let device = get(&args, &["geraet", "gerät", "device"]).map(str::to_string).or_else(|| soll.map(|d| d.device.clone())).unwrap_or_default();
                let text = get(&args, &["text"]).map(str::to_string).or_else(|| soll.map(|d| d.text.clone())).unwrap_or_default();
                let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                // used? elsewhere?
                let elsewhere: Vec<(u32, u16, String)> =
                    proj.find_dp(&dp).into_iter().map(|(a, b, c)| (a, b, c.to_string())).filter(|(a, b, c)| !(*a == id && *b == slot && c.eq_ignore_ascii_case(&ch))).collect();
                if !elsewhere.is_empty() && !get(&args, &["verschieben"]).is_some_and(yes) {
                    let (a, b, c) = &elsewhere[0];
                    let st = proj.station(*a).expect("find_dp liefert bestehende Stationen");
                    return Err(format!("{dp} liegt schon auf {} {c}. Mit verschieben=ja wird er hierher geholt.", st.module_tag(*b)));
                }
                let st = proj.station(id).expect("station_id prüft");
                let busy: Vec<String> = st.uses_of(slot, &ch).iter().filter(|u| u.dp != dp).map(|u| u.dp.clone()).collect();
                if !busy.is_empty() && !get(&args, &["ersetzen"]).is_some_and(yes) {
                    return Err(format!("{} {ch} ist mit {} belegt. Mit ersetzen=ja wird ersetzt.", st.module_tag(slot), busy.join(", ")));
                }
                // set a missing jumper, then check
                let mut note = String::new();
                let auto_jumper = get(&args, &["bruecke", "brücke"]).is_none_or(yes);
                let mut findings = check_use(cat, st, slot, &ch, class, signal);
                if auto_jumper {
                    if let Some(fix) = findings.iter().find(|f| f.code == "PLC015" && f.severity == Severity::Error).and_then(|f| f.fix.clone()) {
                        let key = fix.arg.rsplit("stellung=").next().unwrap_or("").to_string();
                        let stm = proj.station_mut(id).expect("station_id prüft");
                        if l.rio {
                            stm.head_config.insert(ch.clone(), key.clone());
                        } else if let Some(p) = stm.module_at_mut(slot) {
                            p.config.insert(ch.clone(), key.clone());
                        }
                        note = format!(" {} {ch} auf {key} gesetzt.", m.channel(&ch).map(|c| c.config.label()).unwrap_or("Stellung"));
                        findings = check_use(cat, proj.station(id).expect("station_id prüft"), slot, &ch, class, signal);
                    }
                }
                let errors: Vec<String> = findings.iter().filter(|f| f.severity == Severity::Error).map(|f| f.message.clone()).collect();
                if !errors.is_empty() && !forced(&args) {
                    return Err(format!("Nicht zugewiesen: {}", errors.join(" ")));
                }
                for (a, b, c) in &elsewhere {
                    if let Some(s) = proj.station_mut(*a) {
                        s.uses.retain(|u| !(u.slot == *b && u.channel.eq_ignore_ascii_case(c) && u.dp == dp));
                    }
                }
                let stm = proj.station_mut(id).expect("station_id prüft");
                stm.uses.retain(|u| !(u.slot == slot && u.channel.eq_ignore_ascii_case(&ch)));
                stm.uses.push(ChannelUse { slot, channel: ch.clone(), dp: dp.clone(), device, class, signal, text });
                stm.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
                let addr = kxplc::layout::address(&l, slot, m.channel(&ch).map(|c| c.index).unwrap_or(0)).map(|a| format!(" (Adresse {a})")).unwrap_or_default();
                Ok(format!("{dp} auf {} {ch}{addr}.{note}", stm.module_tag(slot)))
            }
            // one field of a row of the I/O assignment: `feld=dp|geraet|text|signal;wert=…`. An empty data point frees the
            // row; a field on a free channel creates the row (data point "card-channel" for now, changeable).
            "aendern" | "ändern" => {
                let feld = get(&args, &["feld", "field"]).map(|s| s.trim().to_lowercase()).ok_or("Feld angeben (feld=dp, geraet, text, signal).")?;
                let wert = get(&args, &["wert", "value"]).unwrap_or("").trim().to_string();
                let st = proj.station(id).expect("station_id prüft");
                let m = kxplc::assign::module_type(cat, st, &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
                let ch = m.channel(&channel).ok_or_else(|| format!("{} hat keinen Kanal {channel}.", m.typ))?.name.clone();
                let tag = st.module_tag(slot);
                let cur = st.uses_of(slot, &ch).first().map(|u| (*u).clone());
                if feld == "dp" && wert.is_empty() {
                    let stm = proj.station_mut(id).expect("station_id prüft");
                    stm.uses.retain(|u| !(u.slot == slot && u.channel.eq_ignore_ascii_case(&ch)));
                    return Ok(format!("{tag} {ch} ist frei."));
                }
                let mut u = cur.clone().unwrap_or_else(|| {
                    let soll = dem.iter().find(|d| d.dp == wert && feld == "dp");
                    ChannelUse {
                        slot,
                        channel: ch.clone(),
                        dp: format!("{}-{ch}", tag.trim_start_matches('-')),
                        device: soll.map(|d| d.device.clone()).unwrap_or_default(),
                        class: soll.map(|d| d.class),
                        signal: soll.and_then(|d| d.signal),
                        text: soll.map(|d| d.text.clone()).unwrap_or_default(),
                    }
                });
                match feld.as_str() {
                    "dp" | "datenpunkt" => {
                        // if the data point is elsewhere it comes here (the user typed it here), with device and text
                        let moved = proj
                            .stations
                            .iter()
                            .flat_map(|s| s.uses.iter().map(move |x| (s.id, x)))
                            .find(|(sid, x)| x.dp == wert && !(*sid == id && x.slot == slot && x.channel.eq_ignore_ascii_case(&ch)))
                            .map(|(_, x)| x.clone());
                        if let (None, Some(x)) = (&cur, &moved) {
                            u.device = x.device.clone();
                            u.class = x.class;
                            u.signal = x.signal;
                            u.text = x.text.clone();
                        }
                        for s in proj.stations.iter_mut() {
                            s.uses.retain(|x| !(x.dp == wert && !(s.id == id && x.slot == slot && x.channel.eq_ignore_ascii_case(&ch))));
                        }
                        if cur.is_none() && moved.is_none() {
                            if let Some(d) = dem.iter().find(|d| d.dp == wert) {
                                u.device = d.device.clone();
                                u.class = Some(d.class);
                                u.signal = d.signal;
                                u.text = d.text.clone();
                            }
                        }
                        u.dp = wert.clone();
                    }
                    "geraet" | "gerät" | "device" => u.device = wert.clone(),
                    "text" | "funktion" => u.text = wert.clone(),
                    "signal" => {
                        u.signal = if wert.is_empty() { None } else { Some(Signal::from_code(&wert).or_else(|| Signal::parse_loose(&wert)).ok_or_else(|| format!("Signal „{wert}“ unbekannt."))?) };
                        let errors: Vec<String> = check_use(cat, proj.station(id).expect("station_id prüft"), slot, &ch, u.class, u.signal)
                            .into_iter()
                            .filter(|f| f.severity == Severity::Error)
                            .map(|f| f.message)
                            .collect();
                        if !errors.is_empty() && !forced(&args) {
                            return Err(format!("Nicht geändert: {}", errors.join(" ")));
                        }
                    }
                    other => return Err(format!("Feld „{other}“ unbekannt (dp, geraet, text, signal).")),
                }
                let stm = proj.station_mut(id).expect("station_id prüft");
                stm.uses.retain(|x| !(x.slot == slot && x.channel.eq_ignore_ascii_case(&ch)));
                stm.uses.push(u);
                stm.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
                Ok(format!(
                    "{tag} {ch}: {} geändert.",
                    match feld.as_str() {
                        "dp" | "datenpunkt" => "Datenpunkt",
                        "text" | "funktion" => "Funktionstext",
                        "signal" => "Signal",
                        _ => "Gerät",
                    }
                ))
            }
            other => Err(format!("Aktion „{other}“ unbekannt (zuweisen, loesen, aendern).")),
        }
    })
}

/// `plc.config`: `station=-A1;steckplatz=0;kanal=E3;stellung=T` (empty: remove the setting); `kanal=E3,E4,E5` sets several
/// channels in one step. Rejected if assigned data points no longer work with the new setting.
pub fn config(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let wanted = list(get(&args, &["kanal", "kanaele", "kanäle", "channel"]));
        if wanted.is_empty() {
            return Err("Kanal angeben.".into());
        }
        let key = get(&args, &["stellung", "bruecke", "brücke", "option"]).map(str::trim).unwrap_or("");
        let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        let mut names = Vec::new();
        let mut label = "Stellung";
        for n in &wanted {
            let ch = m.channel(n).ok_or_else(|| format!("{} hat keinen Kanal {n}.", m.typ))?;
            if !key.is_empty() && ch.option(key).is_none() {
                let keys: Vec<&str> = ch.options.iter().map(|o| o.key.as_str()).collect();
                return Err(format!("{} {}: Stellung {key} gibt es nicht ({}).", m.typ, ch.name, keys.join(", ")));
            }
            label = ch.config.label();
            names.push(ch.name.clone());
        }
        let st = proj.station_mut(id).expect("station_id prüft");
        for n in &names {
            let map = if l.rio { Some(&mut st.head_config) } else { st.module_at_mut(slot).map(|p| &mut p.config) };
            if let Some(map) = map {
                if key.is_empty() {
                    map.remove(n);
                } else {
                    map.insert(n.clone(), key.to_string());
                }
            }
        }
        let st = proj.station(id).expect("station_id prüft");
        let bad: Vec<String> = st
            .uses
            .iter()
            .filter(|u| u.slot == slot && names.iter().any(|n| n.eq_ignore_ascii_case(&u.channel)))
            .filter(|u| check_use(cat, st, slot, &u.channel, u.class, u.signal).iter().any(|f| f.code == "PLC015" && f.severity == Severity::Error))
            .map(|u| format!("{} ({})", u.channel, u.dp))
            .collect();
        if !bad.is_empty() && !forced(&args) {
            return Err(format!("Stellung passt nicht zu den angeschlossenen Geräten: {}.", bad.join(", ")));
        }
        let what = names.join(", ");
        Ok(if key.is_empty() { format!("{} {what}: Stellung entfernt.", st.module_tag(slot)) } else { format!("{} {what}: {label} auf {key}.", st.module_tag(slot)) })
    })
}

/// `plc.auto`: distribute open data points of the plant model onto free, fitting channels of the station
/// (`station=-A1;reserve=10`). Sets needed jumpers. Reports what found no channel.
pub fn auto(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let dem = demands(w);
    edit(w, |cat, proj| {
        if dem.is_empty() {
            return Err("Keine Datenpunkte im Anlagenmodell. Zuerst Aggregate anlegen (Prinzipschema oder Katalog).".into());
        }
        let id = station_id(proj, &args)?;
        let reserve: u8 = get(&args, &["reserve"]).and_then(|r| r.trim().trim_end_matches('%').parse().ok()).unwrap_or(0);
        let (props, missing) = auto_assign(cat, proj, id, &dem, &AutoOptions { reserve_pct: reserve, set_config: true });
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let st = proj.station_mut(id).expect("station_id prüft");
        for p in &props {
            let d = dem.iter().find(|d| d.dp == p.dp).expect("Vorschlag stammt aus den Datenpunkten");
            if let Some(k) = &p.config {
                if l.rio {
                    st.head_config.insert(p.channel.clone(), k.clone());
                } else if let Some(m) = st.module_at_mut(p.slot) {
                    m.config.insert(p.channel.clone(), k.clone());
                }
            }
            st.uses.push(ChannelUse { slot: p.slot, channel: p.channel.clone(), dp: d.dp.clone(), device: d.device.clone(), class: Some(d.class), signal: d.signal, text: d.text.clone() });
        }
        st.uses.sort_by(|a, b| (a.slot, &a.channel).cmp(&(b.slot, &b.channel)));
        let mut msg = format!("{} Datenpunkt(e) auf {} verteilt.", props.len(), st.tag);
        if !missing.is_empty() {
            let mut by: BTreeMap<&str, usize> = BTreeMap::new();
            for (_, why) in &missing {
                *by.entry(why.as_str()).or_default() += 1;
            }
            let parts: Vec<String> = by.iter().map(|(why, n)| format!("{n} × {why}")).collect();
            msg.push_str(&format!(" Ohne Kanal: {}. Modul stecken oder Station wählen.", parts.join(", ")));
        }
        if props.is_empty() && missing.is_empty() {
            msg = "Alle Datenpunkte haben schon einen Kanal.".into();
        }
        Ok(msg)
    })
}

/// `plc.setting`: a setting of the module (termination, add-on module on port x.1, protocol, jumpers on the
/// E-Line bus …): `station=-A1;steckplatz=2;name=abschluss_x.0;wert=geschlossen` (empty: remove). E-Line: without a slot.
pub fn setting(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    edit(w, |cat, proj| {
        let id = station_id(proj, &args)?;
        let l = layout(cat, proj.station(id).expect("station_id prüft"));
        let slot = slot_arg(&args, &["steckplatz", "slot"])?.unwrap_or(0);
        let name = get(&args, &["name", "einstellung"]).map(str::trim).filter(|s| !s.is_empty()).ok_or("Einstellung angeben (name=…).")?;
        let value = get(&args, &["wert", "value"]).map(str::trim).unwrap_or("");
        let m = kxplc::assign::module_type(cat, proj.station(id).expect("station_id prüft"), &l, slot).ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        let def = m.setting(name).ok_or_else(|| {
            let names: Vec<&str> = m.settings.iter().map(|x| x.key.as_str()).collect();
            format!("{} hat keine Einstellung {name} ({}).", m.typ, if names.is_empty() { "keine".to_string() } else { names.join(", ") })
        })?;
        if !value.is_empty() {
            if !def.values.is_empty() && !def.values.iter().any(|v| v == value) {
                return Err(format!("{}: {value} gibt es nicht ({}).", def.label, def.values.join(", ")));
            }
            if let Some((a, b)) = def.range {
                if !value.parse::<u32>().is_ok_and(|n| n >= a && n <= b) {
                    return Err(format!("{}: {value} liegt nicht in {a}–{b}.", def.label));
                }
            }
        }
        let (key, label) = (def.key.clone(), def.label.clone());
        let st = proj.station_mut(id).expect("station_id prüft");
        let map = if l.rio { Some(&mut st.head_settings) } else { st.module_at_mut(slot).map(|p| &mut p.settings) };
        let map = map.ok_or_else(|| format!("In Steckplatz {slot} steckt kein Modul."))?;
        if value.is_empty() {
            map.remove(&key);
        } else {
            map.insert(key, value.to_string());
        }
        let tag = st.module_tag(slot);
        Ok(if value.is_empty() { format!("{tag}: {label} entfernt.") } else { format!("{tag}: {label} = {value}.") })
    })
}

// ------------------------------------------------------------------ Drawing

pub(crate) use super::plcdraw::apply_bind;
pub use super::plcdraw::{card, ensure_symbols_now, link, load_principle, on_open, place, plug_selected, refresh, selection, sheet, sync, unlink_selected};
