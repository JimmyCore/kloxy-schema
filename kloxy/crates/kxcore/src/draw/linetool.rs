//! Wire tool:
//!
//! - the marks of the wire preview (junction, end at a connection, start, crossing): they come from the same rule
//!   as drawing (`kxmodel::wireplan::plan_wires_on`, the rule behind `add_wire`), so the preview is exactly the click;
//! - Backspace takes back the last piece of the running wire, a double click ends it;
//! - continuing at the end of a wire takes over its style;
//!
//! The UI only draws what comes out here.

use crate::draw::snap::SnapKind;
use crate::draw::tools::{InputEv, InputOut};
use crate::workspace::{Document, Workspace};
use kxmodel::graph::PageGraph;
use kxmodel::wireplan::plan_wires_on;
use kxmodel::P;
use kxsdk::api::geom::device_frames;
use kxsdk::api::wiring::linemode::{self, LineMode};

use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// A mark in the picture: place and kind. Kinds of the wire preview: `dot` (a junction is set), `end` (the wire
/// ends here at a connection), `start` (start of the running wire), `cross` (crosses another without connection). Kinds of the
/// hover: `end_open`, `end_joined` (wire end), `pin_open`, `pin_joined` (device connection).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LineMark {
    pub p: P,
    pub kind: &'static str,
}

/// Cache of the wire geometry: page → (change counter, number of objects, geometry without nets).
pub(crate) type GeomCache = RefCell<HashMap<i64, (u64, usize, Rc<PageGraph>)>>;

/// Same place (to a millionth of a page unit).
pub(super) fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

impl Workspace {
    /// Wires, junctions and connections of the page without nets (built once per revision like the snap index).
    pub(crate) fn wire_geom(&self, page: i64) -> Option<Rc<PageGraph>> {
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        let count = self.doc.model(page)?.order.len();
        if let Some((g, n, geom)) = self.tool.caches.geom.borrow().get(&page) {
            if *g == gen && *n == count {
                return Some(geom.clone());
            }
        }
        let geom = Rc::new(self.doc.wire_geometry(page)?);
        let mut cache = self.tool.caches.geom.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(page, (gen, count, geom.clone()));
        Some(geom)
    }

    /// Marks of the wire preview for the pieces `segs` on page `page`: start of the running wire, junctions that
    /// drawing sets, crossings without connection and the end at a connection (`on_pin`).
    pub(crate) fn line_marks(&self, page: i64, segs: &[[f64; 4]], on_pin: bool) -> Vec<LineMark> {
        let mut v = Vec::new();
        if let Some((bp, p)) = self.tool.line_begin {
            if bp == page {
                v.push(LineMark { p, kind: "start" });
            }
        }
        if segs.is_empty() {
            return v;
        }
        if let Some(g) = self.wire_geom(page) {
            let plan = plan_wires_on(&g, segs, crate::base::settings::auto_dots());
            v.extend(plan.dots.into_iter().map(|p| LineMark { p, kind: "dot" }));
            v.extend(plan.crossings.into_iter().map(|p| LineMark { p, kind: "cross" }));
        }
        if on_pin {
            if let Some(last) = segs.last() {
                v.push(LineMark { p: [last[2], last[3]], kind: "end" });
            }
        }
        v
    }

    /// Takes back the last piece set of the running wire (Backspace with an empty length input). The wire runs on from the
    /// previous point; if nothing is left to take back, the start point is dropped. One undo step per piece.
    pub(crate) fn line_back(&mut self, out: &mut InputOut) {
        let Some((page, _)) = self.tool.line_from else { return };
        out.page = page;
        let top = self.doc.step_mark();
        let had_pieces = !self.tool.line_trail.is_empty();
        match self.tool.line_trail.last().copied() {
            // the top undo step is still our piece (nothing else changed in between)
            Some((tp, prev, id)) if tp == page && id == top => {
                self.tool.line_trail.pop();
                if self.undo() {
                    self.automations.line_back();
                    self.tool.line_from = Some((page, prev));
                    out.snap = Some(prev);
                    out.committed = Some(self.doc.gen);
                    self.set_message("Letztes Stück zurückgenommen");
                    return;
                }
            }
            _ => {}
        }
        self.end_line();
        self.set_message(if had_pieces { "Leitung beendet: seitdem hat sich etwas anderes geändert" } else { "Startpunkt entfernt" });
    }

    /// Remembers a click of the running wire (raw pointer place, number of the undo step created or 0); only the last two count.
    pub(crate) fn note_down(&mut self, raw: P, step: u64) {
        self.tool.line_downs.push((raw, step));
        if self.tool.line_downs.len() > 2 {
            self.tool.line_downs.remove(0);
        }
    }

