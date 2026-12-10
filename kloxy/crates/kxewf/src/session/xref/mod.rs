//! Contact mirror (Kontaktspiegel), coil ↔ contact links and interruption points.
//!
//! Format (verified on all 76 slots of the sample project):
//! * The coil's `Sym` holds one block per contact slot:
//!   `que <TYPE>_<n>` [`sym <contact Sym>`] `end`  (no `sym` = free slot).
//!   Main contacts use `L1_0`/`L2_0`/`L3_0`, all three pointing to the
//!   same 3-pole contact.
//! * On the coil's page every slot is an `sQue` object (`kind <TYPE>_<n>`,
//!   `que N`, text "/<contact lage>"). `N` is the position of the slot
//!   among all `que` blocks of SYMBOLS (global, 1..n).
//! * The contact's `Sym` has `sym <coil>`, its `Symb` has `ref <coil>`, its
//!   `sLge` shows "/<coil lage>".
//! * In library symbols the slot is `sQue kind <TYPE>_0` followed by `qPin`
//!   objects with the terminal numbers for that slot. On pages the pins are
//!   part of the drawing stream; `_0` slots (except L1..L3) are numbered.

mod breaks;
mod contacts;
mod slots;

pub use slots::{ext_with_pins, library_slots, master_of, numbered_slots, que_slots, slot_type, CARD_SLOT};
