//! Multi-wire tool: mark several pins, all wires run parallel to the target.

use crate::draw::terminals::attach;
use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::workspace::{Document, Workspace};
use kxmodel::P;
use kxsdk::api::geom::same;

/// The parallel wires from the marked points to the target.
fn multi_paths(pts: &[P], target: P) -> Vec<(P, P)> {
    if pts.is_empty() {
        return vec![];
    }
    let (x0, x1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[0]), a.1.max(p[0])));
    let (y0, y1) = pts.iter().fold((f64::MAX, f64::MIN), |a, p| (a.0.min(p[1]), a.1.max(p[1])));
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    // a row of points gets wires across it, a single point follows the pointer
    let vertical = if (x1 - x0) > (y1 - y0) + 0.01 {
        true
    } else if (y1 - y0) > (x1 - x0) + 0.01 {
        false
    } else {
        (target[1] - cy).abs() >= (target[0] - cx).abs()
    };
    pts.iter().map(|p| if vertical { (*p, [p[0], target[1]]) } else { (*p, [target[0], p[1]]) }).filter(|(a, b)| !same(*a, *b)).collect()
}

impl Workspace {
    pub fn start_multi(&mut self) -> String {
        self.tool.cancel();
        self.tool.multi.clear();
        self.tool.tool = Tool::Multi;
        "MEHRFACHLEITUNG Rahmen über die Anschlüsse ziehen (Umschalt+Klick fügt einzelne hinzu)".into()
    }

    fn multi_target(&self, page: i64, raw: P, tol: f64) -> P {
        let (grid, zero) = self.doc.grid_of(page);
        let segs = self.doc.wire_segments(page);
        if self.tool.snap_free.get() {
            return raw;
        }
        attach(&segs, raw, tol * 3.0, self.tool.grid_snap.then_some((grid, zero))).unwrap_or_else(|| if self.tool.grid_snap { crate::base::geometry::snap_grid(raw, zero, grid) } else { raw })
    }

    pub(crate) fn input_multi(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => {
                if let Some((page, a)) = self.tool.multi_band {
                    out.page = page;
                    out.rubber = Some(([a[0], a[1], raw[0], raw[1]], raw[0] < a[0]));
                } else if !self.tool.multi.is_empty() {
                    let target = self.multi_target(ev.page, raw, ev.tol);
                    out.snap = Some(target);
                    out.preview = multi_paths(&self.tool.multi, target).iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
                }
            }
            "down" => {
                if self.tool.multi.is_empty() {
                    self.tool.multi_band = Some((ev.page, raw));
                    return;
                }
                if ev.shift {
                    // add a single pin or take it away again
                    let near = self
                        .doc
                        .pin_marks(ev.page)
                        .iter()
                        .map(|m| m.0)
                        .chain(self.tool.multi.iter().copied())
                        .min_by(|a, b| (a[0] - raw[0]).hypot(a[1] - raw[1]).total_cmp(&(b[0] - raw[0]).hypot(b[1] - raw[1])));
                    if let Some(q) = near.filter(|q| (q[0] - raw[0]).hypot(q[1] - raw[1]) <= ev.tol * 3.0) {
                        match self.tool.multi.iter().position(|x| same(*x, q)) {
                            Some(i) => {
                                self.tool.multi.remove(i);
                            }
                            None => self.tool.multi.push(q),
                        }
                        self.set_message(format!("{} Anschlüsse markiert.", self.tool.multi.len()));
                    }
                    return;
                }
                let target = self.multi_target(ev.page, raw, ev.tol);
                let paths = multi_paths(&self.tool.multi, target);
                if paths.is_empty() {
                    return;
                }
                let page = ev.page;
                let drawn = match self.doc.edit(page, |s| Ok(kxsdk::api::ops::add_wires(s, page, &paths, None, true))) {
                    Ok(done) => done.value.len().min(paths.len()),
                    Err(e) => {
                        self.set_message(e.to_string());
                        return;
                    }
                };
                self.tool.multi.clear();
                self.doc.touch(ev.page);
                out.committed = Some(self.doc.gen);
                self.set_message(format!("{drawn} Leitungen parallel gezogen."));
            }
            "up" => {
                if let Some((page, a)) = self.tool.multi_band.take() {
                    out.page = page;
                    let r = [a[0].min(raw[0]), a[1].min(raw[1]), a[0].max(raw[0]), a[1].max(raw[1])];
                    if r[2] - r[0] <= ev.tol && r[3] - r[1] <= ev.tol {
                        return;
                    }
                    let found = self.doc.multi_points_in(page, r);
                    if found.is_empty() {
                        self.set_message("Im Rahmen liegen keine Anschlüsse.");
                    } else {
                        for p in found {
                            if !self.tool.multi.iter().any(|q| same(*q, p)) {
                                self.tool.multi.push(p);
                            }
                        }
                        self.set_message(format!("{} Anschlüsse markiert. Dorthin klicken, wo die Leitungen hin sollen, Esc bricht ab.", self.tool.multi.len()));
                    }
                }
            }
            "cancel" => {
                if self.tool.multi.is_empty() && self.tool.multi_band.is_none() {
                    self.tool.tool = Tool::Select;
                }
                self.tool.multi.clear();
                self.tool.multi_band = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}

impl Document {
    /// Free pins and open wire ends in the rectangle `r`.
    fn multi_points_in(&self, page: i64, r: [f64; 4]) -> Vec<P> {
        let inside = |p: P| p[0] >= r[0] && p[0] <= r[2] && p[1] >= r[1] && p[1] <= r[3];
        let marks = self.pin_marks(page);
        let segs = self.wire_segments(page);
        let mut free: Vec<P> = marks.iter().filter(|m| !m.1 && inside(m.0)).map(|m| m.0).collect();
        for s in &segs {
            for p in [[s[0], s[1]], [s[2], s[3]]] {
                if !inside(p) {
                    continue;
                }
                let n = segs.iter().filter(|w| same([w[0], w[1]], p) || same([w[2], w[3]], p)).count();
                if n == 1 && !marks.iter().any(|m| same(m.0, p)) {
                    free.push(p);
                }
            }
        }
        if free.is_empty() {
            free = marks.iter().filter(|m| inside(m.0)).map(|m| m.0).collect();
        }
        free.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        free.dedup_by(|a, b| same(*a, *b));
        free
    }
}
