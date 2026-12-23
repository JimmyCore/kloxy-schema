//! `mod.swap`: replace the selected device with another symbol.

use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxmodel::edit::Edit;
use kxmodel::kindcode::compatible;
use serde::Serialize;

/// A symbol that can replace the selected device.
#[derive(Serialize, Clone, Debug)]
pub struct SwapCandidate {
    pub id: String,
    pub name: String,
    pub group: String,
    pub kind: String,
}

/// The single selected device: (sheet, first object of the group, kind, name, tag).
fn selected_device(w: &Workspace) -> Result<(i64, kxmodel::ElementId, String, String, String), String> {
    let page = w.view.sel_page();
    if !w.doc.is_open() || !w.doc.has_project() {
        return Err("Symbol tauschen gibt es nur in einem Schema, nicht im Einzelblatt.".into());
    }
    let m = w.doc.model(page).ok_or("Kein Blatt gewählt.")?;
    let first = *w.view.selection().first().ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    let d = m.device_of(first).ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    if w.view.selection().iter().any(|i| !d.contains(*i)) {
        return Err("Symbol tauschen: genau ein Gerät auswählen.".into());
    }
    let kind = kxmodel::kindcode::kind_of(d.role, &d.family);
    if kind.is_empty() {
        return Err("Gerät ohne Art.".into());
    }
    let tag = d.text(&kxmodel::Field::Tag).map(|t| t.text.clone()).unwrap_or_default();
    let name = d.placement.and_then(|id| w.doc.book().and_then(|b| b.devices().placement(id).map(|p| p.name.clone()))).unwrap_or_default();
    Ok((page, d.id, kind, name, tag))
}

/// Symbols that can replace the selected device: the same group; `wide` = also other device kinds of the same group
/// (the tag then gets the fitting letter). For the dialog of `mod.swap`.
pub fn swap_candidates(w: &mut Workspace, query: &str, wide: bool, max: usize) -> Vec<SwapCandidate> {
    let Ok((_, _, old_kind, _, _)) = selected_device(w) else { return vec![] };
    let q: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    w.doc
        .book
        .index()
        .iter()
        .filter(|s| compatible(&old_kind, &s.kind) && (wide || s.kind.trim() == old_kind.trim()))
        .filter(|s| {
            let hay = format!("{} {} {}", s.id, s.name, s.group).to_lowercase();
            q.iter().all(|x| hay.contains(x))
        })
        .take(max)
        .map(|s| SwapCandidate { id: s.id.clone(), name: s.name.clone(), group: s.group.clone(), kind: s.kind.clone() })
        .collect()
}

/// Only expose candidates whose named pins agree. Final coordinates are checked on application.
pub fn graphic_candidates(w: &mut Workspace, query: &str, max: usize) -> Vec<SwapCandidate> {
    let Ok((page, device, kind, _, _)) = selected_device(w) else { return vec![] };
    let Some(model) = w.doc.model(page) else { return vec![] };
    let Some(placed) = model.device_of(device) else { return vec![] };
    let Some(identity) = placed.placement.filter(|_| placed.master.is_none() && !placed.pins.is_empty()) else { return vec![] };
    let register = w.doc.devices();
    let Some(current) = register.placement(identity) else { return vec![] };
    let query = query.to_lowercase();
    let mut seen = std::collections::BTreeSet::new();
    let index = w.doc.book.index();
    index
        .iter()
        .filter(|s| {
            if s.kind.trim() != kind.trim() || !s.device || s.pins.len() != placed.pins.len() || s.id.eq_ignore_ascii_case(current.symbol.trim()) {
                return false;
            }
            if !s.pins.iter().zip(&placed.pins).all(|((name, _), pin)| name.trim() == pin.name.trim()) {
                return false;
            }
            if !seen.insert(s.id.to_ascii_uppercase()) {
                return false;
            }
            let hay = format!("{} {} {}", s.id, s.name, s.group).to_lowercase();
            query.split_whitespace().all(|term| hay.contains(term))
        })
        .take(max)
        .map(|s| SwapCandidate { id: s.id.clone(), name: s.name.clone(), group: s.group.clone(), kind: s.kind.clone() })
        .collect()
}

pub fn redraw(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let (page, device, _, _, tag) = match selected_device(w) {
        Ok(it) => it,
        Err(e) => return no(w, e),
    };
    let id = arg.unwrap_or_default().trim();
    let index = w.doc.book.index();
    let mut matches = index.iter().filter(|s| s.id.eq_ignore_ascii_case(id));
    let first = matches.next();
    if matches.next().is_some() {
        return no(w, "Symbolkennung in mehreren Bibliotheken vorhanden. Bibliotheksauswahl prüfen.");
    }
    let Some(def) = first.and_then(|i| w.doc.book.current_definition(&i.path)) else {
        return no(w, format!("Symbol «{id}» ist in den verfügbaren Bibliotheken nicht lesbar."));
    };
    if first.is_none_or(|entry| entry.pins != def.pin_list() || entry.name != def.name || entry.kind != kxmodel::kindcode::kind_of(def.role, &def.family)) {
        return no(w, "Bibliothek geändert. Bitte die Symbole neu laden.");
    }
    let placement = w.doc.model(page).and_then(|m| m.device_of(device).and_then(|d| d.placement));
    if let Err(e) = w.doc.redraw_graphic(page, device, &def) {
        return no(w, e.to_string());
    }
    if let Some(ids) = w.doc.model(page).and_then(|m| m.devices.iter().find(|d| d.placement == placement).map(|d| d.members.clone())) {
        w.select_ids(page, ids);
    }
    w.doc.touch(page);
    w.doc.book.remember(id);
    ok(w, format!("{} mit Grafik {} dargestellt.", tag.trim(), def.name), vec![page])
}

/// `mod.swap`: replaces the selected device with another symbol. Argument: symbol id. Tag, article type,
/// pin texts, contacts and wires stay (`Edit::Swap`); only symbols of the same group.
pub fn swap(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let id = arg.map(str::trim).unwrap_or("");
    if id.is_empty() {
        return no(w, "Kein Symbol angegeben.");
    }
    let (page, device, _, _, tag) = match selected_device(w) {
        Ok(d) => d,
        Err(e) => return no(w, e),
    };
    if let Err(e) = w.doc.check_graphic_change(page, device) {
        return no(w, e.to_string());
    }
    let Some(info) = w.doc.book.find(id) else { return no(w, format!("Symbol „{id}“ nicht gefunden.")) };
    let Some(sym) = w.doc.book.symbol(&info.path) else { return no(w, format!("Symbol „{id}“ ist defekt.")) };
    let symbol = kxsdk::api::ops::symbol(&sym);
    let new = match w.doc.edit(page, |s| kxsdk::api::ops::apply(s, page, |sheet| Edit::Swap { sheet, device, symbol })) {
        Ok(done) => done.value.new,
        Err(e) => return no(w, e.to_string()),
    };
    // the new device is selected, not the wires cut around it
    let parts = w.doc.model(page).and_then(|m| new.iter().find_map(|i| m.device_of(*i).map(|d| d.members.clone()))).unwrap_or(new);
    w.select_ids(page, parts);
    w.doc.touch(page);
    w.doc.book.remember(&info.id);
    ok(w, format!("{} ersetzt durch {}.", tag.trim(), sym.name), vec![page])
}