    /// Double click: the UI reports it after the second click. If that click, a few pixels beside the first, set a point of its
    /// own (the snap jumped to another grid point), that piece is taken back again, without an entry in the
    /// redo list: the wire ends at the point of the first click. Only if both clicks set pieces and nothing else
    /// happened since (the top undo step is that of the second click).
    pub(crate) fn drop_double_piece(&mut self, tol: f64, out: &mut InputOut) {
        let &[(r0, s0), (r1, s1)] = self.tool.line_downs.as_slice() else { return };
        if s0 == 0 || s1 == 0 || (r1[0] - r0[0]).hypot(r1[1] - r0[1]) > tol {
            return;
        }
        let Some((page, _)) = self.tool.line_from else { return };
        match self.tool.line_trail.last().copied() {
            Some((tp, _, id)) if tp == page && id == s1 && self.doc.step_mark() == s1 => {
                self.tool.line_trail.pop();
                if self.undo_discard() {
                    out.committed = Some(self.doc.gen);
                }
            }
            _ => {}
        }
    }

    /// The running wire is finished (without discarding anything): start, track and style go.
    pub(crate) fn end_line(&mut self) {
        self.tool.line_from = None;
        self.tool.line_len.clear();
        self.tool.snap_hold.set(None);
        self.tool.line_begin = None;
        self.tool.line_like = None;
        self.tool.line_trail.clear();
        self.tool.line_downs.clear();
        self.tool.acquired.clear();
    }
}

impl Document {
    /// Wires, junctions and pins of page `page` without the nets.
    pub(crate) fn wire_geometry(&self, page: i64) -> Option<PageGraph> {
        let k = self.kloxy.as_ref()?;
        k.wire_geometry(k.sheet_numbered(page)?)
    }

    /// Wire to continue when a wire starts at `p`: the wire that ends there (`End`) or on which
    /// the point lies (`OnLine`, branch). `None` for everything else (connection, grid): then the default style applies.
    pub(crate) fn wire_at(&self, page: i64, p: P, kind: SnapKind) -> Option<kxmodel::ElementId> {
        if !matches!(kind, SnapKind::End | SnapKind::OnLine) {
            return None;
        }
        let m = self.model(page)?;
        for w in &m.wires {
            let (a, b) = (w.a, w.b);
            let hit = match kind {
                SnapKind::End => same(a, p) || same(b, p),
                _ => on_inside(a, b, p),
            };
            if hit {
                return Some(w.id);
            }
        }
        None
    }
}

/// `p` lies inside the segment a–b (not at the ends), to 0.06.
fn on_inside(a: P, b: P, p: P) -> bool {
    if same(a, p) || same(b, p) {
        return false;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return false;
    }
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    ((a[0] + t * dx - p[0]).powi(2) + (a[1] + t * dy - p[1]).powi(2)).sqrt() < 0.06
}

impl Workspace {
    /// Route from `a` to `c` in the chosen mode as pieces.
    pub(super) fn wire_route(&mut self, page: i64, a: P, c: P) -> Vec<P> {
        let (grid, _) = self.doc.grid_of(page);
        let mode = self.tool.line_mode;
        let obstacles = if mode == LineMode::Auto {
            let items = self.doc.page_items(page);
            self.doc.model(page).map(|m| device_frames(&m, &items)).unwrap_or_default()
        } else {
            vec![]
        };
        linemode::route(mode, self.tool.flip, a, c, &obstacles, grid)
    }

    /// Apply the entire preview in one edit. Refusal must leave both the wire and its undo trail intact.
    pub(super) fn draw_wire(&mut self, page: i64, pieces: Vec<(P, P)>) -> Result<(), kxmodel::edit::EditError> {
        use kxmodel::edit::Edit;
        let like = self.tool.line_like;
        let junctions = crate::base::settings::auto_dots();
        self.doc.edit(page, |s| {
            kxsdk::api::ops::apply(s, page, |sheet| match like {
                Some(like) => Edit::AddWiresLike { sheet, pieces, like, junctions },
                None => Edit::AddWires { sheet, pieces, stroke: None, junctions },
            })
        })?;
        Ok(())
    }

