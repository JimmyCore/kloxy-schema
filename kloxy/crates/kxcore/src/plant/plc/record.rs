//! The PLC record and the seats of the cards, on either store: the project file next to an EWF schematic, the project
//! of a kloxy schematic.

use crate::workspace::Document;
use kxmodel::PlcRecord;
use kxsdk::project::sidecar::Seat;

impl Document {
    /// What the project keeps of its PLC besides the drawing and the seats, with the controllers of the I/O list.
    pub fn plc_record(&self) -> PlcRecord {
        match (&self.session, &self.kloxy) {
            (Some(_), _) => self.kp.as_ref().map(|k| PlcRecord { controllers: k.controllers.clone(), ..k.plc.clone() }).unwrap_or_default(),
            (None, Some(k)) => k.plc().cloned().unwrap_or_default(),
            _ => PlcRecord::default(),
        }
    }

    /// Replaces the record inside the running step; `false` when it was the same. An EWF project keeps it in its project
    /// file, which the caller saves.
    pub(crate) fn put_plc_record(&mut self, rec: PlcRecord) -> bool {
        match (&self.session, self.kloxy.as_mut()) {
            (Some(_), _) => {
                let Some(kp) = self.kp.as_mut() else { return false };
                let before = (kp.plc.clone(), kp.controllers.clone());
                kp.controllers = rec.controllers.clone();
                kp.plc = PlcRecord { controllers: vec![], ..rec };
                before != (kp.plc.clone(), kp.controllers.clone())
            }
            (None, Some(k)) => k.set_plc(rec),
            _ => false,
        }
    }

    /// Plugs the cards of `now` into their slots inside the running step: the seats of the cards in `touched` become
    /// exactly those of `now`, all other seats stay.
    pub(crate) fn put_seats(&mut self, touched: &[kxmodel::DeviceId], now: &[Seat]) {
        match (&self.session, self.kloxy.as_mut()) {
            (Some(_), _) => {
                if let Some(kp) = self.kp.as_mut() {
                    kp.seats.retain(|s| !touched.contains(&s.card));
                    kp.seats.extend(now.iter().cloned());
                }
            }
            (None, Some(k)) => {
                for card in touched.iter().chain(now.iter().map(|s| &s.card)) {
                    let at = now.iter().find(|s| s.card == *card).map(|s| (s.carrier, s.slot.as_str()));
                    let _ = k.set_seat(*card, at);
                }
            }
            _ => {}
        }
    }
}
