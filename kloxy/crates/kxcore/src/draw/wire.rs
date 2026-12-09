//! Answers to inputs for the bridge: large fields that did not change since the last answer come empty.

use crate::draw::tools::InputOut;
use kxewf::draw::P;
use serde::Serialize;

/// Answer to an input for the bridge: large fields that did not change since the last answer
/// (selection, anchor points, grips, while dragging the hidden objects) come empty and are listed in
/// `same`; the UI (`core.input` in `ipc.ts`) fills them in from its last answer. Dragging a block that is
/// 1.5 instead of 8.6 kB per move. Fields are only left out when the UI has the last answer (`have`).
#[derive(Serialize)]
pub struct InputWire {
    /// number of this answer (from 1)
    pub seq: u64,
    /// fields that are the same as in answer `have` and therefore come empty
    pub same: Vec<&'static str>,
    #[serde(flatten)]
    pub out: InputOut,
}

/// What the last answer carried in large fields.
#[derive(Default)]
pub struct InputSent {
    seq: u64,
    selection: Vec<kxmodel::ElementId>,
    grips: Vec<(P, u8)>,
    handles: Vec<(P, u8)>,
    hidden: Option<Vec<kxmodel::ElementId>>,
}

/// Empties a field if it is the same as last sent (and not empty); else remembers it as last sent.
fn strip<T: Clone + PartialEq>(base: bool, name: &'static str, same: &mut Vec<&'static str>, sent: &mut Vec<T>, cur: &mut Vec<T>) {
    if base && !cur.is_empty() && sent == cur {
        cur.clear();
        same.push(name);
    } else {
        *sent = cur.clone();
    }
}

impl InputSent {
    /// The answer for the bridge; `have` is the number of the last answer the UI received (0: none).
    pub fn wire(&mut self, mut out: InputOut, have: u64) -> InputWire {
        let base = have != 0 && have == self.seq;
        let mut same = Vec::new();
        strip(base, "selection", &mut same, &mut self.selection, &mut out.selection);
        strip(base, "grips", &mut same, &mut self.grips, &mut out.grips);
        strip(base, "handles", &mut same, &mut self.handles, &mut out.handles);
        // hidden objects only from drag to drag; without a drag in the last answer there is nothing to fill in
        match out.drag.as_mut() {
            Some(d) => {
                let mut sent = self.hidden.take().unwrap_or_default();
                strip(base, "drag.hidden", &mut same, &mut sent, &mut d.hidden);
                self.hidden = Some(sent);
            }
            None => self.hidden = None,
        }
        self.seq += 1;
        InputWire { seq: self.seq, same, out }
    }
}