    pub(super) fn input_line(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, tr) = self.snap_track(ev.page, raw, ev.tol, from);
                out.tracks = tr;
                out.snap = Some(c);
                // pins of the device near the pointer before snapping grabs one (Alt: free, then not)
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                if let Some((page, a)) = self.tool.line_from {
                    if page == ev.page {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        // marks: start, junctions, crossings, end at a pin (the same rule as drawing)
                        out.line_marks = self.line_marks(page, &segs, on_pin);
                        out.preview = segs;
                        self.tool.line_cursor = raw;
                        out.hint = Some(if self.tool.line_len.is_empty() {
                            let n = path.len();
                            if n >= 2 {
                                let (len, ang) = linemode::length_angle(path[n - 2], path[n - 1]);
                                format!("{} pt, {}°", kxmodel::num::fmt_num((len * 10.0).round() / 10.0), kxmodel::num::fmt_num((ang * 10.0).round() / 10.0))
                            } else {
                                String::new()
                            }
                        } else {
                            format!("Länge {}▏ pt, Enter", self.tool.line_len)
                        });
                    }
                }
            }
            "flip" => self.tool.flip = !self.tool.flip,
            // digit (0 to 9), 10 = comma, 11 = backspace: type the length of the running wire; without a typed length
            // backspace takes back the last piece of the wire
            "digit" => {
                let Some((page, _)) = self.tool.line_from else { return };
                match ev.x as u8 {
                    d @ 0..=9 => {
                        if self.tool.line_len.len() < 8 {
                            self.tool.line_len.push((b'0' + d) as char);
                        }
                    }
                    10 => {
                        if !self.tool.line_len.contains('.') {
                            if self.tool.line_len.is_empty() {
                                self.tool.line_len.push('0');
                            }
                            self.tool.line_len.push('.');
                        }
                    }
                    _ if self.tool.line_len.is_empty() => {
                        self.line_back(out);
                        self.idle_marks(out);
                        return;
                    }
                    _ => {
                        self.tool.line_len.pop();
                    }
                }
                let cur = self.tool.line_cursor;
                out.snap = Some(self.snap_point(page, cur, ev.tol).0);
                out.hint = Some(if self.tool.line_len.is_empty() { String::new() } else { format!("Länge {}▏ pt, Enter", self.tool.line_len) });
                out.page = page;
            }
            // backspace as an input of its own (command): take back the last piece
            "back" => {
                self.tool.line_len.clear();
                self.line_back(out);
            }
            // a double click ends the wire: the second click placed no point (same spot), now it ends
            "double" => {
                if let Some((page, _)) = self.tool.line_from {
                    out.page = page;
                    self.drop_double_piece(ev.tol, out);
                    self.end_line();
                    self.set_message("Leitung beendet");
                }
            }
            // Enter: draw the typed length, else end the wire
            "finish" => {
                let Some((page, a)) = self.tool.line_from else { return };
                out.page = page;
                if self.tool.line_len.is_empty() {
                    self.end_line();
                    self.set_message("Leitung beendet");
                } else {
                    self.line_by_length(page, a, out);
                }
            }
            "down" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, _) = self.snap_track(ev.page, raw, ev.tol, from);
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                let kind = self.tool.snap_kind.get();
                match self.tool.line_from {
                    Some((page, a)) if page == ev.page => {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        if segs.is_empty() {
                            self.note_down(raw, 0);
                            return;
                        }
                        let pieces = segs.iter().map(|seg| ([seg[0], seg[1]], [seg[2], seg[3]])).collect();
                        if let Err(e) = self.draw_wire(page, pieces) {
                            self.set_message(e.to_string());
                            self.note_down(raw, 0);
                            return;
                        }
                        out.committed = Some(self.doc.gen);
                        self.automations.drawn(page, "draw_wire", || serde_json::json!({"points":path}));
                        self.tool.line_trail.push((page, a, self.doc.step_mark()));
                        // an end at a pin ends the wire, else it goes on from the end point
                        if on_pin {
                            self.end_line();
                        } else {
                            self.tool.line_from = Some((page, c));
                            let id = self.doc.step_mark();
                            self.note_down(raw, id);
                        }
                        self.set_message(if on_pin { "Leitung am Anschluss beendet" } else { "Nächsten Punkt angeben oder Esc" });
                    }
                    _ => {
                        self.tool.line_from = Some((ev.page, c));
                        self.tool.line_begin = Some((ev.page, c));
                        self.tool.line_cursor = c;
                        self.tool.line_len.clear();
                        self.tool.line_like = self.doc.wire_at(ev.page, c, kind);
                        self.tool.line_trail.clear();
                        self.tool.line_downs.clear();
                        self.note_down(raw, 0);
                        self.set_message("Nächsten Punkt angeben (Tab: Knick wechseln, Backspace: zurück, Esc: beenden)");
                    }
                }
                out.snap = Some(c);
            }
            "cancel" => {
                self.end_line();
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
        // except on a move (there the marks belong to the preview) the start of the running wire shows as a ring
        if ev.kind != "move" {
            self.idle_marks(out);
        }
    }

    /// Marks without a preview: the start of the running wire.
    pub(super) fn idle_marks(&self, out: &mut InputOut) {
        if let Some((page, _)) = self.tool.line_from {
            out.line_marks = self.line_marks(page, &[], false);
        }
    }
}

/// The pieces of a route (without pieces of length zero).
fn segments_of(path: &[P]) -> Vec<[f64; 4]> {
    path.windows(2).filter(|w| !kxsdk::api::geom::same(w[0], w[1])).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect()
}
