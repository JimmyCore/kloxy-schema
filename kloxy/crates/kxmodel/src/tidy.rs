//! "Arrange wires": tidies the wires of a sheet in one go, on the model, so every store does the same.
//!
//! 1. zero-length and doubled lines go,
//! 2. slightly crooked lines become exactly horizontal or vertical (the free end or bend moves, connected lines follow,
//!    device connections never move),
//! 3. collinear lines meeting at a plain bend merge,
//! 4. junction dots: doubled ones and dots that join nothing go, missing ones at branches are set.
//!
//! The plan is made on the lines of the model; [`tidy_wires`] applies it as operations.

use crate::edit::{Edit, EditError, Store};
use crate::follow::{Fabric, WireEdit};
use crate::graph::{junction_points, unkey, GraphInput, PageGraph, PinRef, WirePiece};
use crate::{ElementId, PlacementId, Sheet, SheetId, P};
use std::collections::HashSet;

const EPS: f64 = 0.01;

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

/// `p` lies on the line, not at one of its ends.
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

fn ends(l: &[f64; 4]) -> [P; 2] {
    [[l[0], l[1]], [l[2], l[3]]]
}

/// What arranging the wires changed.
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

/// What arranging the wires does to a sheet.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct TidyPlan {
    /// lines changed and removed, dots moved
    pub wires: WireEdit,
    /// junction dots that go
    pub dots_gone: Vec<ElementId>,
    /// junction dots to set
    pub dots_new: Vec<P>,
    pub report: TidyReport,
}

/// A line of the sheet and where it was.
struct Ln {
    id: ElementId,
    now: [f64; 4],
    was: [f64; 4],
    /// a wire (a conductor), not a drawn line
    wire: bool,
}

/// The lines, dots and connections of a sheet while the plan is made.
struct Work {
    lines: Vec<Ln>,
    dots: Vec<(ElementId, P, P)>,
    pins: Vec<P>,
    /// the places the scope touches, so it survives lines that change
    scope: Vec<P>,
    report: TidyReport,
}

impl Work {
    fn in_scope(&self, l: &[f64; 4]) -> bool {
        self.scope.iter().any(|p| same(*p, [l[0], l[1]]) || same(*p, [l[2], l[3]]))
    }

