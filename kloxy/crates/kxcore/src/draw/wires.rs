//! Grips on wires in the select tool:
//! - A click on a wire selects the whole run (up to the next branch, the dot or a connection).
//! - Dragging an end or a bend: the run is laid anew from there, in its style (angular stays angular).
//! - Dragging a piece: it shifts sideways, the adjoining pieces stretch, fixed connections get an offset.
//! - A double click on a bend flips it, a double click on a piece inserts a bend.
//!   Ends at device connections are never torn off.

use crate::base::geometry::hit_near;
use crate::draw::tools::{DragOut, InputEv, InputOut};
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use kxewf::session::wireedit::WireEdit;
use kxmodel::ElementId;
use kxsdk::wiring::linemode::{self, LineMode};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grab {
    End(usize),
    Mid,
}

/// Drag in progress on a wire.
pub struct WireDrag {
    pub page: i64,
    pub idx: ElementId,
    pub grab: Grab,
    pub start: P,
    pub to: P,
    pub plan: Option<WireEdit>,
}

fn is_axis(l: &[f64; 4]) -> bool {
    (l[0] - l[2]).abs() < 0.01 || (l[1] - l[3]).abs() < 0.01
}

fn is_45(l: &[f64; 4]) -> bool {
    let (dx, dy) = ((l[2] - l[0]).abs(), (l[3] - l[1]).abs());
    dx < 0.01 || dy < 0.01 || (dx - dy).abs() < 0.01
}

fn mid_translation(l: [f64; 4], start: P, to: P) -> P {
    if (l[1] - l[3]).abs() < 0.01 {
        [0.0, to[1] - l[1]]
    } else if (l[0] - l[2]).abs() < 0.01 {
        [to[0] - l[0], 0.0]
    } else {
        [to[0] - start[0], to[1] - start[1]]
    }
}

