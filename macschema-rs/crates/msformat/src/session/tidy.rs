//! "Leitungen ordnen": tidies the wires of a sheet in one go.
//!
//! * slightly crooked segments become exactly horizontal / vertical (the
//!   free end or bend is moved, connected segments follow, device
//!   connections never move),
//! * collinear segments meeting at a plain bend are merged,
//! * zero-length and doubled segments are removed,
//! * junction dots: doubled ones and dots that join nothing go, missing
//!   ones at branches are added.
//!
//! Wires stay plain `Obj Line` segments, so EWF reads the result as
//! before.

use super::Session;
use crate::doc::Doc;
use crate::num::fmt_nums;

type P = [f64; 2];
const EPS: f64 = 0.01;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

fn line_of(doc: &Doc, i: usize) -> Option<[f64; 4]> {
    let o = doc.objects.get(i)?;
    if o.raw_kind() != "Line" {
        return None;
    }
    let v = o.raw_nums("line")?;
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

fn interior(p: P, l: &[f64; 4]) -> bool {
    let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
    if same(p, a) || same(p, b) {
        return false;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return false;
    }
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    let (cx, cy) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt() <= EPS
}

fn pins(doc: &Doc) -> Vec<P> {
    doc.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).collect()
}

/// What "Leitungen ordnen" changed.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq)]
pub struct TidyReport {
    pub straightened: usize,
    pub merged: usize,
    pub removed: usize,
    pub dots_removed: usize,
    pub dots_added: usize,
}

impl TidyReport {
    pub fn total(&self) -> usize {
        self.straightened + self.merged + self.removed + self.dots_removed + self.dots_added
    }
}

