//! Commands `sel.set` and `obj.text`: change the selection and edit the text of an object.

use super::args::{obj_of, stale};
use super::detail::field_label;
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::draw::tools::Tool;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::{ElementId, Field};

fn selected_unit_ids(w: &Workspace, obj: ElementId) -> bool {
    // the object belongs to the selection (itself or through its device)
    if w.view.selection().contains(&obj) {
        return true;
    }
    let Some(m) = w.doc.model(w.view.sel_page()) else { return false };
    m.device_of(obj).is_some_and(|g| g.members.iter().any(|i| w.view.selection().contains(i)))
}

/// `sel.set`: sets the selection (from device tree, object list, references).
pub fn sel_set(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(page) = get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) else { return out(w, false, "Blatt fehlt: blatt=N;ids=1,2,3 oder blatt=N;sym=S.", vec![]) };
    let ids: Vec<ElementId> = if let Some(sym) = get(&a, &["sym"]).and_then(|v| v.parse::<kxmodel::PlacementId>().ok()) {
        w.doc.locate_symbol(page, sym)
    } else {
        let Some(m) = w.doc.model(page) else { return out(w, false, format!("Blatt {page} gibt es nicht."), vec![]) };
        let raw: Vec<ElementId> = get(&a, &["ids"]).unwrap_or("").split(',').filter_map(obj_of).collect();
        m.expand_groups(&raw)
    };
    let ids: Vec<ElementId> = {
        let ok = w.doc.selectable(page);
        ids.into_iter().filter(|i| ok(*i)).collect()
    };
    if ids.is_empty() {
        return out(w, false, "Nichts zu wählen: das Objekt ist gesperrt oder steht nicht (mehr) auf dem Blatt.", vec![]);
    }
    w.set_tool(Tool::Select);
    w.select_ids(page, ids);
    w.set_view_page(page);
    let n = w.sel_units();
    out(w, true, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
}

/// `obj.text`: first line the object number, then the new text.
pub fn obj_text(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let raw = arg.unwrap_or("");
    let (head, text) = raw.split_once('\n').unwrap_or((raw, ""));
    let (num_part, sig) = head.split_once(';').unwrap_or((head, ""));
    let Some(obj) = obj_of(num_part) else { return out(w, false, "Objektnummer fehlt (erste Zeile).", vec![]) };
    if let Some(r) = stale(w, &parse_args(Some(sig)), false) {
        return r;
    }
    let page = w.view.sel_page();
    if w.view.selection().is_empty() || !selected_unit_ids(w, obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    let Some(m) = w.doc.model(page) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
    // a free text, or a field or pin text of a device
    let (free, field, old) = match m.what(obj) {
        kxmodel::What::Text(k) => (true, None, m.texts.get(*k).map(|t| t.text.clone())),
        _ => {
            let t = m.device_of(obj).and_then(|d| d.texts.iter().find(|t| t.id == obj)).filter(|t| t.field == Field::Pin || field_label(&t.field).is_some());
            (false, t.map(|t| t.field.clone()), t.map(|t| t.text.clone()))
        }
    };
    let Some(old) = old else { return out(w, false, "Dieser Text lässt sich hier nicht ändern.", vec![]) };
    if free && !w.doc.selectable(page)(obj) {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let tag = field == Some(Field::Tag);
    let mut text = if tag { text.replace('\n', " ").trim().to_string() } else { text };
    if tag {
        if text.is_empty() {
            return out(w, false, "Kennzeichen darf nicht leer sein.", vec![]);
        }
        if !text.starts_with(['-', '=', '+']) {
            text = w.doc.tag_text(&text);
        }
    } else if free && text.trim().is_empty() {
        return out(w, false, "Der Text darf nicht leer sein (Löschen: Entf).", vec![]);
    }
    if text == old {
        return out(w, true, "Text unverändert.", vec![]);
    }
    if let Err(e) = w.doc.edit(page, |s| kxsdk::ops::set_text(s, page, obj, &text)) {
        return out(w, false, e.to_string(), vec![]);
    }
    out(w, true, if tag { format!("Kennzeichen {text}") } else { "Text geändert.".to_string() }, vec![page])
}
