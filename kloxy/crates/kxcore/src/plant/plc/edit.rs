//! One undo step on the PLC hardware.

use super::catalog::{derived, plc_catalog};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxplc::{Catalog, PlcProject};

/// A step on the PLC hardware: `f` changes a copy of the data derived from the drawing; on success the drawing follows
/// (addresses, data points, removed cards) and what the drawing does not hold (jumpers, settings, signals) is kept in
/// the project file. One undo step with the sidecar; errors leave everything as it was.
pub(super) fn edit(w: &mut Workspace, f: impl FnOnce(&Catalog, &mut PlcProject) -> Result<String, String>) -> CommandOut {
    if !w.doc.is_open() || w.doc.ensure_kp().is_none() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let mut proj = d.proj.clone();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) if proj == d.proj => out(w, true, msg, vec![]),
        Ok(msg) => {
            w.doc.checkpoint();
            w.doc.mark_side();
            match crate::plant::plcnatdraw::apply(w, &cat, &d, &proj) {
                Ok(_) => {
                    w.doc.kp.as_mut().expect("ensure_kp: project file present").plc = proj;
                    let msg = match save_kp(w) {
                        Ok(()) => msg,
                        Err(e) => format!("{msg} {e}"),
                    };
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
    }
}