    /// Lines with an end on `p`: place in the list and end (0 or 1).
    fn ends_at(&self, p: P) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            if same([l.now[0], l.now[1]], p) {
                out.push((i, 0));
            }
            if same([l.now[2], l.now[3]], p) {
                out.push((i, 1));
            }
        }
        out
    }

    fn on_pin(&self, p: P) -> bool {
        self.pins.iter().any(|q| same(*q, p))
    }

    fn dot_at(&self, p: P) -> bool {
        self.dots.iter().any(|d| same(d.1, p))
    }

    /// 1. Zero-length and doubled lines in scope go.
    fn remove_doubles(&mut self) {
        let mut seen: Vec<[f64; 4]> = Vec::new();
        let mut gone = Vec::new();
        for (i, l) in self.lines.iter().enumerate() {
            if !self.in_scope(&l.now) {
                continue;
            }
            let (a, b) = ([l.now[0], l.now[1]], [l.now[2], l.now[3]]);
            if same(a, b) || seen.iter().any(|s| (same([s[0], s[1]], a) && same([s[2], s[3]], b)) || (same([s[0], s[1]], b) && same([s[2], s[3]], a))) {
                gone.push(i);
            } else {
                seen.push(l.now);
            }
        }
        for i in gone.iter().rev() {
            self.lines.remove(*i);
        }
        self.report.removed += gone.len();
    }

    /// 2. The next crooked line that can be straightened: the end to move and where to.
    fn crooked(&self, tol: f64) -> Option<(P, P)> {
        for (i, l) in self.lines.iter().enumerate() {
            if !self.in_scope(&l.now) {
                continue;
            }
            let (a, b) = ([l.now[0], l.now[1]], [l.now[2], l.now[3]]);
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
            // can this end move (perpendicular to the line)? what does it cost?
            let movable = |p: P, to: P| -> Option<usize> {
                if self.on_pin(p) {
                    return None;
                }
                let mut cost = 0;
                for (j, o) in self.lines.iter().enumerate() {
                    if j == i {
                        continue;
                    }
                    let o = &o.now;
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
            let pick = match (movable(a, to_a), movable(b, to_b)) {
                (Some(x), Some(y)) => Some(if x <= y { (a, to_a) } else { (b, to_b) }),
                (Some(_), None) => Some((a, to_a)),
                (None, Some(_)) => Some((b, to_b)),
                (None, None) => None,
            };
            if pick.is_some() {
                return pick;
            }
        }
        None
    }

    /// Moves every line end and junction dot on `from` to `to`.
    fn move_point(&mut self, from: P, to: P) {
        for l in &mut self.lines {
            for k in [0, 2] {
                if same([l.now[k], l.now[k + 1]], from) {
                    l.now[k] = to[0];
                    l.now[k + 1] = to[1];
                }
            }
        }
        for d in &mut self.dots {
            if same(d.1, from) {
                d.1 = to;
            }
        }
        for p in &mut self.scope {
            if same(*p, from) {
                *p = to;
            }
        }
    }

    /// 2. Straightens a few lines (a moved bend can make the next line crooked).
    fn straighten(&mut self, tol: f64) {
        for _ in 0..6 {
            let Some((from, to)) = self.crooked(tol) else { break };
            self.move_point(from, to);
            self.report.straightened += 1;
        }
    }

    /// Removes zero-length lines and merges two collinear lines that meet at a plain vertex (no connection, no dot, no
    /// third line) at `pts`. Returns the removals: merged (true) or zero-length (false).
    fn merge_at(&mut self, pts: &[P]) -> Vec<bool> {
        let mut log = Vec::new();
        let mut i = 0;
        while i < self.lines.len() {
            let l = self.lines[i].now;
            if same([l[0], l[1]], [l[2], l[3]]) {
                self.lines.remove(i);
                log.push(false);
            } else {
                i += 1;
            }
        }
        for p in pts {
            let ends = self.ends_at(*p);
            if ends.len() != 2 || ends[0].0 == ends[1].0 || self.on_pin(*p) || self.dot_at(*p) {
                continue;
            }
            let far = |(i, w): (usize, usize)| {
                let l = self.lines[i].now;
                if w == 0 {
                    [l[2], l[3]]
                } else {
                    [l[0], l[1]]
                }
            };
            let (fa, fb) = (far(ends[0]), far(ends[1]));
            let (ux, uy) = (fa[0] - p[0], fa[1] - p[1]);
            let (vx, vy) = (fb[0] - p[0], fb[1] - p[1]);
            let cross = ux * vy - uy * vx;
            let dot = ux * vx + uy * vy;
            let scale = ((ux * ux + uy * uy) * (vx * vx + vy * vy)).sqrt().max(1e-9);
            if (cross / scale).abs() > 1e-6 || dot >= 0.0 {
                continue;
            }
            let (keep, drop) = (ends[0].0, ends[1].0);
            self.lines[keep].now = [fa[0], fa[1], fb[0], fb[1]];
            self.lines.remove(drop);
            log.push(true);
        }
        log
    }

    /// 3. Merges the lines at the plain bends of the scope.
    fn merge_bends(&mut self) {
        let mut pts: Vec<P> = Vec::new();
        for l in self.lines.iter().filter(|l| self.in_scope(&l.now)) {
            for p in ends(&l.now) {
                if !pts.iter().any(|q| same(*q, p)) {
                    pts.push(p);
                }
            }
        }
        // a bend with a wire passing through is not plain
        pts.retain(|p| !self.lines.iter().any(|l| interior(*p, &l.now)));
        for _ in 0..4 {
            let log = self.merge_at(&pts);
            let merged = log.iter().filter(|m| **m).count();
            self.report.merged += merged;
            self.report.removed += log.len() - merged;
            if log.is_empty() {
                break;
            }
        }
    }

    /// Junction dots: doubled ones and those that join nothing go (a dot on a wire end stays: projects use them on
    /// purpose); gives the ones that go.
    fn drop_dots(&mut self) -> Vec<ElementId> {
        let mut gone = Vec::new();
        let mut seen: Vec<P> = Vec::new();
        for (id, p, _) in &self.dots {
            let p = *p;
            let touches = |l: &[f64; 4]| interior(p, l) || same(p, [l[0], l[1]]) || same(p, [l[2], l[3]]);
            if !self.scope_has(p) && !self.lines.iter().any(|l| self.in_scope(&l.now) && touches(&l.now)) {
                continue;
            }
            if seen.iter().any(|q| same(*q, p)) {
                gone.push(*id);
                continue;
            }
            seen.push(p);
            let (mut at_end, mut through) = (0, 0);
            for l in &self.lines {
                if same(p, [l.now[0], l.now[1]]) || same(p, [l.now[2], l.now[3]]) {
                    at_end += 1;
                } else if interior(p, &l.now) {
                    through += 1;
                }
            }
            if !self.on_pin(p) && at_end == 0 && through <= 1 {
                gone.push(*id);
            }
        }
        self.dots.retain(|d| !gone.contains(&d.0));
        self.report.dots_removed += gone.len();
        gone
    }

    fn scope_has(&self, p: P) -> bool {
        self.scope.iter().any(|q| same(*q, p))
    }

    /// 4. The places of the scope's wires where a junction dot is missing.
    fn missing_dots(&mut self) -> Vec<P> {
        let mut input = GraphInput::default();
        for l in self.lines.iter().filter(|l| l.wire) {
            input.wires.push(WirePiece { id: l.id, a: [l.now[0], l.now[1]], b: [l.now[2], l.now[3]], width: 1.0 });
        }
        input.dots = self.dots.iter().map(|d| (d.1, d.0)).collect();
        input.pins = self.pins.iter().map(|p| PinRef { obj: ElementId::from_u32(0), sym: PlacementId::from_i64(0), name: String::new(), pt: *p, side: false }).collect();
        let graph = PageGraph::geometry(input);
        let new: Vec<ElementId> = self.lines.iter().filter(|l| self.in_scope(&l.now)).map(|l| l.id).collect();
        let add: Vec<P> = junction_points(&graph, &[], &HashSet::new(), &new).into_iter().map(unkey).collect();
        self.report.dots_added += add.len();
        add
    }
}

/// What arranging the wires of `sheet` does: only the lines of `scope` and what they touch, or without a scope all
/// wires that reach a device connection (drawings made of lines stay untouched). `tol`: how far off a line may be to
/// count as meant to be straight, in points.
pub fn plan_tidy(sheet: &Sheet, scope: Option<&[ElementId]>, tol: f64) -> TidyPlan {
    let fabric = Fabric::of(sheet);
    let wires: HashSet<ElementId> = sheet.wires.iter().map(|w| w.id).collect();
    let lines: Vec<Ln> = fabric.lines.iter().map(|(id, l)| Ln { id: *id, now: *l, was: *l, wire: wires.contains(id) }).collect();
    let given: HashSet<ElementId> = match scope {
        Some(s) => s.iter().copied().collect(),
        None => sheet.nets.iter().filter(|n| !n.pins.is_empty()).flat_map(|n| n.wires.iter().copied()).collect(),
    };
    // the scope as places, so it survives lines that change
    let scope_pts: Vec<P> = lines.iter().filter(|l| given.contains(&l.id)).flat_map(|l| ends(&l.now)).collect();
    let dots: Vec<(ElementId, P, P)> = fabric.dots.iter().map(|(id, p)| (*id, *p, *p)).collect();
    let mut w = Work { lines, dots, pins: fabric.pins.iter().map(|p| p.1).collect(), scope: scope_pts, report: TidyReport::default() };
    w.remove_doubles();
    w.straighten(tol);
    w.merge_bends();
    let dots_gone = w.drop_dots();
    let dots_new = w.missing_dots();
    let mut edit = WireEdit::default();
    let kept: HashSet<ElementId> = w.lines.iter().map(|l| l.id).collect();
    for (id, _) in &fabric.lines {
        if !kept.contains(id) {
            edit.remove.push(*id);
        }
    }
    for l in &w.lines {
        if l.now != l.was {
            edit.change.push((l.id, l.now));
        }
    }
    edit.dots = w.dots.iter().filter(|d| d.1 != d.2).map(|d| (d.0, d.1)).collect();
    TidyPlan { wires: edit, dots_gone, dots_new, report: w.report }
}

/// Arranges the wires of `sheet` in `store` as [`plan_tidy`] says.
pub fn tidy_wires<S: Store + ?Sized>(store: &mut S, sheet: SheetId, scope: Option<&[ElementId]>, tol: f64) -> Result<TidyReport, EditError> {
    let model = store.sheet(sheet).ok_or(EditError::NoSheet(sheet))?;
    let plan = plan_tidy(&model, scope, tol);
    if plan.report.total() == 0 {
        return Ok(plan.report);
    }
    if plan.wires != WireEdit::default() {
        store.apply(&Edit::Rewire { sheet, plan: plan.wires, junctions: false })?;
    }
    if !plan.dots_gone.is_empty() {
        store.apply(&Edit::Delete { sheet, ids: plan.dots_gone })?;
    }
    for at in plan.dots_new {
        store.apply(&Edit::AddJunction { sheet, at })?;
    }
    Ok(plan.report)
}
