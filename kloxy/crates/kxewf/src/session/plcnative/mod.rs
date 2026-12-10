//! EWF's own PLC representation (measured on a real customer schematic):
//!
//! * card = main symbol `MMod_D` with tag and type;
//! * one row `lMod_NNN` per channel (NNN = channel), `mod` = card, `sym` = box;
//! * box in the field schematic `LAbb_inp`, `sym` = row; both carry the same tag (the card's) and the same
//!   texts: `txt` address (`AS2.Slot11.DI00`), `tx1` data point, `tx2` plant, `tx3` description, `ans` terminals;
//! * CPU, carrier and plug-in cards are ordinary main symbols with a type (`MMod_K`, `MGer_*`).
//!
//! `read` reads this representation; `edit` changes it.
//!

mod edit;
mod read;

pub use read::{parse_address, set_ans, text_key, NatBox, NatCard, NatChannel, NatDevice, NativePlc, SYM_ORDER, TEXT_KEYS, TEXT_NAMES};
