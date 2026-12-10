//! Commands `obj.pos` and `obj.size`: position and frame of the selection.

use super::args::{obj_of, opt_num, stale};
use crate::base::args::{get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::ElementId;
use kxsdk::geom::prim_bbox;
use std::collections::BTreeSet;

/// `obj.pos`: `x=…;y=…`: lower left corner of the selection; what is missing stays.
pub fn obj_pos(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (x, y) = match (opt_num(&a, &["x"], "Position x"), opt_num(&a, &["y"], "Position y")) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if x.is_none() && y.is_none() {
        return out(w, false, "Position fehlt: x=…;y=….", vec![]);
    }
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return out(w, false, "Nichts gewählt.", vec![]);
    }
    let items = w.doc.page_items(page);
    let sel: BTreeSet<ElementId> = w.sel_ids().into_iter().collect();
    let mut bb: Option<[f64; 4]> = None;
    for it in items.iter() {
        if it.obj.map(|o| sel.contains(&o)).unwrap_or(false) {
            let b = prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) {
                bb = Some(match bb {
                    Some(c) => [c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])],
                    None => b,
                });
            }
        }
    }
    let Some(bb) = bb else { return out(w, false, "Die Auswahl hat keine Lage.", vec![]) };
    let d = [x.map(|v| v - bb[0]).unwrap_or(0.0), y.map(|v| v - bb[1]).unwrap_or(0.0)];
    if d[0].abs() < 1e-9 && d[1].abs() < 1e-9 {
        return out(w, true, "Position unverändert.", vec![]);
    }
    if d[0].abs() > 1e5 || d[1].abs() > 1e5 {
        return out(w, false, "Die Position liegt weit ausserhalb des Blatts.", vec![]);
    }
    let moved = w.sel_ids();
    w.doc.checkpoint();
    w.doc.move_following(page, &moved, d);
    w.select_ids(page, moved);
    w.doc.touch(page);
    out(w, true, format!("Verschoben um {} / {} pt.", (d[0] * 100.0).round() / 100.0, (d[1] * 100.0).round() / 100.0), vec![page])
}

/// `obj.size`: `obj=N;b=…;h=…` (width, height; at least 1).
pub fn obj_size(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(obj) = get(&a, &["obj"]).and_then(obj_of) else { return out(w, false, "Objektnummer fehlt: obj=N.", vec![]) };
    if let Some(r) = stale(w, &a, false) {
        return r;
    }
    let (b, h) = match (opt_num(&a, &["b", "w"], "Breite"), opt_num(&a, &["h"], "Höhe")) {
        (Ok(b), Ok(h)) => (b, h),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if b.is_none() && h.is_none() {
        return out(w, false, "Breite oder Höhe fehlt: b=…;h=….", vec![]);
    }
    if b.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) || h.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) {
        return out(w, false, "Grösse: 1 bis 10000 pt.", vec![]);
    }
    let page = w.view.sel_page();
    if !w.view.selection().contains(&obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    if !w.doc.selectable(page)(obj) {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let Some(r) = w.doc.session.as_ref().and_then(|s| s.obj_rect(page, obj)) else { return out(w, false, "Dieses Objekt hat keinen Rahmen.", vec![]) };
    let new = [r[0], r[1], b.unwrap_or(r[2]), h.unwrap_or(r[3])];
    if new == r {
        return out(w, true, "Grösse unverändert.", vec![]);
    }
    w.doc.checkpoint();
    if !w.doc.session.as_mut().expect("sheet open: exec_arg checks is_open before every command").set_obj_rect(page, obj, new) {
        w.doc.drop_checkpoint();
        return out(w, false, "Die Grösse liess sich nicht ändern.", vec![]);
    }
    w.doc.touch(page);
    out(w, true, "Grösse geändert.", vec![page])
}
