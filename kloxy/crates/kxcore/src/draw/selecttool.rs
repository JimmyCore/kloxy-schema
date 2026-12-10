//! Select tool: hit, frame, drag and grips of the selection.

use crate::base::geometry::{hit_near, in_rect, snap_grid};
use crate::draw::tools::{Drag, DragOut, InputEv, InputOut};
use crate::workspace::Workspace;
use kxewf::draw::P;

impl Workspace {
    pub(crate) fn expand(&self, page: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let v = self.doc.model(page).map(|m| m.expand_groups(ids)).unwrap_or_default();
        crate::plant::plcnatdraw::with_rows(self, page, v)
    }

    pub(crate) fn input_select(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        match ev.kind.as_str() {
            "double" => {
                // PLC channel box: choose the channel (list of all cards) instead of following the reference
                if crate::plant::plcdraw::pick_box_at(self, ev) {
                    out.open_cmd = Some("plc.pick");
                } else if !self.follow_at(ev, false) && !self.edit_text_at(ev, out) {
                    self.wire_double(ev, out);
                }
            }
            // Ctrl+click: follow the device's reference, else like an ordinary click
            "follow" => {
                if !self.follow_at(ev, true) {
                    for kind in ["down", "up"] {
                        let e = InputEv { kind: kind.into(), page: ev.page, x: ev.x, y: ev.y, tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
                        self.input_select(&e, out);
                    }
                }
            }
            "move" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_move(ev, out);
                } else if let Some(dr) = &self.tool.drag {
                    let (grid, zero) = self.doc.grid_of(dr.page);
                    let raw = [p[0] - dr.start[0], p[1] - dr.start[1]];
                    // the selection moves only after more than the snap tolerance (a jitter when clicking moves nothing)
                    let exceeded = dr.active || raw[0].hypot(raw[1]) > ev.tol;
                    let r6 = |v: f64| (v * 1e6).round() / 1e6;
                    let d = if !exceeded {
                        [0.0, 0.0]
                    } else if dr.exact || !self.snapping() {
                        raw
                    } else if let Some(a) = dr.anchor {
                        // absolute: the reference point lands on the grid, even if the selection was off grid
                        let t = snap_grid([a[0] + raw[0], a[1] + raw[1]], zero, grid);
                        [r6(t[0] - a[0]), r6(t[1] - a[1])]
                    } else {
                        [(raw[0] / grid).round() * grid, (raw[1] / grid).round() * grid]
                    };
                    let (page, moved) = (dr.page, dr.moved.clone());
                    // guides: same height or line as pins of other devices, middle of a path (pulls only without Alt)
                    let mut d = d;
                    if exceeded && !dr.pins.is_empty() {
                        let pins: Vec<P> = dr.pins.iter().map(|q| [q[0] + d[0], q[1] + d[1]]).collect();
                        let frame = dr.frame.map(|f| [f[0] + d[0], f[1] + d[1], f[2] + d[0], f[3] + d[1]]);
                        // a snapped target point (move tool) stays where it is, and a large block (more than a few
                        // devices) follows the grid: there only show lines, do not pull
                        let own = crate::draw::align::own_set(&dr.pins);
                        let pull = !dr.exact && dr.pins.len() <= crate::draw::align::PULL_MAX_PINS;
                        let al = self.align_guides(page, &pins, frame, &own, ev.tol, pull, [raw[0] - d[0], raw[1] - d[1]]);
                        d = [r6(d[0] + al.shift[0]), r6(d[1] + al.shift[1])];
                        out.guides = al.guides;
                    }
                    let router = self.doc.follow_router(page, &moved, d);
                    let s = self.doc.session.as_ref().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                    let plan = s.plan_move_attached(page, &moved, d, &|a, c, axis| router.route(a, c, axis));
                    out.drag = Some(DragOut::of_plan(d, &moved, &plan, false));
                    out.page = page;
                    if let Some(dr) = &mut self.tool.drag {
                        dr.d = d;
                        dr.active |= exceeded;
                    }
                } else if let Some((page, a, _)) = self.tool.rubber {
                    self.tool.rubber = Some((page, a, p));
                    out.page = page;
                    out.rubber = Some(([a[0], a[1], p[0], p[1]], p[0] < a[0] && crate::base::settings::crossing_select()));
                } else {
                    // the hover shows what a click would grab (`pick`), with the fitting pointer (see `draw::feedback`)
                    self.select_hover(ev, out);
                }
            }
            "down" => {
                if !ev.shift && self.wire_grab(ev) {
                    out.page = ev.page;
                    return;
                }
                let (items, grid) = self.doc.page_hits(ev.page);
                // the same choice as the hover and the wire grip (`pick`)
                let found = self.doc.pick(ev.page, p, ev.tol).map(|x| x.0);
                let is_line = |w: &Self, o: kxmodel::ElementId| w.doc.model(ev.page).is_some_and(|m| m.is_line(o));
                match found {
                    Some(o) => {
                        // a wire: the whole run as with an ordinary click (`wire_grab`), also with Shift
                        let group = if is_line(self, o) { self.doc.wire_chain(ev.page, o) } else { self.expand(ev.page, &[o]) };
                        // without Shift the hit object is enough: a mixed selection (device and a piece of a run) stays
                        // whole when dragging; with Shift the whole group toggles
                        let already = self.view.sel_page() == ev.page && if ev.shift { group.iter().all(|i| self.view.selection().contains(i)) } else { self.view.selection().contains(&o) };
                        if ev.shift {
                            let mut cur = if self.view.sel_page() == ev.page { self.sel_ids() } else { Vec::new() };
                            if already {
                                cur.retain(|i| !group.contains(i));
                            } else {
                                for g in group {
                                    if !cur.contains(&g) {
                                        cur.push(g);
                                    }
                                }
                            }
                            self.select_ids(ev.page, cur);
                            self.tool.drag = None;
                        } else {
                            if !already {
                                self.select_ids(ev.page, group);
                            }
                            // dragging moves through the EWF session so far
                            if self.doc.session.is_none() {
                                return;
                            }
                            let sel = self.sel_ids();
                            let anchor = self.doc.drag_anchor(ev.page, &sel);
                            let (pins, frame) = self.doc.drag_pins(ev.page, &sel);
                            self.tool.drag = Some(Drag { page: ev.page, start: p, moved: sel, d: [0.0, 0.0], anchor, active: false, exact: false, pins, frame });
                        }
                    }
                    None => {
                        // hit an object the user locked: remember it so that "Entsperren" knows which
                        let locked = self.doc.locked_set(ev.page);
                        let touched = if locked.is_empty() {
                            None
                        } else {
                            let ok = |o: kxmodel::ElementId| locked.contains(&o);
                            hit_near(&items, &grid, p, ev.tol, ok)
                        };
                        self.tool.locked_click = touched.map(|o| (ev.page, self.doc.gen, o));
                        if touched.is_some() {
                            self.set_message("Gesperrt, Entsperren: Strg+Umschalt+L");
                        }
                        if !ev.shift {
                            self.view.clear_selection();
                        }
                        self.tool.drag = None;
                        self.tool.rubber = Some((ev.page, p, p));
                        self.view.set_sel_page(ev.page);
                    }
                }
            }
            "up" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_end(out);
                } else if let Some(dr) = self.tool.drag.take() {
                    out.page = dr.page;
                    if dr.d[0].abs() > 1e-9 || dr.d[1].abs() > 1e-9 {
                        self.doc.checkpoint();
                        self.doc.move_following(dr.page, &dr.moved, dr.d);
                        // ids stay when moving: so does the selection
                        self.select_ids(dr.page, dr.moved.iter().copied());
                        self.doc.touch(dr.page);
                        out.committed = Some(self.doc.gen);
                        self.propose_autoconnect(dr.page);
                    }
                } else if let Some((page, a, b)) = self.tool.rubber.take() {
                    out.page = page;
                    let r = [a[0], a[1], b[0], b[1]];
                    // a click (no frame) on a field of the title block opens its value
                    if (r[2] - r[0]).abs() <= ev.tol && (r[3] - r[1]).abs() <= ev.tol && !ev.shift {
                        if let Some(f) = self.doc.form_field_at(page, b, ev.tol) {
                            // change directly at the field where possible; else open the dialog
                            if f.editable {
                                out.edit_field = Some(f);
                            } else {
                                out.open_cmd = Some(f.cmd);
                            }
                        }
                    }
                    if (r[2] - r[0]).abs() > ev.tol && (r[3] - r[1]).abs() > ev.tol {
                        let items = self.doc.page_items(page);
                        let ids = {
                            let ok = self.doc.selectable(page);
                            // only what is fully enclosed: a wire running through the frame stays unselected (points and devices
                            // on it can so be selected alone). With the setting "kreuzend" like AutoCAD: from right to left
                            // everything touched
                            let crossing = b[0] < a[0] && crate::base::settings::crossing_select();
                            in_rect(&items, r, !crossing, &ok)
                        };
                        let ids = self.expand(page, &ids);
                        if ev.shift {
                            let mut cur = if self.view.sel_page() == page { self.sel_ids() } else { Vec::new() };
                            cur.extend(ids);
                            self.select_ids(page, cur);
                        } else {
                            self.select_ids(page, ids);
                        }
                    }
                }
            }
            _ => self.tool.cancel(),
        }
    }
}
