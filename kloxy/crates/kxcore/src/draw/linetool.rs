//! Wire tool and hover:
//!
//! - the marks of the wire preview (junction, end at a connection, start, crossing): they come from the same rule
//!   as drawing (`kxewf::session::nets::plan_wires_on`, the rule behind `add_wire`), so the preview is exactly the click;
//! - Backspace takes back the last piece of the running wire, a double click ends it;
//! - continuing at the end of a wire takes over its style;
//! - hover in the select tool: ends of the wire, connections of the device (open or used) and one line of information.
//!
//! The UI only draws what comes out here.

use crate::draw::snap::SnapKind;
use crate::draw::tools::{InputEv, InputOut};
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use kxewf::session::default_line_style;
use kxewf::session::nets::{plan_wires_on, wire_geometry, PageGraph};
use kxewf::style::Style;
use kxsdk::geom::device_frames;
use kxsdk::wiring::linemode::{self, LineMode};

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

/// Last computed hover information: page, revision, objects, marks, text.
pub(crate) type HoverCache = RefCell<Option<(i64, u64, Vec<kxmodel::ElementId>, Vec<LineMark>, Option<String>)>>;

/// Cache of the wire geometry: page → (change counter, number of objects, geometry without nets).
pub(crate) type GeomCache = RefCell<HashMap<i64, (u64, usize, Rc<PageGraph>)>>;

/// Same place (to a millionth of a page unit).
fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

impl Workspace {
    /// Wires, junctions and connections of the page without nets (built once per revision like the snap index).
    pub(crate) fn wire_geom(&self, page: i64) -> Option<Rc<PageGraph>> {
        let doc = self.doc.session.as_ref().and_then(|s| s.doc(page))?;
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((g, n, geom)) = self.tool.caches.geom.borrow().get(&page) {
            if *g == gen && *n == doc.objects.len() {
                return Some(geom.clone());
            }
        }
        let geom = Rc::new(wire_geometry(doc));
        let mut cache = self.tool.caches.geom.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(page, (gen, doc.objects.len(), geom.clone()));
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
        self.tool.line_begin = None;
        self.tool.line_style = None;
        self.tool.line_trail.clear();
        self.tool.line_downs.clear();
        self.tool.acquired.clear();
    }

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
        let reach = self.snap_reach(tol) * 1.5;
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

    /// Style for continuing a wire that starts at `p`: the style of the wire that ends there (`End`) or on which
    /// the point lies (`OnLine`, branch). `None` for everything else (connection, grid): then the default style applies.
    pub(crate) fn wire_style_at(&self, page: i64, p: P, kind: SnapKind) -> Option<Style> {
        if !matches!(kind, SnapKind::End | SnapKind::OnLine) {
            return None;
        }
        let s = self.session.as_ref()?;
        let (doc, m) = (s.doc(page)?, s.model(page)?);
        for w in &m.wires {
            let (a, b) = (w.a, w.b);
            let hit = match kind {
                SnapKind::End => same(a, p) || same(b, p),
                _ => on_inside(a, b, p),
            };
            if hit {
                return doc.obj(w.id).map(|o| o.style.clone());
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
        let (grid, _) = self.grid_of(page);
        let mode = self.tool.line_mode;
        let obstacles = if mode == LineMode::Auto {
            let items = self.doc.page_items(page);
            self.doc.session.as_ref().and_then(|s| s.model(page)).map(|m| device_frames(&m, &items)).unwrap_or_default()
        } else {
            vec![]
        };
        linemode::route(mode, self.tool.flip, a, c, &obstacles, grid)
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
                                format!("{} pt, {}°", kxewf::num::fmt_num((len * 10.0).round() / 10.0), kxewf::num::fmt_num((ang * 10.0).round() / 10.0))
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
                    self.tool.line_len.clear();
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
                        self.doc.checkpoint();
                        // a continuation at the end or branch of an existing wire has its style
                        let style = self.tool.line_style.clone().unwrap_or_else(default_line_style);
                        let dots = crate::base::settings::auto_dots();
                        let s = self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                        for seg in &segs {
                            if dots {
                                crate::base::edits::add_wire(s, page, [seg[0], seg[1]], [seg[2], seg[3]], Some(&style));
                            } else {
                                s.add_line(page, [seg[0], seg[1]], [seg[2], seg[3]], &style);
                            }
                        }
                        self.doc.touch(page);
                        out.committed = Some(self.doc.gen);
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
                        self.tool.line_style = self.doc.wire_style_at(ev.page, c, kind);
                        self.tool.line_trail.clear();
                        self.tool.line_downs.clear();
                        self.note_down(raw, 0);
                        self.set_message("Nächsten Punkt angeben (Tab: Knick wechseln, Backspace: zurück, Esc: beenden)");
                    }
                }
                out.snap = Some(c);
            }
            "cancel" => {
                self.tool.line_len.clear();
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
    path.windows(2).filter(|w| !kxsdk::geom::same(w[0], w[1])).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect()
}
