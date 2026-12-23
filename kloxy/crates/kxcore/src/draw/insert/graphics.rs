//! A library path identifies a known source. Never open a path supplied by a command.
use super::swap::selected_device;
use crate::out::{no, ok};
use crate::{commands::CommandOut, workspace::Workspace};
use kxmodel::symbol::SymbolDefinition;
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Reference {
    id: String,
    lib: String,
    revision: String,
}

pub struct GraphicCandidate {
    pub arg: String,
    pub label: String,
    pub hint: String,
}

fn revision(definition: &SymbolDefinition) -> Option<String> {
    Some(kxdocs::versions::digest(&serde_json::to_vec(definition).ok()?))
}

pub fn graphic_candidates(w: &mut Workspace, query: &str, max: usize) -> Vec<GraphicCandidate> {
    let Ok((page, device, kind, _, _)) = selected_device(w) else { return vec![] };
    let Some(model) = w.doc.model(page) else { return vec![] };
    let Some(placed) = model.device_of(device) else { return vec![] };
    if model.kind.value != kxmodel::SheetKind::Electrical || model.kind.is_estimated() || w.doc.check_graphic_change(page, device).is_err() {
        return vec![];
    }
    let index = w.doc.book.index();
    let prepared = w.doc.book.prepared();
    let query = query.to_lowercase();
    index
        .iter()
        .zip(prepared.iter())
        .filter_map(|(s, p)| {
            if p.off || p.principle || p.aside || !s.device || s.kind.trim() != kind.trim() || s.pins.len() != placed.pins.len() || s.id.eq_ignore_ascii_case(&placed.symbol_name) {
                return None;
            }
            let hay = format!("{} {} {} {}", s.id, s.name, s.group, p.library).to_lowercase();
            if !query.split_whitespace().all(|term| hay.contains(term)) {
                return None;
            }
            let lib = w.doc.book.libraries()[w.doc.book.library_of(&s.path)?].root.to_str()?.to_owned();
            let def = w.doc.book.symbol(&s.path)?;
            kxsdk::api::ops::check_graphic(placed, &def).ok()?;
            let reference = Reference { id: s.id.clone(), lib, revision: revision(&def)? };
            Some(GraphicCandidate { arg: serde_json::to_string(&reference).ok()?, label: format!("{} · {}", s.id, s.name), hint: format!("{} · {} · {}", p.library, s.group, reference.lib) })
        })
        .take(max)
        .collect()
}

pub fn redraw(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let (page, device, _, _, tag) = match selected_device(w) {
        Ok(it) => it,
        Err(e) => return no(w, e),
    };
    if w.doc.model(page).is_none_or(|m| m.kind.is_estimated() || m.kind.value != kxmodel::SheetKind::Electrical) {
        return no(w, "Bitte ein bestätigtes Elektroblatt wählen.");
    }
    let arg = arg.unwrap_or_default().trim();
    let reference = if arg.starts_with('{') {
        match serde_json::from_str::<Reference>(arg) {
            Ok(r) => Some(r),
            Err(_) => return no(w, "Ungültiger Symbolverweis."),
        }
    } else {
        None
    };
    let id = reference.as_ref().map_or(arg, |r| r.id.as_str());
    let index = w.doc.book.index();
    let prepared = w.doc.book.prepared();
    let mut matches = index.iter().zip(prepared.iter()).filter(|(s, p)| {
        s.id.eq_ignore_ascii_case(id)
            && !p.off
            && !p.principle
            && !p.aside
            && reference.as_ref().is_none_or(|r| w.doc.book.library_of(&s.path).is_some_and(|i| w.doc.book.libraries()[i].root.to_str() == Some(&r.lib)))
    });
    let Some((entry, _)) = matches.next() else { return no(w, format!("Grafik «{id}» fehlt in der gewählten Bibliothek oder ist deaktiviert. Die Zeichnung bleibt erhalten.")) };
    if matches.next().is_some() {
        return no(w, "Mehrere Quellen. Bitte die gewünschte Bibliothek wählen.");
    }
    let Some(def) = w.doc.book.current_definition(&entry.path) else { return no(w, format!("Grafik «{id}» nicht lesbar. Bitte Bibliothek prüfen.")) };
    if reference.as_ref().is_some_and(|r| revision(&def).as_ref() != Some(&r.revision))
        || entry.pins != def.pin_list()
        || entry.name != def.name
        || entry.kind != kxmodel::kindcode::kind_of(def.role, &def.family)
    {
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
