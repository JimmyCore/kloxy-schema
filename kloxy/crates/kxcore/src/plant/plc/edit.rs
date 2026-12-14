//! One undo step on the PLC hardware.

use super::catalog::{derived, plc_catalog};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxplc::{Catalog, PlcProject};

/// What stays of a step on the PLC: the record of what the drawing does not hold, and the seats of the cards as the
/// drawing now has them (a card of the station data that has none yet gets its seat here).
fn keep_record(w: &mut Workspace, cat: &Catalog, before: (&kxplant::plc::native::Derived, &kxmodel::Devices), proj: &PlcProject) {
    let stored = w.doc.plc_record();
    w.doc.put_plc_record(kxplc::record::record_of(proj, &stored));
    sync_seats(w, cat, Some(before));
}

/// Gives every card the drawing has its seat (the CPU or holder it sits in, its slot within it); the seats of the cards
/// `before` had that are gone now go too. Part of the running step.
pub(crate) fn sync_seats(w: &mut Workspace, cat: &Catalog, before: Option<(&kxplant::plc::native::Derived, &kxmodel::Devices)>) {
    let (devs, Some(now)) = (w.doc.devices(), derived(w, cat)) else { return };
    let cards = |d: &kxplant::plc::native::Derived, devs: &kxmodel::Devices| -> Vec<kxmodel::DeviceId> {
        d.proj.stations.iter().flat_map(|st| st.modules.iter().filter_map(|m| devs.device_of(m.sym?).map(|x| x.id))).collect()
    };
    let mut touched = cards(&now, &devs);
    touched.extend(before.map(|b| cards(b.0, b.1)).unwrap_or_default());
    w.doc.put_seats(&touched, &kxplant::plc::native::seats_of(&devs, cat, &now));
}

/// The cards that sit in another station or slot in `after` than in `before`.
fn moved_cards(before: &kxplant::plc::native::Derived, after: &PlcProject, devs: &kxmodel::Devices) -> Vec<kxmodel::DeviceId> {
    let place = |p: &PlcProject| -> Vec<(kxmodel::PlacementId, u32, u16)> { p.stations.iter().flat_map(|st| st.modules.iter().filter_map(move |m| Some((m.sym?, st.id, m.slot)))).collect() };
    let was = place(&before.proj);
    place(after).into_iter().filter(|n| was.iter().any(|o| o.0 == n.0 && (o.1, o.2) != (n.1, n.2))).filter_map(|n| devs.device_of(n.0).map(|d| d.id)).collect()
}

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
    let devs_before = w.doc.devices();
    match f(&cat, &mut proj) {
        Err(e) => out(w, false, e, vec![]),
        Ok(msg) if proj == d.proj => out(w, true, msg, vec![]),
        Ok(msg) => {
            w.doc.checkpoint();
            w.doc.mark_side();
            // a card that changes its slot is read from its new address, not from the seat it had
            let moved = moved_cards(&d, &proj, &devs_before);
            w.doc.put_seats(&moved, &[]);
            match crate::plant::plcnatdraw::apply(w, &cat, &d, &proj) {
                Ok(_) => {
                    keep_record(w, &cat, (&d, &devs_before), &proj);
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
