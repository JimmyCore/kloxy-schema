//! Place symbol: the tool's **plan**. On every move the core works out what a click would do now and reports it
//! (`InputOut::place_plan`): insertion point (with magnet to wires and pins), the wires the device is spliced into,
//! the gap between them, pins (connected or open), the next tag and hints. The click applies the **same** plan:
//! insertion point as reported, wires cut via `kxmodel::graph::plan_break_wires`, the same rule by which
//! `Session::place_symbol_ops` splits the wires.
//!
//! Rotate and mirror (R, Shift+R) live in the tool (`ToolState::place_rot`, `place_mirror`); the UI fetches the ghost image
//! once per orientation (`ipc symbol` with rotation), not on every move. Alt: free, no snapping and no splicing.
//!
//! The cost per move stays small: pins of the symbol once per orientation, wires and points from the snap index.

use crate::base::geometry::snap_grid;
use crate::commands::CommandOut;
use crate::draw::snap::{SnapIndex, SnapKind};
use crate::draw::tools::{InputEv, InputOut, Tool};
use crate::out::{no, out};
use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use kxewf::library::SymbolFile;
use kxewf::session::{ops_of, transform_point, Transform};
use kxmodel::edit::{Edit, Splice, Turn};
use kxmodel::graph::plan_break_wires;
use serde::Serialize;
use std::collections::HashSet;
use std::rc::Rc;

/// Tolerance for a pin to lie on a wire end or point (same as `wires::EPS`).
const SAME: f64 = 0.01;
/// At most this many pins of the symbol produce candidates for the magnet.
const MAX_PINS: usize = 32;
/// The magnet tries at most this many shifts.
const MAX_SHIFTS: usize = 48;

/// One pin of the symbol in the plan.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlanPin {
    pub p: P,
    /// will be connected (end of a split wire, wire end, or a pin at the same spot)
    pub connected: bool,
}

/// What a click with the symbol tool would do now.
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct PlacePlan {
    pub id: String,
    /// Rotation in quarter turns (0 to 3) and mirroring: determine the ghost image
    pub rot: u8,
    pub mirror: bool,
    /// Insertion point (snapped, with magnet)
    pub at: P,
    /// the insertion point was pulled onto a wire or a pin
    pub magnet: bool,
    /// a click splits wires (splicing in)
    pub bind: bool,
    pub pins: Vec<PlanPin>,
    /// Wires the device is spliced into (whole pieces, for now)
    pub wires: Vec<[f64; 4]>,
    /// Stretches the click cuts out of these wires
    pub gaps: Vec<[f64; 4]>,
    /// Tag the device gets (empty: none)
    pub tag: String,
    /// Hint at the pointer
    pub hint: String,
    /// in the other rotation the device would fit into a wire
    pub turn: bool,
    /// Suggestions where the free pins could be connected (dashed; only when the pointer rests)
    pub auto: Vec<[f64; 4]>,
    /// Guide lines: same height or alignment as a pin of another device, middle of a path (see `draw::align`)
    #[serde(skip)]
    pub guides: Vec<[f64; 4]>,
    /// Wires the click does not split (a branch would otherwise float free inside the device)
    #[serde(skip)]
    pub keep: Vec<kxmodel::ElementId>,
}

/// Geometry of the symbol in the chosen orientation (once per symbol, rotation and mirroring).
pub(crate) struct PlaceGeom {
    pub id: String,
    pub name: String,
    pub rot: u8,
    pub mirror: bool,
    pub sym: Rc<SymbolFile>,
    pub ops: Vec<Transform>,
    /// Pins relative to the insertion point, in this orientation
    pub pins: Vec<P>,
    /// the same, turned a further quarter (for the hint "R: passend drehen")
    pub pins_turn: Vec<P>,
    /// Frame of the symbol (x0, y0, x1, y1) relative to the insertion point, in this orientation
    pub frame: [f64; 4],
}

fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < SAME && (a[1] - b[1]).abs() < SAME
}

fn add(a: P, b: P) -> P {
    [a[0] + b[0], a[1] + b[1]]
}

/// Result of checking a position: split wires, connection per pin and the number of connected pins.
struct Eval {
    splits: Vec<kxmodel::graph::WireSplit>,
    conn: Vec<bool>,
    score: usize,
    /// Wires that are not split because a branch, point or pin lies on the stretch between the pins (it would float free inside the device)
    keep: Vec<kxmodel::ElementId>,
}

