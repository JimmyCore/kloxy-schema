//! What the UI shows of the switched-on sheet: wire colours, devices, timers, short circuits, the area to check.

use super::color::{potential_color, DEAD, ENERGIZED, FINE, FORCED, OFF, PRESSED, TRIPPED};
use super::types::{SimDevice, SimFocus, SimGroup, SimMark, SimPage, SimShort, SimShortPage, SimTimer, SimView};
use crate::workspace::Workspace;
use kxewf::session::nets::Potentials;
use kxewf::session::sim::{self, Operator, Phase, SimResult, TimerKind};
use kxmodel::ElementId;
use std::collections::BTreeMap;

impl Workspace {
    /// Timers with their state.
    pub fn sim_timers(&mut self) -> Result<Vec<SimTimer>, String> {
        let (pot, r) = self.sim_result()?;
        let page = self.view.page();
        let mut v: Vec<SimTimer> = r
            .timers
            .iter()
            .filter_map(|(c, ph)| {
                let kind = sim::timer_kind(pot.sym_names.get(c)?)?;
                Some(SimTimer {
                    sym: *c,
                    tag: self.doc.tag(*c, page),
                    kind: if kind == TimerKind::On { "an" } else { "aus" },
                    phase: match ph {
                        Phase::Idle => "aus",
                        Phase::Running => "Zeit läuft",
                        Phase::Active => "Kontakte geschaltet",
                        Phase::Releasing => "fällt ab, Zeit läuft",
                    },
                    waiting: ph.waiting(),
                })
            })
            .collect();
        v.sort_by(|a, b| a.tag.cmp(&b.tag));
        Ok(v)
    }

    /// Colouring of all sheets: wires by potential (live = colour of the source, dead = grey), plus devices that are
    /// energised, operated, tripped or forced.
    pub fn sim_view(&mut self) -> Result<SimView, String> {
        if !self.doc.chk.sim.on {
            return Ok(SimView { on: false, gen: self.doc.gen, stable: true, ..Default::default() });
        }
        let (pot, r) = self.sim_result()?;
        let focus = self.doc.chk.sim.focus;
        let state = self.doc.chk.sim.state.clone();
        let mut nums: Vec<i64> = pot.graphs.keys().copied().collect();
        nums.sort();
        let mut pages = Vec::new();
        for page in nums {
            let g = &pot.graphs[&page];
            let model = self.doc.session.as_ref().and_then(|s| s.model(page));
            let mut by_pot: BTreeMap<usize, Vec<ElementId>> = BTreeMap::new();
            for (k, net) in g.nets.iter().enumerate() {
                if let Some(&id) = pot.of_net.get(&(page, k)) {
                    by_pot.entry(id).or_default().extend(net.wires.iter().chain(net.dots.iter()));
                }
            }
            let wires = by_pot
                .into_iter()
                .filter(|(_, objs)| !objs.is_empty())
                .map(|(id, objs)| {
                    let name = pot.name(id);
                    let live: Vec<String> = r.live_names(id).map(|l| l.iter().cloned().collect()).unwrap_or_default();
                    let color = if !live.is_empty() {
                        potential_color(&live.join("/"), id)
                    } else if name.to_ascii_uppercase().contains("PE") {
                        potential_color("PE", id)
                    } else {
                        DEAD.to_string()
                    };
                    SimGroup { pot: id, name, live, color, objs, focus: focus == Some(id) }
                })
                .collect();
            let mut marks: BTreeMap<&'static str, Vec<ElementId>> = BTreeMap::new();
            if let Some(m) = model {
                for d in &m.devices {
                    let Some(id) = d.placement else { continue };
                    let root = sim::root_of(&pot, id);
                    let c = if r.energized.contains(&id) {
                        Some(ENERGIZED)
                    } else if state.forced.contains(&id) {
                        Some(FORCED)
                    } else if state.actuated.contains(&root) {
                        Some(PRESSED)
                    } else if state.tripped.contains(&root) {
                        Some(TRIPPED)
                    } else {
                        None
                    };
                    if let Some(c) = c {
                        marks.entry(c).or_default().extend(d.members.iter().copied());
                    }
                }
            }
            let devices = marks.into_iter().map(|(c, objs)| SimMark { color: c.to_string(), objs }).collect();
            pages.push(SimPage { page, wires, devices });
        }
        let shorts = self.sim_shorts(&pot, &r);
        Ok(SimView { on: true, gen: self.doc.gen, stable: r.stable, focus: focus.map(|id| focus_info(&pot, &r, id)), pages, shorts })
    }

