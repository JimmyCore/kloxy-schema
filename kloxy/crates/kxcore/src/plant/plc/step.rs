//! One undo step on the PLC of the open project, whichever its format: the drawing changes through the operations of the
//! model, and the record and the seats follow in the same step.

use super::catalog::plc_catalog;
use crate::workspace::{Document, Workspace};
use kxmodel::edit::{EditError, Schematic};
use kxmodel::{DeviceId, Devices, PlcRecord};
use kxplant::plc::native::{derive_with, read_model, seats_of, Derived};
use kxplc::Catalog;
use kxsdk::project::sidecar::Seat;

/// What a step on the PLC starts from and keeps.
pub(crate) struct Plan {
    pub cat: Catalog,
    /// the record the step leaves
    pub record: PlcRecord,
    /// the seats the step starts from, without those of the cards it moves
    pub seats: Vec<Seat>,
    /// the cards the PLC data has before the step
    pub before: Vec<DeviceId>,
    /// symbols whose texts on the sheet are older than the data (only an EWF project has them): they show the data again
    pub stale: Vec<kxmodel::PlacementId>,
    /// how many texts the step brought up to date
    pub shown: std::cell::Cell<usize>,
}

impl Plan {
    /// The PLC data as the drawing of `s` shows it now, with the record and seats of the plan.
    pub(crate) fn derive(&self, s: &dyn Schematic) -> Derived {
        let devs = s.devices();
        derive_with(&devs, &read_model(&devs), &self.cat, &self.record, &self.seats)
    }

    /// The cards that came or stayed, and the seat of each now.
    fn seats_now(&self, s: &dyn Schematic) -> (Vec<DeviceId>, Vec<Seat>) {
        let devs = s.devices();
        let now = derive_with(&devs, &read_model(&devs), &self.cat, &self.record, &self.seats);
        let mut touched = cards(&now, &devs);
        touched.extend(self.before.iter().copied());
        (touched, seats_of(&devs, &self.cat, &now))
    }
}

/// The devices of the cards of `d`.
pub(crate) fn cards(d: &Derived, devs: &Devices) -> Vec<DeviceId> {
    d.proj.stations.iter().flat_map(|st| st.modules.iter().filter_map(|m| devs.device_of(m.sym?).map(|x| x.id))).collect()
}

/// The cards that sit in another station or slot in `after` than in `before`.
pub(crate) fn moved_cards(before: &Derived, after: &kxplc::PlcProject, devs: &Devices) -> Vec<DeviceId> {
    let place = |p: &kxplc::PlcProject| -> Vec<(kxmodel::PlacementId, u32, u16)> { p.stations.iter().flat_map(|st| st.modules.iter().filter_map(move |m| Some((m.sym?, st.id, m.slot)))).collect() };
    let was = place(&before.proj);
    place(after).into_iter().filter(|n| was.iter().any(|o| o.0 == n.0 && (o.1, o.2) != (n.1, n.2))).filter_map(|n| devs.device_of(n.0).map(|d| d.id)).collect()
}

/// The plan for a step that leaves the record as it is (or sets `record`), starting from the PLC data `before`; `moved`
/// are the cards the step moves.
pub(crate) fn plan(w: &Workspace, before: &Derived, record: Option<PlcRecord>, moved: &[DeviceId]) -> Plan {
    let devs = w.doc.devices();
    Plan {
        cat: plc_catalog(),
        record: record.unwrap_or_else(|| w.doc.plc_record()),
        seats: w.doc.seats().into_iter().filter(|s| !moved.contains(&s.card)).collect(),
        before: cards(before, &devs),
        stale: before.mismatches.iter().map(|m| m.sym).collect(),
        shown: std::cell::Cell::new(0),
    }
}

/// Runs `body` on the schematic as one undo step, then sets the record and the seats
/// of the cards as the drawing has them. An error takes everything back.
pub(crate) fn run<T>(w: &mut Workspace, page: i64, plan: &Plan, moved: &[DeviceId], body: impl FnOnce(&mut dyn Schematic, &Plan) -> Result<T, String>) -> Result<T, String> {
    run_in(w, page, plan, moved, true, body)
}

/// Like [`run`] inside a step that is open already (on EWF: the checkpoint of the caller): no step of its own.
pub(crate) fn run_nested<T>(w: &mut Workspace, page: i64, plan: &Plan, moved: &[DeviceId], body: impl FnOnce(&mut dyn Schematic, &Plan) -> Result<T, String>) -> Result<T, String> {
    run_in(w, page, plan, moved, false, body)
}

fn run_in<T>(w: &mut Workspace, page: i64, plan: &Plan, moved: &[DeviceId], own_step: bool, body: impl FnOnce(&mut dyn Schematic, &Plan) -> Result<T, String>) -> Result<T, String> {
    let r = if w.doc.session.is_some() { run_ewf(&mut w.doc, plan, moved, own_step, body) } else { run_kloxy(&mut w.doc, page, plan, moved, body) };
    match r {
        Ok(v) => {
            w.doc.touch_all();
            w.follow_reset();
            Ok(v)
        }
        Err(e) => {
            w.tool.set_locked_click(None);
            Err(e)
        }
    }
}

fn run_ewf<T>(doc: &mut Document, plan: &Plan, moved: &[DeviceId], own_step: bool, body: impl FnOnce(&mut dyn Schematic, &Plan) -> Result<T, String>) -> Result<T, String> {
    if own_step {
        doc.checkpoint();
    }
    doc.mark_side();
    doc.put_seats(moved, &[]);
    let s = doc.session.as_mut().ok_or("Kein Schema geöffnet.")?;
    let tx = s.begin();
    match body(s, plan) {
        Ok(v) => {
            plan.shown.set(plan.stale.iter().map(|m| s.plc_show_sym_texts(*m)).sum());
            let (touched, now) = plan.seats_now(s);
            doc.put_plc_record(plan.record.clone());
            doc.put_seats(&touched, &now);
            // the project file next to the EWF project keeps the seats and the record
            let _ = crate::plant::io::save_kp_of(doc);
            Ok(v)
        }
        Err(e) => {
            if let Some(s) = doc.session.as_mut() {
                tx.rollback(s);
            }
            if own_step {
                doc.rollback();
            }
            Err(e)
        }
    }
}

fn run_kloxy<T>(doc: &mut Document, page: i64, plan: &Plan, moved: &[DeviceId], body: impl FnOnce(&mut dyn Schematic, &Plan) -> Result<T, String>) -> Result<T, String> {
    let edited = doc.edit_kloxy(page, false, |k| {
        for card in moved {
            k.set_seat(*card, None)?;
        }
        let v = body(k, plan).map_err(EditError::Refused)?;
        let (touched, now) = plan.seats_now(k);
        k.set_plc(plan.record.clone());
        for card in &touched {
            let at = now.iter().find(|s| s.card == *card).map(|s| (s.carrier, s.slot.as_str()));
            k.set_seat(*card, at)?;
        }
        Ok(v)
    });
    edited.map(|e| e.value).map_err(String::from)
}
