//! One undo step on the PLC hardware.

use super::catalog::{derived, plc_catalog};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxplc::{Catalog, PlcProject};

/// A step on the PLC hardware: undo point with sidecar, `f` on a copy, on success take it over and
/// save. Errors leave everything as it was.
pub(super) fn edit(w: &mut Workspace, f: impl FnOnce(&Catalog, &mut PlcProject) -> Result<String, String>) -> CommandOut {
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
                match crate::plant::plcnatdraw::apply(w, &cat, &d, &proj) {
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
    let before = w.doc.kp.as_ref().expect("ensure_kp: project file present").plc.clone();
    let mut proj = before.clone();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) => {
            if proj == before {
                return out(w, true, msg, vec![]);
            }
            w.doc.checkpoint();
            w.doc.mark_side();
            w.doc.kp.as_mut().expect("ensure_kp: project file present").plc = proj;
            let mut msg = msg;
            if let Err(e) = save_kp(w) {
                msg = format!("{msg} {e}");
            }
            // drawn PLC symbols follow the data (texts, addresses, references)
            let n = crate::plant::plcdraw::sync(w);
            if n > 0 {
                msg = format!("{msg} Schema nachgeführt.");
            }
            invalidate(w);
            out(w, true, msg, vec![])
        }
    }
}