/// Is there a snap index candidate (wire end, point, pin) strictly inside the axis-parallel stretch a–b?
fn carries(ix: &SnapIndex, a: P, b: P) -> bool {
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let half = (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) / 2.0 + SAME;
    ix.within(mid, half).into_iter().any(|i| {
        let p = ix.pts[i as usize].p;
        if same(p, a) || same(p, b) {
            return false;
        }
        if (a[0] - b[0]).abs() < SAME {
            (p[0] - a[0]).abs() < SAME && p[1] > a[1].min(b[1]) + SAME && p[1] < a[1].max(b[1]) - SAME
        } else if (a[1] - b[1]).abs() < SAME {
            (p[1] - a[1]).abs() < SAME && p[0] > a[0].min(b[0]) + SAME && p[0] < a[0].max(b[0]) - SAME
        } else {
            false
        }
    })
}

/// Checks the position `pins` (absolute): which wires a click splits (`bind`) and which pins are connected.
/// Locked wires (`locked`: object ids) are never split (the lock would otherwise be lost with the wire's position).
fn eval(ix: &SnapIndex, pins: &[P], bind: bool, locked: &HashSet<kxmodel::ElementId>) -> Eval {
    let mut ids: Vec<u32> = Vec::new();
    for p in pins {
        ids.extend(ix.segs_near(*p, 0.02));
    }
    ids.sort_unstable();
    ids.dedup();
    ids.retain(|i| !locked.contains(&ix.seg_obj[*i as usize]));
    // `idx` of a split: the piece in the snap index
    let mut splits = if bind { plan_break_wires(ids.iter().map(|i| (*i as usize, ix.segs[*i as usize])), pins) } else { vec![] };
    // a branch on the cut-out stretch: this wire stays whole (the click gets it as locked)
    let keep: Vec<kxmodel::ElementId> = splits.iter().filter(|s| carries(ix, [s.first[2], s.first[3]], [s.second[0], s.second[1]])).map(|s| ix.seg_obj[s.idx]).collect();
    splits.retain(|s| !keep.contains(&ix.seg_obj[s.idx]));
    // a symbol with a single pin (terminal) sitting mid-wire is connected; for multi-pin symbols only splicing or a wire end counts
    // (otherwise the magnet would pull a crosswise device onto the wire by one pin)
    let single = pins.len() == 1;
    let conn: Vec<bool> = pins
        .iter()
        .map(|p| {
            splits.iter().any(|s| same(*p, [s.first[2], s.first[3]]) || same(*p, [s.second[0], s.second[1]]))
                || ix.within(*p, 0.02).iter().any(|i| same(ix.pts[*i as usize].p, *p))
                || (single && ix.lines_at(*p) > 0)
        })
        .collect();
    let score = conn.iter().filter(|c| **c).count();
    Eval { splits, conn, score, keep }
}

/// The best shift of the insertion point `c`: candidates are putting a pin onto a horizontal or vertical wire (across the wire only)
/// and onto a pin or wire end within `reach`. The position with the most connected pins wins; on a tie the smallest shift
/// (shift zero wins if it already fits).
fn best_shift(ix: &SnapIndex, c: P, rel: &[P], reach: f64, bind: bool, locked: &HashSet<kxmodel::ElementId>) -> (P, Eval) {
    let mut shifts: Vec<P> = vec![[0.0, 0.0]];
    for r in rel.iter().take(MAX_PINS) {
        let p = add(c, *r);
        for i in ix.segs_near(p, reach) {
            let s = ix.segs[i as usize];
            if (s[0] - s[2]).abs() < SAME {
                let (lo, hi) = (s[1].min(s[3]), s[1].max(s[3]));
                let dx = s[0] - p[0];
                if dx.abs() <= reach && p[1] > lo + SAME && p[1] < hi - SAME {
                    shifts.push([dx, 0.0]);
                }
            } else if (s[1] - s[3]).abs() < SAME {
                let (lo, hi) = (s[0].min(s[2]), s[0].max(s[2]));
                let dy = s[1] - p[1];
                if dy.abs() <= reach && p[0] > lo + SAME && p[0] < hi - SAME {
                    shifts.push([0.0, dy]);
                }
            }
        }
        for i in ix.within(p, reach) {
            let q = ix.pts[i as usize].p;
            let d = [q[0] - p[0], q[1] - p[1]];
            if d[0].hypot(d[1]) <= reach {
                shifts.push(d);
            }
        }
        if shifts.len() >= MAX_SHIFTS {
            break;
        }
    }
    shifts.dedup_by(|a, b| same(*a, *b));
    let mut best: Option<(usize, f64, P, Eval)> = None;
    for d in shifts.into_iter().take(MAX_SHIFTS) {
        let at = add(c, d);
        let abs: Vec<P> = rel.iter().map(|r| add(at, *r)).collect();
        let e = eval(ix, &abs, bind, locked);
        let len = d[0].hypot(d[1]);
        let better = match &best {
            None => true,
            Some((s, l, _, _)) => e.score > *s || (e.score == *s && len + 1e-9 < *l),
        };
        if better {
            best = Some((e.score, len, d, e));
        }
    }
    let (_, _, d, e) = best.expect("die Verschiebung null ist immer dabei");
    (d, e)
}

