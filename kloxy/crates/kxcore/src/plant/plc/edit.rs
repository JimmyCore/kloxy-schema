//! One undo step on the PLC hardware.

use super::catalog::{derived, plc_catalog};
use super::step::{moved_cards, plan, run};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxplc::{Catalog, PlcProject};

/// A step on the PLC hardware: `f` changes a copy of the data derived from the drawing; on success the drawing follows
/// (addresses, data points, removed cards) and what the drawing does not hold (jumpers, settings, signals) is kept in
/// the project. One undo step with the record; errors leave everything as it was.
pub(super) fn edit(w: &mut Workspace, f: impl FnOnce(&Catalog, &mut PlcProject) -> Result<String, String>) -> CommandOut {
    if !w.doc.is_open() || (w.doc.session.is_some() && w.doc.ensure_kp().is_none()) {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let cat = plc_catalog();
    let Some(d) = derived(w, &cat) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
    let mut proj = d.proj.clone();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) if proj == d.proj => out(w, true, msg, vec![]),
        Ok(msg) => {
            let stored = w.doc.plc_record();
            let record = kxplc::record::record_of(&proj, &stored);
            let moved = moved_cards(&d, &proj, &w.doc.devices());
            let plan = plan(w, &d, Some(record), &moved);
            let page = w.doc.page_nums().first().copied().unwrap_or(1);
            let slot_ref = w.doc.book.find(kxsdk::library::plc::SLOT_REF).map(|e| e.path.clone()).and_then(|p| w.doc.book.symbol(&p));
            let done = run(w, page, &plan, &moved, |s, plan| {
                kxplant::plc::ewf::apply(s, &plan.cat, &d, &proj)?;
                let now = plan.derive(s);
                kxplant::plc::ewf::sync_slot_refs(s, &plan.cat, &now, slot_ref.as_deref());
                Ok(())
            });
            match done {
                Ok(()) => {
                    let msg = match save_kp(w) {
                        Ok(()) => msg,
                        Err(e) => format!("{msg} {e}"),
                    };
                    invalidate(w);
                    out(w, true, msg, vec![])
                }
                Err(e) => out(w, false, e, vec![]),
            }
        }
    }
}
