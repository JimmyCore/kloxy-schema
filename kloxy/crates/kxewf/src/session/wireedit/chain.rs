//! Chains of wire segments: finding them, their ends, re-routing a whole chain.

use super::geometry::*;
use super::plan::WireEdit;
use crate::session::Session;

impl Session {
    /// Lines passing through (or ending at) `p`.
    pub fn lines_through(&self, num: i64, p: P) -> Vec<kxmodel::ElementId> {
        self.fabric(num).map(|f| f.lines_through(p)).unwrap_or_default()
    }

    /// The whole wire run ("Leitungszug") that line `id` belongs to: all segments joined at plain bends (exactly two line
    /// ends, no device connection, no junction dot, no branch on the bend).
    pub fn wire_chain(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        self.fabric(num).map(|f| f.chain(id)).unwrap_or_default()
    }

    /// Like `wire_chain`, with places in the object list (for the plans of the wire handles, which work with places).
    pub fn wire_chain_slots(&self, num: i64, idx: usize) -> Vec<usize> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let Some(id) = doc.ids_at(&[idx]).first().copied() else { return vec![] };
        doc.slots_of(&self.wire_chain(num, id))
    }

    /// The two open ends of a wire run (None for a closed loop).
    pub fn chain_ends(&self, num: i64, chain: &[kxmodel::ElementId]) -> Option<(P, P)> {
        self.fabric(num)?.chain_ends(chain)
    }

    /// Lays the wire run again between its two ends with `route` (eckig / direkt / 45° / automatisch).
    pub fn plan_reroute_chain(&self, num: i64, chain: &[kxmodel::ElementId], route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        self.fabric(num)?.plan_reroute(chain, route)
    }
}