impl Workspace {
    /// Prepare symbol, rotation and pins for the tool (once per symbol and orientation).
    pub(crate) fn ensure_place_geom(&mut self) -> Option<Rc<PlaceGeom>> {
        let id = self.tool.place.clone()?;
        let (rot, mirror) = (self.tool.place_rot, self.tool.place_mirror);
        if let Some(g) = &self.tool.place_geom {
            if g.id == id && g.rot == rot && g.mirror == mirror {
                return Some(g.clone());
            }
        }
        let info = self.doc.book.find(&id)?;
        let sym = self.doc.book.symbol(&info.path)?;
        let ops = ops_of(rot, mirror);
        let turned = |extra: Option<Transform>| -> Vec<P> {
            sym.pins()
                .into_iter()
                .map(|(_, p)| {
                    let mut q = p;
                    for op in ops.iter().copied().chain(extra) {
                        q = transform_point(op, [0.0, 0.0], q);
                    }
                    q
                })
                .collect()
        };
        // Frame = what the device draws (like `device_frames` after placing), not the library frame: that one is larger than
        // the image, and a connection from an edge pin outwards would count as "through the device"
        let mut frame = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for prim in kxewf::draw::symbol_prims_ops(&sym, [0.0, 0.0], &ops) {
            let b = kxsdk::geom::prim_bbox(&prim);
            if b.iter().all(|v| v.is_finite()) {
                frame = [frame[0].min(b[0]), frame[1].min(b[1]), frame[2].max(b[2]), frame[3].max(b[3])];
            }
        }
        if frame[0] > frame[2] {
            frame = [0.0; 4];
        }
        let g = Rc::new(PlaceGeom { id, name: info.name.clone(), rot, mirror, pins: turned(None), pins_turn: turned(Some(Transform::Rot90)), frame, ops, sym });
        self.tool.place_geom = Some(g.clone());
        Some(g)
    }

    /// The tag the device would get at `at`, with the path rule as it will be named (once per sheet state, symbol and path;
    /// per place when the index follows the reading order).
    fn place_tag_preview(&mut self, page: i64, g: &PlaceGeom, at: P) -> String {
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        let place = self.doc.tag_place_key(page, at);
        if let Some((p, n, id, k, t)) = &self.tool.place_tag {
            if *p == page && *n == gen && *id == g.id && *k == place {
                return t.clone();
            }
        }
        let tag = self.doc.default_tag(page, &g.sym, at).unwrap_or_default();
        self.tool.place_tag = Some((page, gen, g.id.clone(), place, tag.clone()));
        // the sheet changed (place, undo, delete): earlier connection suggestions no longer apply
        self.tool.place_auto = None;
        tag
    }

