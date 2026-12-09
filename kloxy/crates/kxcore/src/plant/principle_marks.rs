//! Commands on principle pages, each one undo step:
//! * `pr.assign`: `aks=H12.PU001` labels the selected principle symbol with the unit (the old label is replaced);
//!   `aktion=entfernen` takes the label away; `ziel=text1;aks=…` writes the AKS into text field 1 of the selected device.
//! * `pr.medium`: `medium=<name|code|number|leitung>`: the selected wires (with their run) get colour, width and
//!   line style of the medium.
//! * `pr.arrow`: `obj=N;x=..;y=..;weg=1|0`: flow arrow on the wire (with or against its direction).
//! * `pr.label`: `obj=N;x=..;y=..`: code of the medium next to the wire.
//! * `pr.link`: `bmk=-B7` links the selected principle symbol with the electrical device (also without AKS); the principle then shows
//!   "-B7" and "/12.3", the device "/3.4" (`kxsdk::principle::xrefs`). `aktion=entfernen` removes the link.

use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::principle::{pick_medium, plant_edit};
use crate::workspace::Workspace;
use kxewf::session::chantext::{parse_aks, AksRule};
use kxmodel::edit::{Edit, Look};
use kxplant::principle::{dirty, Touch};
use kxsdk::principle::media::{self, MediaTable};
use kxsdk::{principle::arrows, principle::label};

/// The single selected device: (page, symbol number).
fn selected_symbol(w: &mut Workspace) -> Option<(i64, kxmodel::PlacementId)> {
    w.device_detail().map(|d| (d.page, d.sym))
}

/// `pr.assign`, `pr.medium`, `pr.arrow`, `pr.label` (see the module head).
pub fn action(w: &mut Workspace, id: &str, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    match id {
        "pr.assign" => assign(w, &args),
        "pr.medium" => set_medium(w, &args),
        "pr.arrow" => decor(w, &args, true),
        "pr.link" => link(w, &args),
        _ => decor(w, &args, false),
    }
}

/// The tag record (`Ken`) for an input like "-B7", "B7" or "=L01-B7": only devices outside the principle pages.
pub(crate) fn ken_for_tag(s: &kxewf::session::Session, input: &str) -> Result<kxmodel::DeviceId, String> {
    let (anl, ort, txt) = s.parse_tag_input(input.trim());
    let txt = txt.trim().trim_start_matches('-').to_string();
    if txt.is_empty() {
        return Err("Kein Kennzeichen angegeben (z.B. bmk=-B7).".into());
    }
    s.project().ok_or("Das braucht ein Projekt mit Blättern.")?;
    let devs = s.devices();
    let mut hits: Vec<kxmodel::DeviceId> = devs
        .devices()
        .iter()
        .filter(|d| d.tag.eq_ignore_ascii_case(&txt))
        .filter(|d| anl.as_deref().is_none_or(|a| d.plant.trim_matches('=').eq_ignore_ascii_case(a.trim().trim_matches('='))))
        .filter(|d| ort.as_deref().is_none_or(|o| d.place.trim_matches('+').eq_ignore_ascii_case(o.trim().trim_matches('+'))))
        .map(|d| d.id)
        .filter(|k| !kxsdk::principle::xrefs::syms_of_ken(s, *k).iter().all(|d| s.is_principle_sheet(kxsdk::principle::label::page_of_sym_pub(s, *d))))
        .collect();
    hits.sort();
    match hits.len() {
        0 => Err(format!("Kein Gerät „{}“ im Stromlaufplan gefunden.", input.trim())),
        1 => Ok(hits[0]),
        _ => Err(format!("„{}“ gibt es mehrmals (verschiedene Anlagen oder Orte): bitte mit =Anlage oder +Ort angeben.", input.trim())),
    }
}

/// `pr.link`: link a principle symbol with an electrical device or remove the link (see the module head).
fn link(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let Some((page, sym)) = selected_symbol(w) else { return out(w, false, "Kein Prinzip-Symbol gewählt.", vec![]) };
    if !w.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
        return out(w, false, "Das Symbol steht nicht auf einem Prinzip-Blatt.", vec![]);
    }
    let remove = get(args, &["aktion", "action"]).map(|a| a.eq_ignore_ascii_case("entfernen")).unwrap_or(false);
    let ken = if remove {
        None
    } else {
        let tag = get(args, &["bmk", "tag", "geraet"]).unwrap_or("").to_string();
        match w.doc.session.as_ref().map(|s| ken_for_tag(s, &tag)) {
            Some(Ok(k)) => Some(k),
            Some(Err(e)) => return out(w, false, e, vec![]),
            None => return out(w, false, "Kein Schema geöffnet.", vec![]),
        }
    };
    link_at(w, page, sym, ken)
}

