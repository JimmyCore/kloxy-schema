//! Autoconnect: after moving or placing a device, proposes straight wires from its free connections to free
//! points in a straight line. Enter (`auto.accept`) draws them as one undo step, Esc or any
//! other change discards them. Plan: `kxsdk::api::wiring::autoconnect`.

use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::Workspace;
use kxmodel::draw::Prim;
use kxmodel::edit::EditError;
use kxsdk::api::geom::{dist, foot, prim_bbox, same};
use kxsdk::api::wiring::autoconnect::propose_links_with;
use std::collections::HashSet;

type P = [f64; 2];

/// Longest proposal in points (about a third of an A3 page).
const MAX_LEN: f64 = 400.0;
/// Longest stub onto a passing wire (branch onto a rail).
const FOOT_LEN: f64 = 160.0;
/// A connection lies on an edge of its frame if it is this close to it.
const EDGE: f64 = 0.6;
/// Id of the device being placed (it is not on the page yet).
const VIRTUAL: usize = usize::MAX;

/// Foot points on horizontal and vertical wires straight ahead of the `sources` (a branch there), at most `FOOT_LEN` away.
fn rail_feet(sources: &[P], segs: &[[f64; 4]]) -> Vec<P> {
    let mut out = Vec::new();
    for s in sources {
        for w in segs {
            let (lo_x, hi_x, lo_y, hi_y) = (w[0].min(w[2]), w[0].max(w[2]), w[1].min(w[3]), w[1].max(w[3]));
            let foot = if (w[1] - w[3]).abs() < 0.01 && s[0] > lo_x + 0.01 && s[0] < hi_x - 0.01 {
                [s[0], w[1]]
            } else if (w[0] - w[2]).abs() < 0.01 && s[1] > lo_y + 0.01 && s[1] < hi_y - 0.01 {
                [w[0], s[1]]
            } else {
                continue;
            };
            let d = dist(foot, *s);
            if d > 0.01 && d <= FOOT_LEN {
                out.push(foot);
            }
        }
    }
    out
}

/// Targets outside `exclude`: free connections and open wire ends (an end where nothing else lies).
fn free_targets(pins: &[(P, bool)], segs: &[[f64; 4]], exclude: &dyn Fn(P) -> bool) -> Vec<P> {
    let mut targets: Vec<P> = pins.iter().filter(|m| !m.1).map(|m| m.0).filter(|p| !exclude(*p)).collect();
    for s in segs {
        for p in [[s[0], s[1]], [s[2], s[3]]] {
            if exclude(p) {
                continue;
            }
            let ends = segs.iter().filter(|t| same([t[0], t[1]], p) || same([t[2], t[3]], p)).count();
            let through = segs.iter().any(|t| dist(foot(p, t), p) < 0.01 && !same([t[0], t[1]], p) && !same([t[2], t[3]], p));
            if ends != 1 || through || pins.iter().any(|m| same(m.0, p)) {
                continue;
            }
            targets.push(p);
        }
    }
    targets
}

/// What the rules must know about the page: which device a connection belongs to, the frame of every device (only strokes and
/// areas) and which devices already hang on a wire (through its net).
struct Rules {
    /// connection → device (group; `VIRTUAL` = the device being placed)
    pin_dev: Vec<(P, usize)>,
    /// frame per device
    frames: std::collections::HashMap<usize, [f64; 4]>,
    /// wire pieces with the devices on their net
    segs: Vec<([f64; 4], HashSet<usize>)>,
}

impl Rules {
    /// Devices at `p`: the connection there and all devices on the net of a wire that passes `p` or ends there.
    fn devs_at(&self, p: P) -> HashSet<usize> {
        let mut v: HashSet<usize> = self.pin_dev.iter().filter(|(q, _)| same(*q, p)).map(|(_, d)| *d).collect();
        for (s, devs) in &self.segs {
            if dist(foot(p, s), p) < 0.01 {
                v.extend(devs.iter().copied());
            }
        }
        v
    }

    /// A connection on an edge of its frame leaves the device only outwards (top upwards, left to the left …), never
    /// along the edge (the neighbouring connections lie there: that would be a short circuit).
    fn dir_ok(&self, p: P, q: P) -> bool {
        let Some((_, d)) = self.pin_dev.iter().find(|(r, _)| same(*r, p)) else { return true };
        let Some(f) = self.frames.get(d) else { return true };
        let (top, bottom, left, right) = ((p[1] - f[3]).abs() < EDGE, (p[1] - f[1]).abs() < EDGE, (p[0] - f[0]).abs() < EDGE, (p[0] - f[2]).abs() < EDGE);
        if !(top || bottom || left || right) {
            return true;
        }
        (top && q[1] > p[1] + 0.01) || (bottom && q[1] < p[1] - 0.01) || (left && q[0] < p[0] - 0.01) || (right && q[0] > p[0] + 0.01)
    }

    /// A proposal from `s` to `t` is allowed: outwards from both connections, and it never brings two connections of the same
    /// device into the same net (no bridging of a contact).
    fn ok(&self, s: P, t: P) -> bool {
        self.dir_ok(s, t) && self.dir_ok(t, s) && !self.ends_inside(s, t) && self.devs_at(s).is_disjoint(&self.devs_at(t))
    }