    /// The plan for pointer `raw` on `page`: the same path for the move (preview) and the click. `alt`: free.
    /// Also returns the symbol and the steps (rotate, mirror) for placing.
    pub(crate) fn plan_place(&mut self, page: i64, raw: P, tol: f64, alt: bool) -> Option<(PlacePlan, Rc<PlaceGeom>)> {
        let g = self.ensure_place_geom()?;
        let ix = self.snap_index(page)?;
        let binds = self.doc.place_binds(page, &g.sym);
        let (grid, zero) = self.doc.grid_of(page);
        let c = if alt || !self.tool.grid_snap { raw } else { snap_grid(raw, zero, grid) };
        let bind = binds && !alt;
        let reach = self.doc.snap_reach(tol);
        let locked = self.doc.locked_set(page);
        let (mut shift, mut ev) = if alt { ([0.0, 0.0], eval(&ix, &g.pins.iter().map(|r| add(c, *r)).collect::<Vec<_>>(), false, &locked)) } else { best_shift(&ix, c, &g.pins, reach, bind, &locked) };
        // Guide lines: same height as other devices, path middle. They may pull only if the magnet did not pull onto a wire or a
        // pin (splicing comes first)
        let guides = if alt {
            vec![]
        } else {
            // only if nothing is connected: a pin on a wire end or another pin stays there
            let pull = shift == [0.0, 0.0] && ev.splits.is_empty() && ev.score == 0;
            let base = add(c, shift);
            let pins: Vec<P> = g.pins.iter().map(|r| add(base, *r)).collect();
            let f = g.frame;
            let al = self.align_guides(page, &pins, Some([base[0] + f[0], base[1] + f[1], base[0] + f[2], base[1] + f[3]]), &Default::default(), tol, pull, [raw[0] - base[0], raw[1] - base[1]]);
            if al.shift != [0.0, 0.0] {
                shift = add(shift, al.shift);
                ev = eval(&ix, &g.pins.iter().map(|r| add(add(c, shift), *r)).collect::<Vec<_>>(), bind, &locked);
            }
            al.guides
        };
        let at = add(c, shift);
        let abs: Vec<P> = g.pins.iter().map(|r| add(at, *r)).collect();
        // would it fit in the other rotation?
        let turn = bind && ev.score == 0 && !g.pins_turn.is_empty() && best_shift(&ix, c, &g.pins_turn, reach, true, &locked).1.score > 0;
        let tag = self.place_tag_preview(page, &g, at);
        let hint = if !ev.splits.is_empty() {
            let n = ev.splits.len();
            if n == 1 {
                "Klick bindet in die Leitung ein, Alt: nur ablegen".to_string()
            } else {
                format!("Klick bindet in {n} Leitungen ein, Alt: nur ablegen")
            }
        } else if !ev.keep.is_empty() {
            "Abzweig zwischen den Anschlüssen: hier nicht setzbar, Alt: nur ablegen".to_string()
        } else if turn {
            "R: passend drehen".to_string()
        } else {
            String::new()
        };
        // open suggestions for the device placed last: the pointer says how to accept them
        let hint = if hint.is_empty() { self.auto_links().map(|(_, l)| format!("Enter: {} Verbindung(en) ziehen, Esc verwirft", l.len())).unwrap_or_default() } else { hint };
        // connection suggestions of the preview apply only to exactly this position
        let auto = match &self.tool.place_auto {
            Some((p, l)) if same(*p, at) => l.clone(),
            _ => vec![],
        };
        let plan = PlacePlan {
            id: g.id.clone(),
            rot: g.rot,
            mirror: g.mirror,
            at,
            magnet: shift[0].abs() > 1e-9 || shift[1].abs() > 1e-9,
            bind: !ev.splits.is_empty(),
            pins: abs.iter().zip(&ev.conn).map(|(p, c)| PlanPin { p: *p, connected: *c }).collect(),
            wires: ev.splits.iter().map(|s| s.whole).collect(),
            gaps: ev.splits.iter().map(|s| [s.first[2], s.first[3], s.second[0], s.second[1]]).collect(),
            tag,
            hint,
            turn,
            auto,
            guides,
            keep: ev.keep.clone(),
        };
        Some((plan, g))
    }

    /// Connection suggestions for the free pins of the floating symbol (only when the pointer rests): exactly the rule used after the
    /// click (`Workspace::plan_links`), so preview == click. The sheet's net graph is cached per state.
    fn place_auto_links(&mut self, page: i64, plan: &PlacePlan, g: &PlaceGeom) -> Vec<[f64; 4]> {
        // same rule as after the click (`plan_links`): the floating device counts as a device with its pins and frame
        let sources: Vec<P> = plan.pins.iter().filter(|p| !p.connected).map(|p| p.p).collect();
        let all: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
        let f = g.frame;
        let own = [plan.at[0] + f[0], plan.at[1] + f[1], plan.at[0] + f[2], plan.at[1] + f[3]];
        let inside = |p: P| p[0] >= own[0] - 0.5 && p[0] <= own[2] + 0.5 && p[1] >= own[1] - 0.5 && p[1] <= own[3] + 0.5;
        self.plan_links(page, &sources, &inside, Some((&all, own))).into_iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect()
    }