impl Session {
    /// Tidies the wires of sheet `num`. `scope`: only these lines
    /// (and what they touch); `None` = the whole sheet. `tol`: how far off
    /// a segment may be to count as "meant to be straight" (points).
    pub fn tidy_wires(&mut self, num: i64, scope: Option<&[kxmodel::ElementId]>, tol: f64) -> TidyReport {
        let mut rep = TidyReport::default();
        let Some(doc) = self.doc(num) else { return rep };
        // whole sheet: only real wires – lines in a net that reaches a device
        // connection (drawings made of lines stay untouched)
        let auto_scope: Vec<usize>;
        let given: Vec<usize>;
        let scope = match scope {
            Some(s) => {
                given = doc.slots_of(s);
                Some(given.as_slice())
            }
            None => {
                let g = super::nets::page_graph(doc);
                auto_scope = g.nets.iter().filter(|n| !n.pins.is_empty()).flat_map(|n| n.wires.iter().copied()).collect();
                Some(auto_scope.as_slice())
            }
        };
        // the scope as points, so it survives index shifts
        let scope_pts: Option<Vec<P>> = scope.map(|s| s.iter().filter_map(|i| line_of(doc, *i)).flat_map(|l| [[l[0], l[1]], [l[2], l[3]]]).collect());
        let in_scope = |l: &[f64; 4], pts: &Option<Vec<P>>| match pts {
            None => true,
            Some(v) => v.iter().any(|p| same(*p, [l[0], l[1]]) || same(*p, [l[2], l[3]])),
        };

        // 1. zero-length and doubled segments
        {
            let doc = self.doc(num).unwrap();
            let mut seen: Vec<[f64; 4]> = Vec::new();
            let mut drop = Vec::new();
            for i in 0..doc.objects.len() {
                let Some(l) = line_of(doc, i) else { continue };
                if !in_scope(&l, &scope_pts) {
                    continue;
                }
                let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
                if same(a, b) || seen.iter().any(|s| (same([s[0], s[1]], a) && same([s[2], s[3]], b)) || (same([s[0], s[1]], b) && same([s[2], s[3]], a))) {
                    drop.push(i);
                } else {
                    seen.push(l);
                }
            }
            if !drop.is_empty() {
                let d = self.doc_mut(num).unwrap();
                for i in drop.iter().rev() {
                    d.objects.remove(*i);
                }
                rep.removed += drop.len();
            }
        }

        // 2. straighten (a few passes: a moved bend can make the next segment crooked)
        let mut scope_pts = scope_pts;
        for _ in 0..6 {
            let doc = self.doc(num).unwrap();
            let pin_pts = pins(doc);
            let lines: Vec<(usize, [f64; 4])> = (0..doc.objects.len()).filter_map(|i| line_of(doc, i).map(|l| (i, l))).collect();
            let fixed = |p: P| pin_pts.iter().any(|q| same(*q, p));
            let mut plan: Option<(P, P)> = None;
            for (i, l) in &lines {
                if !in_scope(l, &scope_pts) {
                    continue;
                }
                let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
                let (dx, dy) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
                if dx < EPS || dy < EPS {
                    continue;
                }
                // a little off, and at a flat angle (< 5°): meant to be straight
                let vertical = dx <= tol && dx < dy * 0.09;
                let horizontal = dy <= tol && dy < dx * 0.09;
                if !vertical && !horizontal {
                    continue; // really diagonal: left as drawn
                }
                // can this end move (perpendicular to the segment)?
                let movable = |p: P, to: P| -> Option<usize> {
                    if fixed(p) {
                        return None;
                    }
                    let mut cost = 0;
                    for (j, o) in &lines {
                        if j == i {
                            continue;
                        }
                        if interior(p, o) {
                            // a branch on another wire: it must stay on that wire
                            if !(interior(to, o) || same(to, [o[0], o[1]]) || same(to, [o[2], o[3]])) {
                                return None;
                            }
                        } else if same(p, [o[0], o[1]]) || same(p, [o[2], o[3]]) {
                            let other_axis_ok = if vertical { (o[1] - o[3]).abs() < EPS } else { (o[0] - o[2]).abs() < EPS };
                            if !other_axis_ok {
                                cost += 1;
                            }
                        }
                    }
                    Some(cost)
                };
                let to_a = if vertical { [b[0], a[1]] } else { [a[0], b[1]] };
                let to_b = if vertical { [a[0], b[1]] } else { [b[0], a[1]] };
                let ca = movable(a, to_a);
                let cb = movable(b, to_b);
                let pick = match (ca, cb) {
                    (Some(x), Some(y)) => Some(if x <= y { (a, to_a) } else { (b, to_b) }),
                    (Some(_), None) => Some((a, to_a)),
                    (None, Some(_)) => Some((b, to_b)),
                    (None, None) => None,
                };
                if let Some(p) = pick {
                    plan = Some(p);
                    break;
                }
            }
            let Some((from, to)) = plan else { break };
            let d = self.doc_mut(num).unwrap();
            for o in d.objects.iter_mut() {
                match o.raw_kind().as_str() {
                    "Line" => {
                        if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                            let mut w = [v[0], v[1], v[2], v[3]];
                            let mut hit = false;
                            for k in [0, 2] {
                                if same([w[k], w[k + 1]], from) {
                                    w[k] = to[0];
                                    w[k + 1] = to[1];
                                    hit = true;
                                }
                            }
                            if hit {
                                o.rec.set("line", &fmt_nums(&w));
                            }
                        }
                    }
                    "Point" => {
                        if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                            if same([v[0], v[1]], from) {
                                o.rec.set("pt", &fmt_nums(&to));
                            }
                        }
                    }
                    _ => {}
                }
            }
            if let Some(v) = scope_pts.as_mut() {
                for p in v.iter_mut() {
                    if same(*p, from) {
                        *p = to;
                    }
                }
            }
            rep.straightened += 1;
        }

        // 3. merge collinear segments at plain bends
        {
            let doc = self.doc(num).unwrap();
            let mut pts: Vec<P> = Vec::new();
            for i in 0..doc.objects.len() {
                if let Some(l) = line_of(doc, i).filter(|l| in_scope(l, &scope_pts)) {
                    for p in [[l[0], l[1]], [l[2], l[3]]] {
                        if !pts.iter().any(|q| same(*q, p)) {
                            pts.push(p);
                        }
                    }
                }
            }
            // a bend with a wire passing through is not plain
            let doc = self.doc(num).unwrap();
            let lines: Vec<[f64; 4]> = (0..doc.objects.len()).filter_map(|i| line_of(doc, i)).collect();
            pts.retain(|p| !lines.iter().any(|l| interior(*p, l)));
            for _ in 0..4 {
                let log = self.tidy_wires_at(num, &pts);
                let n = log.iter().filter(|(_, m)| m.is_some()).count();
                rep.merged += n;
                rep.removed += log.len() - n;
                if log.is_empty() {
                    break;
                }
            }
        }

        // 4. junction dots
        {
            let doc = self.doc(num).unwrap();
            let pin_pts = pins(doc);
            let lines: Vec<(usize, [f64; 4])> = (0..doc.objects.len()).filter_map(|i| line_of(doc, i).map(|l| (i, l))).collect();
            let mut drop = Vec::new();
            let mut seen: Vec<P> = Vec::new();
            for (i, o) in doc.objects.iter().enumerate() {
                if o.raw_kind() != "Point" || doc.group_of(i).is_some() {
                    continue;
                }
                let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
                let p = [v[0], v[1]];
                if let Some(sp) = &scope_pts {
                    if !sp.iter().any(|q| same(*q, p)) && !lines.iter().any(|(_, l)| in_scope(l, &scope_pts) && (interior(p, l) || same(p, [l[0], l[1]]) || same(p, [l[2], l[3]]))) {
                        continue;
                    }
                }
                // doubled dot
                if seen.iter().any(|q| same(*q, p)) {
                    drop.push(i);
                    continue;
                }
                seen.push(p);
                // conservative: only dots that join nothing – on no wire at all,
                // or in the middle of one straight wire with no branch. Dots on
                // wire ends are kept (EWF projects use them deliberately).
                let (mut ends, mut through) = (0, 0);
                for (_, l) in &lines {
                    if same(p, [l[0], l[1]]) || same(p, [l[2], l[3]]) {
                        ends += 1;
                    } else if interior(p, l) {
                        through += 1;
                    }
                }
                let on_pin = pin_pts.iter().any(|q| same(*q, p));
                if !on_pin && ends == 0 && through <= 1 {
                    drop.push(i);
                }
            }
            if !drop.is_empty() {
                let d = self.doc_mut(num).unwrap();
                for i in drop.iter().rev() {
                    d.objects.remove(*i);
                }
                rep.dots_removed += drop.len();
            }
            let doc = self.doc(num).unwrap();
            let all: Vec<usize> = (0..doc.objects.len()).filter(|i| line_of(doc, *i).map(|l| in_scope(&l, &scope_pts)).unwrap_or(false)).collect();
            let all = doc.ids_at(&all);
            rep.dots_added += self.auto_junctions(num, &all);
        }
        rep
    }
}
