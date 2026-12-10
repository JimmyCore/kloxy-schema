//! `mod.swap`: replace the selected device with another symbol.

use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxewf::session::swap::compatible;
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
    let s = w.doc.session.as_ref().ok_or("Kein Schema geöffnet.")?;
    if s.project().is_none() {
        return Err("Symbol tauschen gibt es nur in Projekten.".into());
    }
    let (m, x) = s.model(page).zip(s.ewf(page)).ok_or("Kein Blatt gewählt.")?;
    let first = *w.view.selection().first().ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    let d = m.device_of(first).ok_or("Symbol tauschen: genau ein Gerät auswählen.")?;
    if w.view.selection().iter().any(|i| !d.contains(*i)) {
        return Err("Symbol tauschen: genau ein Gerät auswählen.".into());
    }
    if x.kind(d.id).is_empty() {
        return Err("Gerät ohne Art.".into());
    }
    let tag = d.text(&kxmodel::Field::Tag).map(|t| t.text.clone()).unwrap_or_default();
    let name = d.placement.and_then(|id| s.devices().placement(id).map(|p| p.name.clone())).unwrap_or_default();
    Ok((page, d.id, x.kind(d.id).to_string(), name, tag))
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

/// `mod.swap`: replaces the selected device with another symbol. Argument: symbol id. Tag, article type,
/// pin texts, contacts and wires stay (`Session::swap_symbol`); only symbols of the same group.
pub fn swap(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let id = arg.map(str::trim).unwrap_or("");
    if id.is_empty() {
        return no(w, "Kein Symbol angegeben.");
    }
    let (page, idx, _, _, tag) = match selected_device(w) {
        Ok(d) => d,
        Err(e) => return no(w, e),
    };
    let Some(info) = w.doc.book.find(id) else { return no(w, format!("Symbol „{id}“ nicht gefunden.")) };
    let Some(sym) = w.doc.book.symbol(&info.path) else { return no(w, format!("Symbol „{id}“ ist defekt.")) };
    let before = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.to_bytes());
    w.doc.checkpoint();
    let r = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").swap_symbol(page, idx, &sym);
    match r {
        Ok(range) => {
            w.select_ids(page, range);
            w.doc.touch(page);
            w.doc.book.remember(&info.id);
            ok(w, format!("{} ersetzt durch {}.", tag.trim(), sym.name()), vec![page])
        }
        Err(e) => {
            // early refusal: nothing changed, take the step back; otherwise fetch back from the snapshot
            let after = w.doc.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.to_bytes());
            if before == after {
                w.doc.drop_checkpoint();
            } else {
                w.rollback();
            }
            no(w, e)
        }
    }
}
