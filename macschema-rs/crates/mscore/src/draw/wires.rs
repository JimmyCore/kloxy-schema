//! Griffe an Leitungen im Auswahl-Werkzeug (Logik aus `msedit::sheet::wireui`):
//! - Klick auf eine Leitung wählt den ganzen Leitungszug (bis zur nächsten Abzweigung, zum Punkt oder Anschluss).
//! - Ein Ende oder einen Knick ziehen: der Zug wird von dort neu gelegt, in seinem Stil (eckig bleibt eckig).
//! - Ein Stück ziehen: es verschiebt sich seitlich, die anliegenden Stücke strecken sich, feste Anschlüsse bekommen einen Versatz.
//! - Doppelklick auf einen Knick legt ihn um, Doppelklick auf ein Stück fügt einen Knick ein.
//!   Enden an Geräteanschlüssen werden nie abgerissen.

use crate::base::geometry::hit;
use crate::draw::tools::{DragOut, InputEv, InputOut};
use crate::workspace::Workspace;
use msformat::draw::P;
use msformat::session::wireedit::WireEdit;
use msproject::linemode::{self, LineMode};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Grab {
    End(usize),
    Mid,
}

/// Laufendes Ziehen an einer Leitung.
pub struct WireDrag {
    pub page: i64,
    pub idx: usize,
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
    pub(crate) fn line_geom(&self, page: i64, i: usize) -> Option<[f64; 4]> {
        let o = self.session.as_ref()?.doc(page)?.objects.get(i)?;
        let v = o.raw_nums("line")?;
        (o.raw_kind() == "Line" && v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
    }

    /// Gewählte Leitungsstücke, wenn die Auswahl nur aus Leitungen (und Punkten) besteht.
    pub(crate) fn selected_lines(&self) -> Vec<(usize, [f64; 4])> {
        if self.selection.is_empty() || self.proposal_open() {
            return vec![];
        }
        let Some(doc) = self.session.as_ref().and_then(|s| s.doc(self.sel_page)) else { return vec![] };
        let mut out = Vec::new();
        for &i in &self.selection {
            let Some(o) = doc.objects.get(i) else { return vec![] };
            match o.raw_kind().as_str() {
                "Line" => {
                    if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                        out.push((i, [v[0], v[1], v[2], v[3]]));
                    }
                }
                "Point" => {}
                _ => return vec![],
            }
        }
        out
    }

    fn wire_end_ok(&self, page: i64, idx: usize, end: usize) -> bool {
        self.session.as_ref().map(|s| s.wire_end_free(page, idx, end)).unwrap_or(false)
    }

