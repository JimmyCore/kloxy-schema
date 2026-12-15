//! The PLC record and the seats of the cards: part of the project of the open kloxy schematic.

use crate::workspace::Document;
use kxmodel::PlcRecord;

impl Document {
    /// What the project keeps of its PLC besides the drawing and the seats, with the controllers of the I/O list.
    pub fn plc_record(&self) -> PlcRecord {
        self.kloxy.as_ref().and_then(|k| k.plc().cloned()).unwrap_or_default()
    }
}
