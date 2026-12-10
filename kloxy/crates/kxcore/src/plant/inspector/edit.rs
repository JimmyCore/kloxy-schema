//! Commands `sel.set` and `obj.text`: change the selection and edit the text of an object.

use super::args::{obj_of, stale};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::draw::tools::Tool;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::ElementId;

fn selected_unit_ids(w: &Workspace, obj: ElementId) -> bool {
    // the object belongs to the selection (itself or through its device)
    if w.view.selection().contains(&obj) {
        return true;
    }
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(w.view.sel_page())) else { return false };
    m.device_of(obj).is_some_and(|g| g.members.iter().any(|i| w.view.selection().contains(i)))
}

/// `sel.set`: sets the selection (from device tree, object list, references).
pub fn sel_set(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(page) = get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) else { return out(w, false, "Blatt fehlt: blatt=N;ids=1,2,3 oder blatt=N;sym=S.", vec![]) };
    let ids: Vec<ElementId> = if let Some(sym) = get(&a, &["sym"]).and_then(|v| v.parse::<kxmodel::PlacementId>().ok()) {
        w.doc.locate_symbol(page, sym)
    } else {
        if w.doc.session.as_ref().and_then(|s| s.doc(page)).is_none() {
            return out(w, false, format!("Blatt {page} gibt es nicht."), vec![]);
        }
        let raw: Vec<ElementId> = get(&a, &["ids"]).unwrap_or("").split(',').filter_map(obj_of).collect();
        w.doc.session.as_ref().map(|s| s.expand_groups(page, &raw)).unwrap_or_default()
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
    let (kind, old) = {
        let Some(o) = w.doc.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.obj(obj)) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
        let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
        (kxewf::model::kind_name(&m, obj), o.text().unwrap_or_default())
    };
    let editable = matches!(kind.as_str(), "sKen" | "sBez" | "sOrt" | "sTx1" | "sTx2" | "sTx3" | "sTx4" | "sLge" | "sAns") || kind == "Text";
    if !editable {
        return out(w, false, "Dieser Text lässt sich hier nicht ändern.", vec![]);
    }
    if !w.doc.selectable(page)(obj) && kind == "Text" {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let mut text = if kind == "sKen" { text.replace('\n', " ").trim().to_string() } else { text };
    if kind == "sKen" {
        if text.is_empty() {
            return out(w, false, "Kennzeichen darf nicht leer sein.", vec![]);
        }
        if !text.starts_with(['-', '=', '+']) {
            text = w.doc.session.as_ref().expect("sheet open: exec_arg checks is_open before every command").tag_text(&text);
        }
    } else if kind == "Text" && text.trim().is_empty() {
        return out(w, false, "Der Text darf nicht leer sein (Löschen: Entf).", vec![]);
    }
    if text == old {
        return out(w, true, "Text unverändert.", vec![]);
    }
    w.doc.checkpoint();
    if let Err(e) = kxsdk::ops::set_text(w.doc.session.as_mut().expect("sheet open: exec_arg checks is_open before every command"), page, obj, &text) {
        w.doc.drop_checkpoint();
        return out(w, false, e.to_string(), vec![]);
    }
    w.doc.touch(page);
    out(w, true, if kind == "sKen" { format!("Kennzeichen {text}") } else { "Text geändert.".to_string() }, vec![page])
}