/// Links the principle symbol (`page`, `sym`) with the device `ken`, `None` removes the link. One undo step.
///
/// Native like EWF: the symbol becomes a part symbol of the device (`LGer` with `sym`, `ken`, `tx1`–`tx3`, fields tag,
/// location, type, AKS). An earlier text group gives way to the fields; its AKS goes into the field. The side file only notes
/// that the device shows the reference into the principle.
pub(crate) fn link_at(w: &mut Workspace, page: i64, sym: kxmodel::PlacementId, ken: Option<kxmodel::DeviceId>) -> CommandOut {
    let tpls = crate::plant::plantcmd::princ_templates();
    plant_edit(w, move |s, m| {
        let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
        let native = s.devices().placement(sym).and_then(|p| p.master);
        let Some(ken) = ken else {
            if let Some(dev) = native {
                s.unlink_sub(sym).map_err(dirty)?;
                m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
                drop_elec_ref(s, m, dev);
                return Ok(("Verknüpfung gelöst.".to_string(), Touch::All));
            }
            let l = old.ok_or("Das Symbol ist mit keinem Gerät verknüpft.")?;
            if l.ken.is_none() {
                return Err("Das Symbol ist nur über die AKS verknüpft: dort die AKS ändern.".into());
            }
            label::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            if !l.aks.trim().is_empty() {
                // the label through the AKS stays
                let chan = s.channel_report().map_err(|e| dirty(e.to_string()))?;
                let vals = label::values_for(s, m, &chan, &[], &l.aks);
                let tpl = tpls.iter().find(|t| t.name == l.template).cloned().unwrap_or_else(label::starter_template);
                let nl = label::create(s, page, sym, &l.aks, &tpl, &vals).map_err(dirty)?;
                m.princ_labels.push(nl);
            }
            return Ok(("Verknüpfung gelöst.".to_string(), Touch::All));
        };
        // the main symbol of the device in the circuit diagram
        let master = kxsdk::principle::xrefs::syms_of_ken(s, ken)
            .into_iter()
            .find(|d| {
                let pg = label::page_of_sym_pub(s, *d);
                pg != 0 && !s.is_principle_sheet(pg)
            })
            .ok_or("Das Gerät hat kein Symbol im Stromlaufplan.")?;
        if native == Some(master) {
            return Ok(("Schon mit diesem Gerät verknüpft.".to_string(), Touch::Nothing));
        }
        let shown = link_native(s, m, page, sym, master).map_err(dirty)?;
        Ok((format!("Mit {shown} verknüpft."), Touch::All))
    })
}