impl Workspace {
    /// Selected wire pieces, if the selection consists only of wires (and dots).
    pub(crate) fn selected_lines(&self) -> Vec<(ElementId, [f64; 4])> {
        if self.view.selection().is_empty() {
            return vec![];
        }
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(self.view.sel_page())) else { return vec![] };
        let mut out = Vec::new();
        for i in self.sel_ids() {
            match m.what(i) {
                kxmodel::What::Wire(_) | kxmodel::What::Line(_) => {
                    if let Some((a, b)) = m.line_ends(i) {
                        out.push((i, [a[0], a[1], b[0], b[1]]));
                    }
                }
                kxmodel::What::Junction(_) => {}
                _ => return vec![],
            }
        }
        out
    }

    /// Grips of the selected wires: (point, 0 = end or bend, 1 = middle of a piece).
    pub(crate) fn wire_handles(&self, tol: f64) -> Vec<(P, u8)> {
        let page = self.view.sel_page();
        let lines = self.selected_lines();
        let mut out: Vec<(P, u8)> = Vec::new();
        for (idx, l) in &lines {
            for end in 0..2 {
                let q = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                if out.iter().any(|d| (d.0[0] - q[0]).abs() < 0.01 && (d.0[1] - q[1]).abs() < 0.01) || !self.doc.wire_end_ok(page, *idx, end) {
                    continue;
                }
                out.push((q, 0));
            }
        }
        for (_, l) in &lines {
            let len = ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt();
            if len > tol * 2.2 * 3.0 {
                out.push(([(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0], 1));
            }
        }
        out
    }

    /// Grip of a selected wire at `p`: bends and free ends first, then the middles.
    pub(crate) fn wire_handle_at(&self, p: P, tol: f64) -> Option<(ElementId, Grab)> {
        let r = tol * 2.2;
        let near = |q: P| (p[0] - q[0]).abs() <= r && (p[1] - q[1]).abs() <= r;
        let lines = self.selected_lines();
        for (idx, l) in &lines {
            for end in 0..2 {
                let q = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                if near(q) && self.doc.wire_end_ok(self.view.sel_page(), *idx, end) {
                    return Some((*idx, Grab::End(end)));
                }
            }
        }
        for (idx, l) in &lines {
            let mid = [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0];
            let len = ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt();
            if near(mid) && len > r * 3.0 {
                return Some((*idx, Grab::Mid));
            }
        }
        None
    }

    /// Starts a drag if a grip or a wire is hit at `down`. `true` = taken over.
    pub(crate) fn wire_grab(&mut self, ev: &InputEv) -> bool {
        let start = [ev.x, ev.y];
        let page = ev.page;
        if self.view.sel_page() == page {
            if let Some((idx, grab)) = self.wire_handle_at(start, ev.tol) {
                self.tool.wdrag = Some(WireDrag { page, idx, grab, start, to: start, plan: None });
                return true;
            }
        }
        // a device under the pointer goes first if it is at least as near as the wire: at a device that sits in a wire
        // the wire ends at its edge, and a click on the device would otherwise grab the wire (see `pick`)
        let Some((o, true)) = self.doc.pick(page, start, ev.tol) else { return false };
        // a selection of devices and wires is moved as a whole, not edited
        if self.view.selection().contains(&o) && self.view.sel_page() == page && self.selected_lines().is_empty() {
            return false;
        }
        let grab = self.doc.grab_on_line(page, o, start, ev.tol);
        if !(self.view.selection().contains(&o) && self.view.sel_page() == page) {
            self.select_ids(page, self.doc.session.as_ref().map(|s| s.wire_chain(page, o)).unwrap_or_else(|| vec![o]));
        }
        self.tool.wdrag = Some(WireDrag { page, idx: o, grab, start, to: start, plan: None });
        true
    }

    /// Pointer move while dragging: plan and deliver the preview.
    pub(crate) fn wire_drag_move(&mut self, ev: &InputEv, out: &mut InputOut) {
        let Some(mut d) = self.tool.wdrag.take() else { return };
        let raw = [ev.x, ev.y];
        // an end snaps like the wire tool (connection, wire end, intersection, on wire, grid of the page), only the
        // dragged wire itself is no target: otherwise the end would stick to it, and a passing wire would beat a connection
        let (to, snapped) = match d.grab {
            Grab::End(end) => {
                // at the dragged end or bend: all wires that end there and a dot there are no target
                let skip: Vec<ElementId> = match self.doc.line_geom(d.page, d.idx) {
                    Some(l) => {
                        let p = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                        let at = |q: P| (q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6;
                        let model = self.doc.session.as_ref().and_then(|s| s.model(d.page));
                        let mut v: Vec<ElementId> = model
                            .map(|m| {
                                let lines = m.lines().into_iter().filter(|(_, a, b)| at(*a) || at(*b)).map(|l| l.0);
                                let dots = m.junctions.iter().filter(|j| at(j.at)).map(|j| j.id);
                                lines.chain(dots).collect()
                            })
                            .unwrap_or_default();
                        v.push(d.idx);
                        v
                    }
                    None => vec![d.idx],
                };
                *self.tool.snap_skip_obj.borrow_mut() = skip;
                let r = self.snap_point(d.page, raw, ev.tol);
                self.tool.snap_skip_obj.borrow_mut().clear();
                (r.0, true)
            }
            Grab::Mid => self.snap_point(d.page, raw, ev.tol),
        };
        d.to = to;
        if snapped || matches!(d.grab, Grab::End(_)) {
            out.snap = Some(to);
        }
        d.plan = self.doc.wire_plan(&d, ev.shift);
        out.page = d.page;
        if let Some(plan) = &d.plan {
            out.drag = Some(DragOut::of_plan([0.0, 0.0], &[], plan, true));
        }
        self.tool.wdrag = Some(d);
    }

    /// Release: apply the change as one undo step.
    pub(crate) fn wire_drag_end(&mut self, out: &mut InputOut) {
        let Some(d) = self.tool.wdrag.take() else { return };
        out.page = d.page;
        let Some(plan) = d.plan.clone() else { return };
        let pick = match (d.grab, self.doc.line_geom(d.page, d.idx)) {
            (Grab::Mid, Some(l)) => {
                let t = mid_translation(l, d.start, d.to);
                [(l[0] + l[2]) / 2.0 + t[0], (l[1] + l[3]) / 2.0 + t[1]]
            }
            _ => d.to,
        };
        self.doc.checkpoint();
        self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").apply_wire_edit(d.page, &plan, true);
        self.reselect_run(d.page, pick);
        self.doc.touch(d.page);
        out.committed = Some(self.doc.gen);
    }

    /// The edited run stays selected.
    fn reselect_run(&mut self, page: i64, pick: P) {
        let s = self.doc.session.as_ref().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
        let first = s.lines_through(page, pick).into_iter().next();
        self.select_ids(page, first.map(|i| s.wire_chain(page, i)).unwrap_or_default());
    }

    /// Double click: flip the bend or insert a bend.
    pub(crate) fn wire_double(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        let page = ev.page;
        if self.view.sel_page() == page {
            if let Some((idx, Grab::End(end))) = self.wire_handle_at(p, ev.tol) {
                self.flip_corner(page, idx, end, out);
                return;
            }
        }
        if let Some(idx) = self.doc.line_at(page, p, ev.tol) {
            self.insert_bend(page, idx, p, ev.tol, out);
        }
    }

    fn insert_bend(&mut self, page: i64, idx: ElementId, p: P, tol: f64, out: &mut InputOut) {
        let Some(l) = self.doc.line_geom(page, idx) else { return };
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = (dx * dx + dy * dy).max(1e-9);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
        let q = [a[0] + t * dx, a[1] + t * dy];
        let (grid, zero) = self.doc.grid_of(page);
        let gs = |v: f64, axis: usize| if self.tool.grid_snap { zero[axis] + ((v - zero[axis]) / grid).round() * grid } else { v };
        let q = if (a[1] - b[1]).abs() < 0.01 {
            [gs(q[0], 0), a[1]]
        } else if (a[0] - b[0]).abs() < 0.01 {
            [a[0], gs(q[1], 1)]
        } else {
            [(q[0] * 2.0).round() / 2.0, (q[1] * 2.0).round() / 2.0]
        };
        if ((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt() > tol * 3.0 {
            return;
        }
        self.doc.checkpoint();
        if self.doc.session.as_mut().and_then(|s| s.split_wire(page, idx, q)).is_some() {
            self.select_ids(page, self.doc.session.as_ref().map(|s| s.wire_chain(page, idx)).unwrap_or_default());
            self.doc.touch(page);
            out.committed = Some(self.doc.gen);
            self.set_message("Knick eingefügt, am Griff ziehen.");
        } else {
            self.doc.drop_checkpoint();
        }
    }

    /// Moves a right-angle bend to the opposite corner of its rectangle.
    fn flip_corner(&mut self, page: i64, idx: ElementId, end: usize, out: &mut InputOut) {
        let Some(partner) = self.doc.session.as_ref().and_then(|s| s.wire_corner_partner(page, idx, end)) else {
            self.set_message("Nur ein Knick zwischen zwei Leitungen lässt sich umlegen.");
            return;
        };
        let (Some(la), Some(lb)) = (self.doc.line_geom(page, idx), self.doc.line_geom(page, partner)) else { return };
        let p = if end == 0 { [la[0], la[1]] } else { [la[2], la[3]] };
        let a = if end == 0 { [la[2], la[3]] } else { [la[0], la[1]] };
        let b = if (lb[0] - p[0]).abs() < 0.01 && (lb[1] - p[1]).abs() < 0.01 { [lb[2], lb[3]] } else { [lb[0], lb[1]] };
        let right = ((a[0] - p[0]) * (b[0] - p[0]) + (a[1] - p[1]) * (b[1] - p[1])).abs() < 1e-6 && ((a[0] - p[0]).abs() < 0.01 || (a[1] - p[1]).abs() < 0.01);
        if !right {
            self.set_message("Nur rechtwinklige Knicke lassen sich umlegen.");
            return;
        }
        let q = [a[0] + b[0] - p[0], a[1] + b[1] - p[1]];
        let straight = |x: P, y: P| vec![x, y];
        let Some(plan) = self.doc.session.as_ref().and_then(|s| s.plan_wire_end(page, idx, end, q, &straight)) else { return };
        self.doc.checkpoint();
        self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").apply_wire_edit(page, &plan, true);
        self.reselect_run(page, q);
        self.doc.touch(page);
        out.committed = Some(self.doc.gen);
        self.set_message("Knick umgelegt.");
    }
}

impl Document {
    /// Is there a selectable object that is no wire within `tol` of `p` and at least as near as the wire `line`?
    /// What a click at `p` grabs, and the hover shows the same: a wire (second value `true`: wire grip, the whole run)
    /// within 1.5 times the tolerance, unless another object (device, text, tag) is at least as near; otherwise the nearest
    /// selectable object within the tolerance.
    pub(crate) fn pick(&mut self, page: i64, p: P, tol: f64) -> Option<(ElementId, bool)> {
        if let Some(line) = self.line_at(page, p, tol) {
            let (items, grid) = self.page_hits(page);
            let dl = crate::base::geometry::near(&items, &grid, p, tol * 1.5).filter(|it| it.obj == Some(line)).map(|it| crate::base::geometry::prim_dist(&it.prim, p)).fold(f64::MAX, f64::min);
            return match self.device_near(page, p, tol, true) {
                Some((dev, d)) if d <= dl + 1e-9 => Some((dev, false)),
                _ => Some((line, true)),
            };
        }
        let (items, grid) = self.page_hits(page);
        let ok = self.selectable(page);
        hit_near(&items, &grid, p, tol, &ok).map(|o| (o, false))
    }

    /// Wire piece under the pointer (wider snap than for other objects).
    fn line_at(&mut self, page: i64, p: P, tol: f64) -> Option<ElementId> {
        let (items, grid) = self.page_hits(page);
        let m = self.session.as_ref()?.model(page)?;
        let locked = self.locked_set(page);
        let ok = |o: ElementId| m.is_line(o) && !locked.contains(&o);
        hit_near(&items, &grid, p, tol * 1.5, ok)
    }

    pub(crate) fn line_geom(&self, page: i64, i: ElementId) -> Option<[f64; 4]> {
        let (a, b) = self.session.as_ref()?.model(page)?.line_ends(i)?;
        Some([a[0], a[1], b[0], b[1]])
    }

    pub(crate) fn grab_on_line(&self, page: i64, idx: ElementId, p: P, tol: f64) -> Grab {
        if let Some(l) = self.line_geom(page, idx) {
            let r = tol * 2.0;
            for end in 0..2 {
                let q = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                if (p[0] - q[0]).abs() <= r && (p[1] - q[1]).abs() <= r && self.wire_end_ok(page, idx, end) {
                    return Grab::End(end);
                }
            }
        }
        Grab::Mid
    }

    fn chain_style(&self, page: i64, idx: ElementId) -> LineMode {
        let chain = self.session.as_ref().map(|s| s.wire_chain(page, idx)).unwrap_or_default();
        let ls: Vec<[f64; 4]> = chain.iter().filter_map(|i| self.line_geom(page, *i)).collect();
        if ls.iter().all(is_axis) {
            LineMode::Ortho
        } else if ls.iter().all(is_45) {
            LineMode::Deg45
        } else {
            LineMode::Free
        }
    }

    fn wire_plan(&self, d: &WireDrag, shift: bool) -> Option<WireEdit> {
        let l = self.line_geom(d.page, d.idx)?;
        let s = self.session.as_ref()?;
        match d.grab {
            Grab::End(end) => {
                let mode = if shift { LineMode::Free } else { self.chain_style(d.page, d.idx) };
                let (grid, _) = self.grid_of(d.page);
                let route = move |a: P, c: P| linemode::route(mode, false, a, c, &[], grid);
                s.plan_wire_end(d.page, d.idx, end, d.to, &route)
            }
            Grab::Mid => s.plan_wire_mid(d.page, d.idx, mid_translation(l, d.start, d.to)),
        }
    }

    fn wire_end_ok(&self, page: i64, idx: ElementId, end: usize) -> bool {
        self.session.as_ref().map(|s| s.wire_end_free(page, idx, end)).unwrap_or(false)
    }
}
