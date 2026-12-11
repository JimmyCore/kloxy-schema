//! Wires on an EWF page: the geometry the wire plan works on, drawing wires with their junctions, the wire points.

use super::*;
pub use kxmodel::wireplan::{plan_wires_on, WirePlan};

/// Wires, junction dots and device connections of a page without the nets (one cheap pass; the basis of [`plan_wires_on`]).
pub fn wire_geometry(doc: &Doc) -> PageGraph {
    PageGraph::geometry(collect(doc))
}

impl Session {
    /// Draws a wire and sets the junction dots it needs (see
    /// [`Session::auto_junctions`]). Returns the line and the dots added.
    pub fn add_wire(&mut self, num: i64, a: [f64; 2], b: [f64; 2], style: &crate::style::Style) -> Option<(kxmodel::ElementId, usize)> {
        let i = self.add_line(num, a, b, style)?;
        let dots = self.auto_junctions(num, &[i]);
        Some((i, dots))
    }

    /// Junction dots for the wires `new`: where an end of a new wire lies on
    /// the middle of another wire, where an existing wire ends on the middle
    /// of a new wire, and where three or more wire ends meet. Never on a
    /// device connection (those connect anyway). Returns the dots added.
    pub fn auto_junctions(&mut self, num: i64, new: &[kxmodel::ElementId]) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let add = junction_points(&page_graph(doc), &[], &HashSet::new(), new);
        for p in &add {
            self.add_point(num, unkey(*p));
        }
        add.len()
    }

    /// What drawing the wires `segs` one after the other would do to page `num` (see [`plan_wires_on`]); nothing is changed.
    pub fn plan_wires(&self, num: i64, segs: &[[f64; 4]], auto_dots: bool) -> WirePlan {
        match self.doc(num) {
            Some(doc) => plan_wires_on(&wire_geometry(doc), segs, auto_dots),
            None => WirePlan::default(),
        }
    }

    /// Points a wire snaps to: device connections, wire ends, junction dots.
    pub fn snap_points(&self, num: i64) -> Vec<[f64; 2]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let g = page_graph(doc);
        let mut v: Vec<Pt> = g.pins.keys().chain(g.dots.keys()).copied().collect();
        for s in &g.segs {
            v.push(s.a);
            v.push(s.b);
        }
        // pipe and duct connections of principle symbols (`sPnt`) attract the wire tool as well
        v.extend(self.port_points(num).into_iter().map(|(p, _)| key(p)));
        v.sort();
        v.dedup();
        v.into_iter().map(unkey).collect()
    }
}

impl Session {
    /// Pipe and duct connections (`sPnt`) of the symbols on a page: point and symbol id (0 = none).
    pub fn port_points(&self, num: i64) -> Vec<([f64; 2], Option<kxmodel::PlacementId>)> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.raw_kind() == "sPnt")
            .filter_map(|(i, o)| {
                let p = o.raw_nums("pt").filter(|v| v.len() >= 2)?;
                Some(([p[0], p[1]], self.sym_of_object_slots(num, i).map(crate::devices::placement_id)))
            })
            .collect()
    }

    /// Wire segments of a page (x0, y0, x1, y1), for snapping onto wires.
    pub fn wire_segments(&self, num: i64) -> Vec<[f64; 4]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects.iter().filter(|o| is_wire(o)).filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]])).collect()
    }
}