    /// Short circuits of the result with wires and plain text.
    pub(super) fn sim_shorts(&self, pot: &Potentials, r: &SimResult) -> Vec<SimShort> {
        let page_hint = self.view.page();
        r.shorts
            .iter()
            .map(|sh| {
                let mut pages: Vec<SimShortPage> = Vec::new();
                let mut nums: Vec<i64> = pot.graphs.keys().copied().collect();
                nums.sort();
                for page in nums {
                    let mut objs: Vec<ElementId> = Vec::new();
                    for (id, grp) in &r.group {
                        if *grp == sh.group {
                            objs.extend(pot.objects_on(*id, page));
                        }
                    }
                    objs.sort_unstable();
                    objs.dedup();
                    if !objs.is_empty() {
                        pages.push(SimShortPage { page, objs });
                    }
                }
                let contacts: Vec<String> = sh.contacts.iter().map(|(sym, a, b)| format!("{} ({a}–{b})", self.doc.tag(*sym, page_hint))).collect();
                let mut shown: Vec<String> = Vec::new();
                for c in &contacts {
                    if !shown.contains(c) {
                        shown.push(c.clone());
                    }
                }
                let via = if shown.is_empty() { String::new() } else { format!(" über {}", shown.iter().take(4).cloned().collect::<Vec<_>>().join(", ")) };
                SimShort { potentials: sh.potentials.clone(), message: format!("Kurzschluss zwischen {}{via}", sh.potentials.join(" und ")), contacts: shown, pages }
            })
            .collect()
    }

    /// Coils, loads and operated devices of a sheet; with `area` (x0, y0, x1, y1) only those inside the area.
    pub fn sim_devices(&mut self, page: i64, area: Option<[f64; 4]>) -> Result<Vec<SimDevice>, String> {
        let (pot, r) = self.sim_result()?;
        let state = self.doc.chk.sim.state.clone();
        let Some(m) = self.doc.session.as_ref().and_then(|s| s.model(page)) else { return Ok(vec![]) };
        let mut syms: Vec<kxmodel::PlacementId> = Vec::new();
        for d in &m.devices {
            let Some(id) = d.placement else { continue };
            let pt = d.at;
            let inside = area.map(|b| pt[0] >= b[0] && pt[0] <= b[2] && pt[1] >= b[1] && pt[1] <= b[3]).unwrap_or(true);
            if inside && !syms.contains(&id) {
                syms.push(id);
            }
        }
        let mut v = Vec::new();
        for id in syms {
            let kind = pot.kinds.get(&id).cloned().unwrap_or_default();
            let root = sim::root_of(&pot, id);
            let energized = r.energized.contains(&id);
            let (state_txt, kind_id, active, color): (String, &'static str, bool, &str) = match sim::operator_of(&kind) {
                Some(Operator::Coil) if root == id => (if energized { "Spule angezogen" } else { "Spule abgefallen" }.into(), "spule", energized, if energized { ENERGIZED } else { OFF }),
                Some(Operator::Manual) if root == id => {
                    let pos = state.position.get(&root).copied();
                    let pressed = state.actuated.contains(&root);
                    let txt = match pos {
                        Some(p) => format!("Stellung {p}"),
                        None if pressed => "betätigt".to_string(),
                        None => "Ruhe".to_string(),
                    };
                    let act = pressed || pos.unwrap_or(0) > 0;
                    (txt, "taster", act, if act { PRESSED } else { OFF })
                }
                Some(Operator::Breaker | Operator::Isolator | Operator::Overload) if root == id => {
                    let off = state.tripped.contains(&root);
                    (if off { "aus / ausgelöst" } else { "ein" }.into(), "schutz", off, if off { TRIPPED } else { FINE })
                }
                _ if kind.contains("Ger_H") || kind.contains("Ger_M") || kind.contains("Ger_E") || kind.contains("Ger_Y") => {
                    (if energized { "an" } else { "aus" }.into(), "last", energized, if energized { ENERGIZED } else { OFF })
                }
                _ => continue,
            };
            v.push(SimDevice { sym: id, page, tag: self.doc.tag(root, page), state: state_txt, kind: kind_id, active, color: color.to_string() });
        }
        v.sort_by(|a, b| a.tag.cmp(&b.tag).then(a.state.cmp(&b.state)));
        v.dedup_by(|a, b| a.tag == b.tag && a.state == b.state);
        Ok(v)
    }

    /// The area of the selected objects: sheet and frame with a 20 pt margin (for "check area").
    pub fn sim_area_of_selection(&mut self) -> Option<(i64, [f64; 4])> {
        if self.view.selection().is_empty() {
            return None;
        }
        let page = self.view.sel_page();
        let items = self.doc.page_items(page);
        let sel: std::collections::HashSet<ElementId> = self.sel_ids().into_iter().collect();
        let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for it in items.iter() {
            if it.obj.map(|o| sel.contains(&o)).unwrap_or(false) {
                let r = kxsdk::geom::prim_bbox(&it.prim);
                if r[0].is_finite() && r[2].is_finite() && r[0] <= r[2] {
                    b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[2]), b[3].max(r[3])];
                }
            }
        }
        if b[0] > b[2] {
            return None;
        }
        let m = 20.0;
        Some((page, [b[0] - m, b[1] - m, b[2] + m, b[3] + m]))
    }
}

pub(super) fn focus_info(pot: &Potentials, r: &SimResult, id: usize) -> SimFocus {
    let pages: Vec<i64> = pot.pages_of(id).into_iter().filter(|p| !pot.objects_on(id, *p).is_empty()).collect();
    SimFocus { pot: id, name: pot.name(id), live: r.live_names(id).map(|l| l.iter().cloned().collect()).unwrap_or_default(), pages }
}