    /// Does another wire end inside the segment s–t? Drawing would set a junction there (`auto_junctions`) and
    /// connect an unrelated wire. Crossing without an end there is allowed (no junction).
    fn ends_inside(&self, s: P, t: P) -> bool {
        let seg = [s[0], s[1], t[0], t[1]];
        self.segs.iter().any(|(w, _)| [[w[0], w[1]], [w[2], w[3]]].into_iter().any(|e| !same(e, s) && !same(e, t) && dist(foot(e, &seg), e) < 0.01))
    }
}

/// Proposals from sources to targets by the rules, each point at most once (source and target may be the same points).
fn links_once(sources: &[P], targets: &[P], obstacles: &[[f64; 4]], segs: &[[f64; 4]], all_pins: &[P], rules: &Rules) -> Vec<(P, P)> {
    let mut used: Vec<P> = Vec::new();
    let mut out = Vec::new();
    for (a, b) in propose_links_with(sources, targets, obstacles, segs, all_pins, MAX_LEN, &|s, t| rules.ok(s, t)) {
        if used.iter().any(|u| same(*u, a) || same(*u, b)) {
            continue;
        }
        used.push(a);
        used.push(b);
        out.push((a, b));
    }
    out
}

/// Open proposals: page, revision of the core, wires (from, to).
pub type AutoLinks = (i64, u64, Vec<(P, P)>);

impl Workspace {
    /// Valid proposals as line pieces (for display); they expire with the next change.
    pub fn auto_links(&self) -> Option<(i64, Vec<[f64; 4]>)> {
        let (page, gen, links) = self.tool.auto.as_ref()?;
        if *gen != self.doc.gen {
            return None;
        }
        Some((*page, links.iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect()))
    }

    /// Current proposals before the follow-up: their page and its connection marks.
    pub(crate) fn auto_before_follow(&self) -> Option<(i64, Vec<(P, bool)>)> {
        let (page, gen, _) = self.tool.auto.as_ref()?;
        (*gen == self.doc.gen).then(|| (*page, self.doc.pin_marks(*page)))
    }

    /// The follow-up renames tags and updates texts and references: proposals stay valid through it as long as the
    /// connections of their page are the same.
    pub(crate) fn keep_auto_after_follow(&mut self, before: Option<(i64, Vec<(P, bool)>)>) {
        let Some((page, marks)) = before else { return };
        if self.tool.auto.as_ref().is_some_and(|a| a.1 != self.doc.gen) && self.doc.pin_marks(page) == marks {
            let gen = self.doc.gen;
            if let Some(a) = self.tool.auto.as_mut() {
                a.1 = gen;
            }
        }
    }

    /// Proposes straight connections from `sources`: to free connections, open wire ends and as a branch onto passing
    /// wires; targets in `exclude` do not count. `virt`: a device being placed (connections, frame), it is not
    /// on the page yet. One rule for preview, placing, moving and "Alles anschliessen".
    pub(crate) fn plan_links(&mut self, page: i64, sources: &[P], exclude: &dyn Fn(P) -> bool, virt: Option<(&[P], [f64; 4])>) -> Vec<(P, P)> {
        if sources.is_empty() {
            return vec![];
        }
        let items = self.doc.page_items(page);
        let pins = self.doc.pin_marks(page);
        let Some(m) = self.doc.model(page) else { return vec![] };
        // group = position of the device in the model (same order as the groups of the page)
        let group_of = |o: kxmodel::ElementId| match m.what(o) {
            kxmodel::What::Device { dev, .. } => Some(*dev),
            _ => None,
        };
        // frame per device (strokes and areas) and the obstacles
        let mut frames: std::collections::HashMap<usize, [f64; 4]> = Default::default();
        for it in items.iter() {
            let (Some(o), false) = (it.obj, matches!(it.prim, Prim::Text { .. })) else { continue };
            let Some(gi) = group_of(o) else { continue };
            let r = prim_bbox(&it.prim);
            if !r.iter().all(|v| v.is_finite()) {
                continue;
            }
            let f = frames.entry(gi).or_insert(r);
            *f = [f[0].min(r[0]), f[1].min(r[1]), f[2].max(r[2]), f[3].max(r[3])];
        }
        let mut obstacles = kxsdk::api::geom::device_frames(&m, &items);
        // connections with their device, wires with the devices on their net
        let mut pin_dev: Vec<(P, usize)> = m.devices.iter().enumerate().flat_map(|(g, d)| d.pins.iter().map(move |p| (p.at, g))).collect();
        let graph = self.net_graph(page);
        let net_devs: Vec<HashSet<usize>> = graph.nets.iter().map(|n| n.pins.iter().filter_map(|p| group_of(p.obj)).collect()).collect();
        let mut wire_segs: Vec<([f64; 4], HashSet<usize>)> = Vec::new();
        for w in &m.wires {
            let devs = graph.net_of_obj.get(&w.id).and_then(|k| net_devs.get(*k)).cloned().unwrap_or_default();
            wire_segs.push(([w.a[0], w.a[1], w.b[0], w.b[1]], devs));
        }
        let mut all_pins: Vec<P> = pins.iter().map(|m| m.0).collect();
        if let Some((vp, vf)) = virt {
            pin_dev.extend(vp.iter().map(|p| (*p, VIRTUAL)));
            frames.insert(VIRTUAL, vf);
            obstacles.push(vf);
            all_pins.extend_from_slice(vp);
        }
        let rules = Rules { pin_dev, frames, segs: wire_segs };
        let segs = self.doc.wire_segments(page);
        let mut targets = free_targets(&pins, &segs, exclude);
        targets.extend(rail_feet(sources, &segs).into_iter().filter(|p| !exclude(*p)));
        targets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        targets.dedup_by(|a, b| same(*a, *b));
        links_once(sources, &targets, &obstacles, &segs, &all_pins, &rules)
    }