    /// Griffe der gewählten Leitungen: (Punkt, 0 = Ende oder Knick, 1 = Mitte eines Stücks).
    pub(crate) fn wire_handles(&self, tol: f64) -> Vec<(P, u8)> {
        let page = self.sel_page;
        let lines = self.selected_lines();
        let mut out: Vec<(P, u8)> = Vec::new();
        for (idx, l) in &lines {
            for end in 0..2 {
                let q = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                if out.iter().any(|d| (d.0[0] - q[0]).abs() < 0.01 && (d.0[1] - q[1]).abs() < 0.01) || !self.wire_end_ok(page, *idx, end) {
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

    /// Griff einer gewählten Leitung bei `p`: Knicke und freie Enden zuerst, dann die Mitten.
    pub(crate) fn wire_handle_at(&self, p: P, tol: f64) -> Option<(usize, Grab)> {
        let r = tol * 2.2;
        let near = |q: P| (p[0] - q[0]).abs() <= r && (p[1] - q[1]).abs() <= r;
        let lines = self.selected_lines();
        for (idx, l) in &lines {
            for end in 0..2 {
                let q = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                if near(q) && self.wire_end_ok(self.sel_page, *idx, end) {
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

    /// Leitungsstück unter dem Zeiger (weiterer Fang als bei anderen Objekten).
    fn line_at(&mut self, page: i64, p: P, tol: f64) -> Option<usize> {
        let items = self.page_items(page);
        let doc = self.session.as_ref()?.doc(page)?;
        let locked = self.locked_set(page);
        let ok = |o: usize| doc.objects.get(o).map(|x| x.raw_kind() == "Line" && !x.is_locked() && !locked.contains(&o)).unwrap_or(false);
        hit(&items, p, tol * 1.5, ok)
    }

    /// Liegt ein wählbares Objekt, das keine Leitung ist, in `tol` um `p` und mindestens so nah wie die Leitung `line`?
    /// Was ein Klick bei `p` packt, und dasselbe zeigt der Hover: eine Leitung (zweiter Wert `true`: Leitungsgriff, der ganze Zug)
    /// in 1,5-facher Toleranz, ausser ein anderes Objekt (Gerät, Text, Kennzeichen) liegt mindestens so nah; sonst das nächste
    /// wählbare Objekt in der Toleranz.
    pub(crate) fn pick(&mut self, page: i64, p: P, tol: f64) -> Option<(usize, bool)> {
        if let Some(line) = self.line_at(page, p, tol) {
            let items = self.page_items(page);
            let dl = items.iter().filter(|it| it.obj == Some(line)).map(|it| crate::base::geometry::prim_dist(&it.prim, p)).fold(f64::MAX, f64::min);
            return match self.device_near(page, p, tol, true) {
                Some((dev, d)) if d <= dl + 1e-9 => Some((dev, false)),
                _ => Some((line, true)),
            };
        }
        let items = self.page_items(page);
        let ok = self.selectable(page);
        hit(&items, p, tol, &ok).map(|o| (o, false))
    }

    pub(crate) fn grab_on_line(&self, page: i64, idx: usize, p: P, tol: f64) -> Grab {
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

    fn chain_style(&self, page: i64, idx: usize) -> LineMode {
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

    /// Beginnt ein Ziehen, wenn bei `down` ein Griff oder eine Leitung getroffen ist. `true` = übernommen.
    pub(crate) fn wire_grab(&mut self, ev: &InputEv) -> bool {
        let start = [ev.x, ev.y];
        let page = ev.page;
        if self.sel_page == page {
            if let Some((idx, grab)) = self.wire_handle_at(start, ev.tol) {
                self.tool.wdrag = Some(WireDrag { page, idx, grab, start, to: start, plan: None });
                return true;
            }
        }
        // ein Gerät unter dem Zeiger geht vor, wenn es mindestens so nah ist wie die Leitung: an einem Gerät, das in einer Leitung
        // sitzt, endet die Leitung an seinem Rand, und ein Klick auf das Gerät griffe sonst die Leitung (siehe `pick`)
        let Some((o, true)) = self.pick(page, start, ev.tol) else { return false };
        // eine Auswahl aus Geräten und Leitungen wird als Ganzes verschoben, nicht bearbeitet
        if self.selection.contains(&o) && self.sel_page == page && self.selected_lines().is_empty() {
            return false;
        }
        let grab = self.grab_on_line(page, o, start, ev.tol);
        if !(self.selection.contains(&o) && self.sel_page == page) {
            self.selection = self.session.as_ref().map(|s| s.wire_chain(page, o)).unwrap_or_else(|| vec![o]);
            self.sel_page = page;
        }
        self.tool.wdrag = Some(WireDrag { page, idx: o, grab, start, to: start, plan: None });
        true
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

    /// Zeigerbewegung beim Ziehen: planen und die Vorschau liefern.
    pub(crate) fn wire_drag_move(&mut self, ev: &InputEv, out: &mut InputOut) {
        let Some(mut d) = self.tool.wdrag.take() else { return };
        let raw = [ev.x, ev.y];
        // ein Ende fängt wie das Leitungswerkzeug (Anschluss, Leitungsende, Schnittpunkt, auf Leitung, Raster des Blatts), nur die
        // gezogene Leitung selbst ist kein Ziel: sonst klebte das Ende an ihr, und eine vorbeilaufende Leitung schlüge einen Anschluss
        let (to, snapped) = match d.grab {
            Grab::End(end) => {
                // am gezogenen Ende oder Knick: alle Leitungen, die dort enden, und ein Punkt dort sind kein Ziel
                let skip: Vec<u32> = match self.line_geom(d.page, d.idx) {
                    Some(l) => {
                        let p = if end == 0 { [l[0], l[1]] } else { [l[2], l[3]] };
                        let at = |q: P| (q[0] - p[0]).abs() < 1e-6 && (q[1] - p[1]).abs() < 1e-6;
                        let doc = self.session.as_ref().and_then(|s| s.doc(d.page));
                        let mut v: Vec<u32> = doc
                            .map(|doc| {
                                doc.objects
                                    .iter()
                                    .enumerate()
                                    .filter(|(_, o)| match o.raw_kind().as_str() {
                                        "Line" => o.raw_nums("line").filter(|v| v.len() >= 4).is_some_and(|v| at([v[0], v[1]]) || at([v[2], v[3]])),
                                        "Point" => o.raw_nums("pt").filter(|v| v.len() >= 2).is_some_and(|v| at([v[0], v[1]])),
                                        _ => false,
                                    })
                                    .map(|(i, _)| i as u32)
                                    .collect()
                            })
                            .unwrap_or_default();
                        v.push(d.idx as u32);
                        v
                    }
                    None => vec![d.idx as u32],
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
        d.plan = self.wire_plan(&d, ev.shift);
        out.page = d.page;
        if let Some(plan) = &d.plan {
            let mut hidden: std::collections::BTreeSet<usize> = plan.remove.iter().copied().collect();
            hidden.extend(plan.change.iter().map(|c| c.0));
            hidden.extend(plan.dots.iter().map(|c| c.0));
            let add = plan.add.iter().enumerate().map(|(k, seg)| (*seg, plan.add_from.get(k).copied().or(plan.style_from).map(|v| v as i64).unwrap_or(-1))).collect();
            out.drag = Some(DragOut { d: [0.0, 0.0], hidden: hidden.into_iter().collect(), change: plan.change.clone(), add, dots: plan.dots.clone(), wire: true });
        }
        self.tool.wdrag = Some(d);
    }

    /// Loslassen: Änderung als ein Rückgängig-Schritt anwenden.
    pub(crate) fn wire_drag_end(&mut self, out: &mut InputOut) {
        let Some(d) = self.tool.wdrag.take() else { return };
        out.page = d.page;
        let Some(plan) = d.plan.clone() else { return };
        if self.proposal_open() {
            self.set_message("Erst den Vorschlag der KI übernehmen oder verwerfen.");
            return;
        }
        let pick = match (d.grab, self.line_geom(d.page, d.idx)) {
            (Grab::Mid, Some(l)) => {
                let t = mid_translation(l, d.start, d.to);
                [(l[0] + l[2]) / 2.0 + t[0], (l[1] + l[3]) / 2.0 + t[1]]
            }
            _ => d.to,
        };
        self.checkpoint();
        self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").apply_wire_edit(d.page, &plan, true);
        self.reselect_run(d.page, pick);
        self.touch(d.page);
        out.committed = Some(self.gen);
    }

    /// Der bearbeitete Leitungszug bleibt gewählt.
    fn reselect_run(&mut self, page: i64, pick: P) {
        let s = self.session.as_ref().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
        let first = s.lines_through(page, pick).into_iter().next();
        self.selection = first.map(|i| s.wire_chain(page, i)).unwrap_or_default();
        self.sel_page = page;
    }

    /// Doppelklick: Knick umlegen oder Knick einfügen.
    pub(crate) fn wire_double(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        let page = ev.page;
        if self.sel_page == page {
            if let Some((idx, Grab::End(end))) = self.wire_handle_at(p, ev.tol) {
                self.flip_corner(page, idx, end, out);
                return;
            }
        }
        if let Some(idx) = self.line_at(page, p, ev.tol) {
            self.insert_bend(page, idx, p, ev.tol, out);
        }
    }

    fn insert_bend(&mut self, page: i64, idx: usize, p: P, tol: f64, out: &mut InputOut) {
        let Some(l) = self.line_geom(page, idx) else { return };
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let l2 = (dx * dx + dy * dy).max(1e-9);
        let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
        let q = [a[0] + t * dx, a[1] + t * dy];
        let (grid, zero) = self.grid_of(page);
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
        self.checkpoint();
        if self.session.as_mut().and_then(|s| s.split_wire(page, idx, q)).is_some() {
            self.selection = self.session.as_ref().map(|s| s.wire_chain(page, idx)).unwrap_or_default();
            self.sel_page = page;
            self.touch(page);
            out.committed = Some(self.gen);
            self.set_message("Knick eingefügt, am Griff ziehen.");
        } else {
            self.drop_checkpoint();
        }
    }

    /// Legt einen rechtwinkligen Knick auf die gegenüberliegende Ecke seines Rechtecks.
    fn flip_corner(&mut self, page: i64, idx: usize, end: usize, out: &mut InputOut) {
        let Some(partner) = self.session.as_ref().and_then(|s| s.wire_corner_partner(page, idx, end)) else {
            self.set_message("Nur ein Knick zwischen zwei Leitungen lässt sich umlegen.");
            return;
        };
        let (Some(la), Some(lb)) = (self.line_geom(page, idx), self.line_geom(page, partner)) else { return };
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
        let Some(plan) = self.session.as_ref().and_then(|s| s.plan_wire_end(page, idx, end, q, &straight)) else { return };
        self.checkpoint();
        self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug").apply_wire_edit(page, &plan, true);
        self.reselect_run(page, q);
        self.touch(page);
        out.committed = Some(self.gen);
        self.set_message("Knick umgelegt.");
    }
}
