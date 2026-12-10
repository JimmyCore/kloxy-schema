//! Chains of wire segments: finding them, their ends, re-routing a whole chain.

use super::geometry::*;
use super::plan::WireEdit;
use crate::session::Session;
use std::collections::BTreeSet;

impl Session {
    /// Lines passing through (or ending at) `p`.
    pub fn lines_through(&self, num: i64, p: P) -> Vec<kxmodel::ElementId> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let v: Vec<usize> = (0..doc.objects.len()).filter(|i| line_of(doc, *i).map(|l| on_segment(p, [l[0], l[1]], [l[2], l[3]], 0.5)).unwrap_or(false)).collect();
        doc.ids_at(&v)
    }

    /// The whole wire run ("Leitungszug") that line `idx` belongs to: all
    /// segments joined at plain bends (exactly two line ends, no device
    /// connection, no junction dot, no branch on the bend).
    pub fn wire_chain(&self, num: i64, id: kxmodel::ElementId) -> Vec<kxmodel::ElementId> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let Some(idx) = doc.slot_of(id.as_u32()) else { return vec![] };
        doc.ids_at(&self.wire_chain_slots(num, idx))
    }

    /// Like `wire_chain`, with places in the object list (for the plans of the wire handles, which work with places).
    pub fn wire_chain_slots(&self, num: i64, idx: usize) -> Vec<usize> {
        let Some(doc) = self.doc(num) else { return vec![] };
        if line_of(doc, idx).is_none() {
            return vec![];
        }
        let mut seen: BTreeSet<usize> = BTreeSet::new();
        let mut todo = vec![idx];
        while let Some(i) = todo.pop() {
            if !seen.insert(i) {
                continue;
            }
            let Some(l) = line_of(doc, i) else { continue };
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                if !plain_bend(doc, p) {
                    continue;
                }
                for (j, _) in ends_at(doc, p, Some(i)) {
                    if !seen.contains(&j) {
                        todo.push(j);
                    }
                }
            }
        }
        seen.into_iter().collect()
    }

    /// The two open ends of a wire run (None for a closed loop).
    pub fn chain_ends(&self, num: i64, chain: &[kxmodel::ElementId]) -> Option<(P, P)> {
        let doc = self.doc(num)?;
        let mut pts: Vec<(P, usize)> = Vec::new();
        for i in doc.slots_of(chain) {
            let l = line_of(doc, i)?;
            for p in [[l[0], l[1]], [l[2], l[3]]] {
                match pts.iter_mut().find(|(q, _)| same(*q, p)) {
                    Some((_, n)) => *n += 1,
                    None => pts.push((p, 1)),
                }
            }
        }
        let ends: Vec<P> = pts.into_iter().filter(|(_, n)| *n == 1).map(|(p, _)| p).collect();
        (ends.len() == 2).then(|| (ends[0], ends[1]))
    }

    /// Lays the wire run again between its two ends with `route`
    /// (eckig / direkt / 45° / automatisch).
    pub fn plan_reroute_chain(&self, num: i64, chain: &[kxmodel::ElementId], route: &dyn Fn(P, P) -> Vec<P>) -> Option<WireEdit> {
        let (a, b) = self.chain_ends(num, chain)?;
        let mut e = WireEdit { style_from: chain.first().copied(), remove: chain.to_vec(), ..Default::default() };
        for s in route(a, b).windows(2) {
            if !same(s[0], s[1]) {
                e.add.push([s[0][0], s[0][1], s[1][0], s[1][1]]);
            }
        }
        Some(e)
    }
}