    /// Net graph of the page (built once per revision: on a large page it costs a few milliseconds).
    pub(crate) fn net_graph(&self, page: i64) -> std::rc::Rc<kxmodel::graph::PageGraph> {
        let gen = self.doc.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((p, g, graph)) = self.tool.caches.net.borrow().as_ref() {
            if *p == page && *g == gen {
                return graph.clone();
            }
        }
        let graph = std::rc::Rc::new(
            self.doc
                .wire_geometry(page)
                .map(|mut g| {
                    g.build_nets();
                    g
                })
                .unwrap_or_default(),
        );
        *self.tool.caches.net.borrow_mut() = Some((page, gen, graph.clone()));
        graph
    }

    /// Looks for proposals for the free connections of the selection (call after a change on `page`).
    pub fn propose_autoconnect(&mut self, page: i64) {
        self.tool.auto = None;
        if self.view.selection().is_empty() || self.view.sel_page() != page {
            return;
        }
        let pins = self.doc.pin_marks(page);
        let Some(m) = self.doc.model(page) else { return };
        // free connections of the selected objects; targets not on the selection itself
        let sel: HashSet<kxmodel::ElementId> = self.sel_ids().into_iter().collect();
        let own: Vec<P> = m.pins().filter(|(_, p)| sel.contains(&p.id)).map(|(_, p)| p.at).collect();
        let sources: Vec<P> = pins.iter().filter(|m| !m.1 && own.iter().any(|q| same(*q, m.0))).map(|m| m.0).collect();
        let exclude = |p: P| own.iter().any(|q| same(*q, p));
        let links = self.plan_links(page, &sources, &exclude, None);
        if !links.is_empty() {
            self.set_message(format!("{} Verbindung(en) vorgeschlagen – Enter zieht sie, Esc verwirft.", links.len()));
            self.tool.auto = Some((page, self.doc.gen, links));
        }
    }

    /// Connect all: proposes straight connections for all free connections of the page. Enter draws them (`auto.accept`),
    /// Esc discards. Returns the count.
    pub fn propose_page(&mut self, page: i64) -> usize {
        self.tool.auto = None;
        let sources: Vec<P> = self.doc.pin_marks(page).into_iter().filter(|m| !m.1).map(|m| m.0).collect();
        let links = self.plan_links(page, &sources, &|_| false, None);
        let n = links.len();
        if n > 0 {
            self.tool.auto = Some((page, self.doc.gen, links));
        }
        n
    }
}

/// Command `auto.page` (Ctrl+Shift+W, "Alles anschliessen"): proposals for the whole page.
pub fn propose_page_cmd(w: &mut Workspace) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    // the page shown (the UI reports it before every command), else that of the selection
    let page = if w.doc.model(w.view.page()).is_some() { w.view.page() } else { w.view.sel_page() };
    match w.propose_page(page) {
        0 => no(w, "Alles anschliessen: keine geraden Verbindungen gefunden (freie Anschlüsse ohne Gegenstück in Flucht)."),
        n => out(w, true, format!("Alles anschliessen: {n} Verbindung(en) vorgeschlagen – Enter zieht sie, Esc verwirft."), vec![]),
    }
}

/// Command `auto.accept` (Enter): draws the proposed wires.
pub fn accept(w: &mut Workspace) -> CommandOut {
    let fail = |w: &Workspace, m: &str| no(w, m);
    let Some((page, gen, links)) = w.tool.auto.take() else { return fail(w, "Keine Verbindungen vorgeschlagen.") };
    if gen != w.doc.gen {
        return fail(w, "Das Blatt hat sich geändert, die Vorschläge sind verfallen.");
    }
    let drawn = w.doc.edit(page, |s| match kxsdk::api::ops::add_wires(s, page, &links, None, true) {
        wires if wires.is_empty() => Err(EditError::Refused("Es konnte keine Verbindung gezogen werden.".into())),
        wires => Ok(wires),
    });
    match drawn {
        Ok(_) => out(w, true, format!("{} Verbindung(en) gezogen.", links.len()), vec![page]),
        Err(e) => fail(w, &e.to_string()),
    }
}