/// Makes the principle symbol (`page`, `sym`) natively a part symbol of the main symbol `master` (see [`link_at`]): a
/// text group gives way to the fields (its AKS stays), missing fields are added, the side file gets the record
/// for the reference at the device. Returns the tag the symbol now shows.
pub(crate) fn link_native(s: &mut kxewf::session::Session, m: &mut kxsdk::plant::aggregates::PlantModel, page: i64, sym: kxmodel::PlacementId, master: kxmodel::PlacementId) -> Result<String, String> {
    let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
    let native = s.devices().placement(sym).and_then(|p| p.master);
    let ken = s.devices().placement(master).and_then(|p| p.device).ok_or("Das Gerät hat kein Kennzeichen.")?;
    let aks = old.as_ref().filter(|l| !l.native).map(|l| l.aks.trim().to_string()).filter(|a| !a.is_empty());
    if let Some(l) = old.as_ref().filter(|l| !l.native) {
        label::remove(s, l);
    }
    let missing = s.link_sub(sym, master, aks.as_deref())?;
    let fields: Vec<(&'static str, String)> = missing.iter().map(|k| (*k, s.sub_field_text(sym, k))).collect();
    let at = label::native_layout(s, page, sym, &fields);
    s.add_sub_fields(sym, &at);
    if let Some(dev) = native.filter(|d| *d != master) {
        drop_elec_ref(s, m, dev);
    }
    m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
    m.princ_labels.push(label::native_marker(page, sym, ken));
    Ok(s.sub_field_text(sym, "sKen"))
}

/// Removes the reference text into the principle at device `dev` (text and record). If another principle symbol still points to
/// the device, the follow-up sets it again.
fn drop_elec_ref(s: &mut kxewf::session::Session, m: &mut kxsdk::plant::aggregates::PlantModel, dev: kxmodel::PlacementId) {
    for r in m.elec_refs.iter().filter(|r| r.sym == dev) {
        label::remove(s, r);
    }
    m.elec_refs.retain(|r| r.sym != dev);
}

/// AKS of a natively linked principle symbol: in `tx3` of part symbol and device (both carry the same texts).
fn assign_native(w: &mut Workspace, page: i64, sym: kxmodel::PlacementId, master: kxmodel::PlacementId, aks: String) -> CommandOut {
    plant_edit(w, move |s, _m| {
        let n = s.set_sym_text(sym, "tx3", &aks) + s.set_sym_text(master, "tx3", &aks);
        if s.sub_field_text(sym, "sTx3").is_empty() || n == 0 {
            return Ok((format!("AKS {aks} steht schon da."), Touch::Nothing));
        }
        // a symbol without a field for the AKS gets one
        let has = s.model(page).is_some_and(|m| m.texts_of(sym).any(|t| t.field == kxmodel::Field::Text(3)));
        if !has {
            let fields = vec![("sTx3", aks.clone())];
            let at = label::native_layout(s, page, sym, &fields);
            s.add_sub_fields(sym, &at);
        }
        Ok((format!("AKS {aks} bei Symbol und Gerät eingetragen."), Touch::All))
    })
}

fn assign(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let aks = get(args, &["aks"]).unwrap_or("").trim().to_string();
    // write the AKS into text field 1 of a device
    if get(args, &["ziel"]).map(|z| z.eq_ignore_ascii_case("text1")).unwrap_or(false) {
        if aks.is_empty() {
            return out(w, false, "Keine AKS angegeben.", vec![]);
        }
        let page = w.view.sel_page();
        let at = w.doc.session.as_ref().and_then(|s| s.model(page)).and_then(|m| w.sel_ids().into_iter().find(|i| m.field_of(*i) == Some(&kxmodel::Field::Text(1))));
        let Some(idx) = at else { return out(w, false, "Dieses Symbol hat kein Textfeld für die AKS (Text 1).", vec![]) };
        w.doc.checkpoint();
        if let Err(e) = kxsdk::ops::set_text(w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl"), page, idx, &aks) {
            w.doc.drop_checkpoint();
            return out(w, false, e.to_string(), vec![]);
        }
        w.doc.touch(page);
        return out(w, true, format!("AKS {aks} eingetragen."), vec![page]);
    }
    let Some((page, sym)) = selected_symbol(w) else { return out(w, false, "Kein Prinzip-Symbol gewählt.", vec![]) };
    if !w.doc.session.as_ref().map(|s| s.is_principle_sheet(page)).unwrap_or(false) {
        return out(w, false, "Das Symbol steht nicht auf einem Prinzip-Blatt.", vec![]);
    }
    let remove = get(args, &["aktion", "action"]).map(|a| a.eq_ignore_ascii_case("entfernen")).unwrap_or(false);
    if !remove {
        if aks.is_empty() {
            return out(w, false, "Keine AKS angegeben (aks=H12.PU001).", vec![]);
        }
        if parse_aks(&aks, &AksRule::default()).is_none() {
            return out(w, false, format!("„{aks}“ lässt sich nicht als AKS lesen (z. B. H12.PU001)."), vec![]);
        }
    }
    if let Some(master) = w.doc.session.as_ref().and_then(|s| s.devices().placement(sym)?.master) {
        if remove {
            return out(w, false, "Das Symbol ist mit dem Gerät verknüpft: „Verknüpfung lösen“ entfernt Kennzeichen und AKS.", vec![]);
        }
        return assign_native(w, page, sym, master, aks);
    }
    let tpls = crate::plant::plantcmd::princ_templates();
    plant_edit(w, move |s, m| {
        let old = m.princ_labels.iter().find(|l| l.page == page && l.sym == sym).cloned();
        if remove {
            let l = old.ok_or("Das Symbol hat keine Beschriftung.")?;
            let n = label::remove(s, &l);
            m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
            return Ok((format!("Beschriftung entfernt ({n} Texte)."), Touch::Pages(vec![page])));
        }
        if let Some(l) = &old {
            label::remove(s, l);
        }
        let chan = s.channel_report().map_err(|e| dirty(e.to_string()))?;
        // a link with the electrical device stays
        let ken = old.as_ref().and_then(|l| l.ken);
        let vals = match ken {
            Some(k) => label::values_for_ken(s, m, &chan, &[], &aks, k),
            None => label::values_for(s, m, &chan, &[], &aks),
        };
        let (sign, name) = s.devices().placement(sym).map(|p| (p.symbol.clone(), p.name.clone())).unwrap_or_default();
        let tpl = old.as_ref().and_then(|l| tpls.iter().find(|t| t.name == l.template).cloned()).or_else(|| label::pick_template(&tpls, &sign, &name).cloned()).unwrap_or_else(label::starter_template);
        let tpl = label::clear_of_pipes(s, page, sym, &tpl);
        let label = match ken {
            Some(k) => label::create_linked(s, page, sym, &aks, k, &tpl, &vals).map_err(dirty)?,
            None => label::create(s, page, sym, &aks, &tpl, &vals).map_err(dirty)?,
        };
        m.princ_labels.retain(|x| !(x.page == page && x.sym == sym));
        m.princ_labels.push(label);
        Ok((format!("Aggregat {aks} am Symbol beschriftet."), Touch::Pages(vec![page])))
    })
}

fn set_medium(w: &mut Workspace, args: &[(String, String)]) -> CommandOut {
    let key = get(args, &["medium", "name"]).unwrap_or("").to_string();
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let medium = match pick_medium(&table, &key) {
        Ok(m) => m,
        Err(e) => return out(w, false, e, vec![]),
    };
    let style = match &medium {
        Some(m) => media::style(m),
        None => kxewf::session::default_line_style(),
    };
    let page = w.view.sel_page();
    // the selected wires with their run (a pipe consists of several pieces)
    let lines: Vec<kxmodel::ElementId> = {
        let Some(s) = w.doc.session.as_ref() else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
        let Some(d) = s.model(page) else { return out(w, false, "Kein Blatt gewählt.", vec![]) };
        let mut v: Vec<kxmodel::ElementId> = Vec::new();
        for i in w.sel_ids() {
            if d.is_line(i) {
                for c in s.wire_chain(page, i) {
                    if d.is_line(c) && !v.contains(&c) {
                        v.push(c);
                    }
                }
            }
        }
        let locked = w.doc.locked_set(page);
        v.retain(|i| !locked.contains(i));
        v
    };
    if lines.is_empty() {
        return out(w, false, "Keine Leitung gewählt.", vec![]);
    }
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft");
    let stroke = kxewf::session::store::stroke_of_style(&style);
    for look in [Look::LineWidth(stroke.width), Look::LineColor(stroke.color), Look::Dash(stroke.dash)] {
        if let Err(e) = kxsdk::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids: lines.clone(), look }) {
            w.doc.drop_checkpoint();
            return out(w, false, e.to_string(), vec![]);
        }
    }
    w.doc.touch(page);
    let what = medium.as_ref().map(|m| m.name.to_string()).unwrap_or_else(|| "Leitung (Elektro)".into());
    out(w, true, format!("{} Leitungsstück{} als {what} gezeichnet.", lines.len(), if lines.len() == 1 { "" } else { "e" }), vec![page])
}

