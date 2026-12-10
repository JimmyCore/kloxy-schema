//! Hover in the select tool: ends of the wire, connections of the device (open or used) and one line of information.

use super::linetool::{same, LineMark};
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use std::cell::RefCell;

/// Last computed hover information: page, revision, objects, marks, text.
pub(crate) type HoverCache = RefCell<Option<(i64, u64, Vec<kxmodel::ElementId>, Vec<LineMark>, Option<String>)>>;

impl Workspace {
    /// Hover information in the select tool: marks (ends of the wire, connections of the device) and one line of text.
    /// The answer stays while page, revision and objects are the same (the pointer moves over the same object).
    pub(crate) fn hover_info(&self, page: i64, ids: &[kxmodel::ElementId]) -> (Vec<LineMark>, Option<String>) {
        // a group of more than a few hundred objects is no device and no wire
        if ids.is_empty() || ids.len() > 400 {
            return (vec![], None);
        }
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((p, g, i, marks, text)) = self.tool.caches.hover.borrow().as_ref() {
            if *p == page && *g == gen && i.as_slice() == ids {
                return (marks.clone(), text.clone());
            }
        }
        let (marks, text) = self.hover_compute(page, ids);
        *self.tool.caches.hover.borrow_mut() = Some((page, gen, ids.to_vec(), marks.clone(), text.clone()));
        (marks, text)
    }

    fn hover_compute(&self, page: i64, ids: &[kxmodel::ElementId]) -> (Vec<LineMark>, Option<String>) {
        let (Some(m), Some(g)) = (self.doc.session.as_ref().and_then(|s| s.model(page)), self.wire_geom(page)) else { return (vec![], None) };
        let mut marks = Vec::new();
        // a wire or a run of wires: the ends of the run (points that touch only one piece of it), open or connected
        // (another wire end, a junction or a connection on it), and the length
        let segs: Vec<[f64; 4]> = ids
            .iter()
            .filter_map(|i| match m.what(*i) {
                kxmodel::What::Wire(k) => m.wires.get(*k).map(|w| [w.a[0], w.a[1], w.b[0], w.b[1]]),
                _ => None,
            })
            .collect();
        if !segs.is_empty() && segs.len() == ids.len() {
            let mut open = 0;
            let mut len = 0.0;
            for s in &segs {
                len += ((s[2] - s[0]).powi(2) + (s[3] - s[1]).powi(2)).sqrt();
                for p in [[s[0], s[1]], [s[2], s[3]]] {
                    let in_chain = segs.iter().filter(|t| same([t[0], t[1]], p) || same([t[2], t[3]], p)).count();
                    if in_chain > 1 {
                        continue;
                    }
                    // a T without a junction (the end lies in the middle of another wire) is not connected, as in the nets
                    let joined = g.wire_ends_at(p) > 1 || g.has_dot(p) || g.pins_at(p) > 0;
                    open += !joined as usize;
                    marks.push(LineMark { p, kind: if joined { "end_joined" } else { "end_open" } });
                }
            }
            let text = format!("Leitung, {} pt{}", kxewf::num::fmt_num((len * 10.0).round() / 10.0), if open > 0 { ", offenes Ende" } else { "" });
            return (marks, Some(text));
        }
        // a device: connections (used if a wire touches them or a second connection lies on them) and tag
        let (mut pins, mut joined, mut tag) = (0usize, 0usize, String::new());
        let mut syms: std::collections::BTreeSet<kxmodel::PlacementId> = Default::default();
        for &id in ids {
            let Some(d) = m.device_of(id) else { continue };
            match m.what(id) {
                kxmodel::What::Device { part: kxmodel::DevPart::Text(kxmodel::Field::Pin), .. } => {
                    let Some(pin) = d.pins.iter().find(|p| p.id == id) else { continue };
                    let p = pin.at;
                    // the connection itself is in the graph if it belongs to a symbol (it carries the reference of its device)
                    let sym = d.placement;
                    let own = sym.is_some() as usize;
                    syms.extend(sym);
                    let conn = g.wire_ends_at(p) + g.wires_through(p) > 0 || g.pins_at(p) > own;
                    pins += 1;
                    joined += conn as usize;
                    marks.push(LineMark { p, kind: if conn { "pin_joined" } else { "pin_open" } });
                }
                kxmodel::What::Device { part: kxmodel::DevPart::Text(kxmodel::Field::Tag), .. } if tag.is_empty() => tag = d.tag(),
                _ => {}
            }
        }
        if pins == 0 {
            return (vec![], None);
        }
        // a group of several devices carries no single tag
        let name = if syms.len() > 1 {
            format!("{} Geräte", syms.len())
        } else if tag.is_empty() {
            "Gerät".to_string()
        } else {
            tag
        };
        (marks, Some(format!("{name}, {joined} von {pins} Anschlüssen belegt")))
    }

    /// Wire tool: the connections of the device near the pointer (open or used), even before the snap grabs one of them.
    /// So approaching shows where the terminals of a motor are. Wires do not count (they are often closer).
    pub(crate) fn device_pins_near(&mut self, page: i64, raw: P, tol: f64) -> Vec<LineMark> {
        let reach = self.doc.snap_reach(tol) * 1.5;
        let Some((o, _)) = self.doc.device_near(page, raw, reach, false) else { return vec![] };
        let ids = self.doc.session.as_ref().map(|s| s.expand_groups(page, &[o])).unwrap_or_default();
        let (marks, _) = self.hover_info(page, &ids);
        marks.into_iter().filter(|m| m.kind.starts_with("pin_")).collect()
    }
}

impl Document {
    /// The nearest selectable object that is no wire, at most `reach` away: object and distance. `texts`: texts count too
    /// (tags, connection names; for click and hover), else only strokes and areas (connections of a device in the
    /// wire tool). First the distance, then the kind: the costly check only for candidates in reach.
    pub(crate) fn device_near(&mut self, page: i64, p: P, reach: f64, texts: bool) -> Option<(kxmodel::ElementId, f64)> {
        let (items, grid) = self.page_hits(page);
        let m = self.session.as_ref().and_then(|s| s.model(page))?;
        let ok = self.selectable(page);
        let mut best: Option<(kxmodel::ElementId, f64)> = None;
        for it in crate::base::geometry::near(&items, &grid, p, reach) {
            let Some(o) = it.obj else { continue };
            if !texts && !matches!(it.prim, kxewf::draw::Prim::Path { .. }) {
                continue;
            }
            let d = crate::base::geometry::prim_dist(&it.prim, p);
            if d > reach || best.is_some_and(|b| d >= b.1) {
                continue;
            }
            // wires and junctions do not count: on a branch the wire counts (a junction alone could otherwise
            // be dragged away from it)
            if ok(o) && !m.is_line(o) && !matches!(m.what(o), kxmodel::What::Junction(_)) {
                best = Some((o, d));
            }
        }
        best
    }
}