    pub(crate) fn input_place(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            // "up" like "move": after the click the snap mark and plan stay (otherwise the ghost image would drop back until the next move)
            // "double" like "move": the second click of a double click places nothing (see `place_last`), the plan stays
            "move" | "up" | "double" => match self.plan_place(ev.page, raw, ev.tol, ev.alt) {
                Some((mut plan, g)) => {
                    // the pointer rests: compute connection suggestions once
                    if self.tool.place_settled && !ev.alt && plan.auto.is_empty() {
                        let auto = self.place_auto_links(ev.page, &plan, &g);
                        self.tool.place_auto = Some((plan.at, auto.clone()));
                        plan.auto = auto;
                    }
                    self.tool.snap_kind.set(SnapKind::Insert);
                    out.snap = Some(plan.at);
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                }
                None => {
                    let (c, _) = self.snap_point(ev.page, raw, ev.tol);
                    out.snap = Some(c);
                }
            },
            "down" => {
                let Some(id) = self.tool.place.clone() else { return };
                let Some((plan, g)) = self.plan_place(ev.page, raw, ev.tol, ev.alt) else {
                    self.set_message("Symbol ist defekt.");
                    return;
                };
                out.snap = Some(plan.at);
                self.tool.snap_kind.set(SnapKind::Insert);
                // same spot as the device just placed, and nothing changed since (second click of a double click):
                // no second device exactly on top of it
                if self.tool.place_last.as_ref().is_some_and(|(pg, at, gen, key)| *pg == ev.page && *gen == self.doc.gen && same(*at, plan.at) && *key == (g.id.clone(), g.rot, g.mirror)) {
                    self.set_message("Hier steht schon dasselbe Gerät (Doppelklick?): nichts gesetzt.");
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                // the wire carries a branch between the pins: splicing in would cut it off, and without splicing the device
                // would sit short-circuited on the wire. Only with Alt (free drop).
                if !ev.alt && !plan.keep.is_empty() {
                    self.set_message("Nicht gesetzt: zwischen den Anschlüssen liegt ein Abzweig. Gerät verschieben oder mit Alt nur ablegen.");
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                // PLC symbols are devices: on a principle sheet they would be a mere picture (no tag, no reference, no card)
                if kxsdk::library::plc::is_plc_symbol(&id) && self.doc.is_principle_sheet(ev.page) {
                    self.set_message(format!(
                        "Nicht gesetzt: Blatt {} ist ein Prinzipschema. SPS-Karten und Kanal-Boxen gehören auf ein Elektroblatt (dort werden sie Geräte mit Kennzeichen und Verweis).",
                        ev.page
                    ));
                    out.guides = plan.guides.clone();
                    out.place_plan = Some(plan);
                    return;
                }
                self.tool.place_auto = None;
                let bind = !ev.alt;
                let placed = if self.doc.session.is_some() { self.place_on_session(ev.page, &plan, &g, bind) } else { self.place_on_kloxy(ev.page, &plan, &g, bind) };
                match placed {
                    Ok(Placed { ids, plc, said }) => {
                        self.select_ids(ev.page, self.doc.device_parts(ev.page, &ids));
                        self.doc.book.remember(&id);
                        out.committed = Some(self.doc.gen);
                        self.propose_autoconnect(ev.page);
                        self.tool.place_last = Some((ev.page, plan.at, self.doc.gen, (g.id.clone(), g.rot, g.mirror)));
                        let bound = if plan.bind && bind { ", in die Leitung eingebunden" } else { "" };
                        match plc {
                            Some(note) => {
                                self.set_message(note);
                                // a PLC symbol is a single representation: back to select afterwards
                                self.tool.place = None;
                                self.tool.tool = Tool::Select;
                            }
                            None => self.set_message(format!("{} gesetzt{said}{bound}", g.name)),
                        }
                        // the plan for the next click at the same spot (tag, pins at the new device)
                        if let Some((mut next, _)) = self.plan_place(ev.page, raw, ev.tol, ev.alt) {
                            // connection suggestions for the device just placed: tell at the pointer how to accept them
                            if let Some((_, l)) = self.auto_links() {
                                next.hint = format!("Enter: {} Verbindung(en) ziehen, Esc verwirft", l.len());
                            }
                            out.snap = Some(next.at);
                            out.guides = next.guides.clone();
                            out.place_plan = Some(next);
                        }
                    }
                    Err(e) => self.set_message(e),
                }
            }
            "cancel" => {
                self.tool.cancel();
                self.tool.tool = Tool::Select;
                self.tool.place = None;
                self.tool.place_geom = None;
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
    }
}

/// What a click of the place tool made: the new elements, the note of a PLC symbol and what else to say.
struct Placed {
    ids: Vec<kxmodel::ElementId>,
    plc: Option<String>,
    said: String,
}

impl Workspace {
    /// Places the symbol of the plan on the EWF session as one undo step: the new device gets the next free tag, new
    /// terminals the next number, a PLC box or an article its data.
    fn place_on_session(&mut self, page: i64, plan: &PlacePlan, g: &PlaceGeom, bind: bool) -> Result<Placed, String> {
        let locked = self.doc.locked_set(page);
        self.doc.checkpoint();
        let s = self.doc.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
        let Some(range) = s.place_symbol_ops(page, &g.sym, plan.at, None, &g.ops, bind, &locked) else {
            self.doc.drop_checkpoint();
            return Err("Symbol konnte nicht gesetzt werden.".into());
        };
        // a view of an existing device takes that device's tag
        let tags = if self.tool.places_view() { 0 } else { s.retag_pasted(page, &range) };
        let terms = s.number_pasted_terminals(page, &range);
        // PLC channel or card overview: card tag, terminal numbers, texts of the data point
        let plc = self.tool.plc_bind.take().map(|b| crate::plant::plcdraw::box_placed(self, page, &range, &b));
        // "place device from article": type and pin names of the article, in the same step
        let typ_note = self.tool.place_typ.clone().and_then(|(t, src)| self.doc.type_placed(page, &range, &t, &src));
        let typ_note = crate::commands::view_placed(self, page, &range).or(typ_note);
        // the tag by path is given at once, as on kloxy
        self.doc.apply_tag_rule_here();
        self.doc.touch(page);
        let said = format!("{}{}{}", if tags > 0 { ", Kennzeichen vergeben" } else { "" }, if terms > 0 { ", Klemme nummeriert" } else { "" }, typ_note.map(|n| format!(". {n}")).unwrap_or_default());
        Ok(Placed { ids: range, plc, said })
    }

    /// Places the symbol of the plan on a kloxy schematic as one undo step: the store gives tag and terminal number and
    /// links contacts and views.
    fn place_on_kloxy(&mut self, page: i64, plan: &PlacePlan, g: &PlaceGeom, bind: bool) -> Result<Placed, String> {
        let splice = if bind { Splice::Cut { keep: self.doc.locked_set(page).iter().copied().collect() } } else { Splice::Lay };
        let (symbol, turn, at) = (kxsdk::ops::symbol(&g.sym), Turn::pose(g.rot, g.mirror), plan.at);
        let place = move |s: &mut dyn kxmodel::edit::Schematic| kxsdk::ops::apply(s, page, |sheet| Edit::Place { sheet, symbol, at, tag: None, turn, splice }).map(|a| a.new);
        // a PLC box is linked with its channel row in the same step
        let (ids, plc) = match self.tool.plc_bind.take() {
            Some(bind) => crate::plant::plcdraw::place_box(self, page, &bind, place)?,
            None => (self.doc.edit(page, |s| place(s)).map_err(|e| e.to_string())?.value, None),
        };
        // "place device from article": type and pin names of the article, in the same step
        let typ_note = self.tool.place_typ.clone().and_then(|(t, src)| self.doc.type_placed(page, &ids, &t, &src));
        // a view of an existing device takes that device's tag
        let said = crate::commands::view_placed(self, page, &ids).or(typ_note).map(|n| format!(". {n}")).unwrap_or_default();
        Ok(Placed { ids, plc, said })
    }
}

impl Document {
    /// The parts of the devices among `ids`, not the wire pieces and dots that splicing a device into a wire made: what the
    /// user has selected after placing. Without a device, `ids` as they are.
    pub(crate) fn device_parts(&self, page: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.model(page) else { return ids.to_vec() };
        let parts: Vec<kxmodel::ElementId> = ids.iter().copied().filter(|id| m.device_of(*id).is_some()).collect();
        if parts.is_empty() {
            ids.to_vec()
        } else {
            parts
        }
    }

    /// Whether placing `sym` on `page` cuts the wires under its pins.
    pub(crate) fn place_binds(&self, page: i64, sym: &SymbolFile) -> bool {
        match &self.session {
            Some(s) => s.place_binds(page, sym),
            // a kloxy schematic is always a project
            None => sym.is_device(),
        }
    }

    /// The tag a device of `sym` placed at `at` on `page` would get, without placing it: with the path rule on, the tag
    /// the rule gives it there.
    pub(crate) fn default_tag(&mut self, page: i64, sym: &SymbolFile, at: P) -> Option<String> {
        let next = match (&self.session, &self.kloxy) {
            (Some(s), _) => s.default_tag(page, sym),
            (None, Some(k)) => k.default_tag(k.sheet_numbered(page)?, &kxsdk::ops::symbol(sym)),
            _ => None,
        }?;
        if !self.tag_rule_live() {
            return Some(next);
        }
        let (fixed, opts) = (self.path_rule()?.fixed(), self.tag_options());
        let named = match (&mut self.session, &mut self.kloxy) {
            (Some(s), _) => kxsdk::pathtags::preview(s, page, at, &next, &fixed, &opts),
            (None, Some(k)) => kxsdk::pathtags::preview(k, page, at, &next, &fixed, &opts),
            _ => None,
        };
        Some(named.map(|n| self.tag_text(&n)).unwrap_or(next))
    }

    /// What the tag by path of a new device at `at` on `page` depends on: its path, and its place when the index follows
    /// the reading order. Equal keys give equal tags.
    pub(crate) fn tag_place_key(&self, page: i64, at: P) -> P {
        let Some(m) = self.model(page) else { return [0.0; 2] };
        if self.tag_options().reorder {
            at
        } else {
            [m.header.path_at(at[0]) as f64, 0.0]
        }
    }
}

/// Command `tool.place.variant` (Tab) and `tool.place.variant.back` (Shift+Tab): swap the floating symbol for the
/// next (previous) variant of its family (`kxsdk::symbols::family`, contactor -10 → -01 → -11). Rotation and
/// mirroring are kept.
pub fn variant(w: &mut Workspace, back: bool) -> CommandOut {
    let Some(id) = w.tool.place.clone().filter(|_| w.tool.tool == Tool::Place) else {
        return no(w, "Erst ein Symbol wählen (Symbol, dann Tab wechselt die Variante).");
    };
    let vs = w.doc.book.variants(&id);
    let Some(at) = vs.iter().position(|v| v.id.eq_ignore_ascii_case(&id)).filter(|_| vs.len() > 1) else {
        return no(w, "Das Symbol hat keine Varianten.");
    };
    let n = vs.len();
    let k = if back { (at + n - 1) % n } else { (at + 1) % n };
    let title = w.doc.book.family(&vs[k].id).map(|m| m.title).unwrap_or_default();
    w.tool.place = Some(vs[k].id.clone());
    w.tool.place_geom = None;
    w.tool.place_auto = None;
    let msg = format!("{title} {} (Variante {} von {n}, Tab: nächste)", vs[k].label, k + 1);
    out(w, true, msg, vec![])
}

/// Command `tool.place.rotate` (R) and `tool.place.mirror` (Shift+R): rotate the floating symbol (by 90° in
/// sheet coordinates, like "Drehen") or mirror it left/right.
pub fn turn(w: &mut Workspace, mirror: bool) -> CommandOut {
    if w.tool.tool != Tool::Place || w.tool.place.is_none() {
        return no(w, "Erst ein Symbol wählen (Symbol, dann R dreht, Umschalt+R spiegelt).");
    }
    if mirror {
        // mirroring after rotating: the same orientation as "mirror first, then counter-rotate"
        w.tool.place_mirror = !w.tool.place_mirror;
        w.tool.place_rot = (4 - w.tool.place_rot) % 4;
    } else {
        w.tool.place_rot = (w.tool.place_rot + 1) % 4;
    }
    w.tool.place_geom = None;
    w.tool.place_auto = None;
    let msg = if mirror { "Symbol gespiegelt".to_string() } else { format!("Symbol gedreht ({}°)", 90 * w.tool.place_rot as u32) };
    out(w, true, msg, vec![])
}