fn decor(w: &mut Workspace, args: &[(String, String)], arrow: bool) -> CommandOut {
    let page = w.view.sel_page();
    let obj = get(args, &["obj", "objekt"]).and_then(super::inspector::obj_of);
    let num = |k: &str| get(args, &[k]).and_then(crate::base::num::parse_f64);
    let (Some(o), Some(x), Some(y)) = (obj, num("x"), num("y")) else { return out(w, false, "Leitung und Stelle angeben (obj=…;x=…;y=…).", vec![]) };
    let along = get(args, &["weg"]).map(|v| v.trim() != "0").unwrap_or(true);
    let table = MediaTable::load(&crate::base::settings::media_dir());
    let found = w.doc.session.as_ref().and_then(|s| Some((s.doc(page)?.obj(o)?, s.model(page)?))).and_then(|(ob, m)| {
        let (a, b) = m.line_ends(o)?;
        Some((a, b, table.medium_of(&ob.style).cloned()?))
    });
    let Some((a, b, medium)) = found else { return out(w, false, "Diese Leitung hat kein Medium (erst „Als Medium zeichnen“).", vec![]) };
    w.doc.checkpoint();
    let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let new = if arrow { arrows::place_arrow(s, page, &medium, a, b, [x, y], along) } else { arrows::place_label(s, page, &medium, a, b, [x, y]) };
    if new.is_none() {
        w.doc.drop_checkpoint();
        return out(w, false, "Hier lässt sich nichts setzen.", vec![]);
    }
    w.doc.touch(page);
    out(w, true, if arrow { "Fliesspfeil gesetzt." } else { "Kürzel gesetzt." }, vec![page])
}
