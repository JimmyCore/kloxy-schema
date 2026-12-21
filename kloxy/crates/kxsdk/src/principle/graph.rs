//! The network of a principle diagram, derived from the sheet (plan E4): which pipe section joins
//! which connection points of which symbols, in which medium. Nothing is stored; the sheet is the
//! only source (pipes are ordinary lines with a medium style, connections are the `sPnt` of the
//! symbols), so the graph can never disagree with the drawing.
//!
//! * a **net** is a set of pipe lines that touch each other: ends meeting, an end or a connection
//!   lying on another pipe (a tee), a junction dot;
//! * a connection point belongs to the net whose pipe reaches it; one that no pipe reaches is free;
//! * the **medium** of a net is read from the styles of its lines (`MediaTable::medium_of`).
//!
//! * a **flow arrow** (`pipearrow`: a small filled triangle) on a pipe gives that pipe its direction;
//!   the direction of an arrow is read from the triangle, nothing is stored.
//!
//! The findings are the plausibility checks a person would do by eye: two media in one section,
//! a pipe without medium at a symbol, "Vorlauf" connected to a return pipe, open pipe ends, arrows
//! that point against each other or away from an inlet ("Saug") and towards an outlet ("Druck").
//! [`check_model`] compares the network with the plant model (an aggregate without a pipe, a pump
//! with different media on its two sides).

pub mod branches;
use crate::plant::aggregates::PlantModel;
use crate::principle::arrows::direction_of;
use crate::principle::media::MediaTable;
use crate::principle::ports::PortTable;
use kxmodel::connections::Severity;
use kxmodel::edit::{Appearance, Stroke};
use kxmodel::norm::RuleId;
use kxmodel::symbol::SymbolDefinition;
use kxmodel::{Devices, ElementId, ShapeKind, Sheet};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// A connection point of a symbol on the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct PortRef {
    /// representation of the device (none: not found)
    pub sym: Option<kxmodel::PlacementId>,
    /// the name from the port table (`Saug`, `AB`), else `P1`, `P2` …
    pub name: String,
    pub named: bool,
    /// the connection point of the symbol
    pub obj: ElementId,
    pub at: [f64; 2],
    /// how the symbol is called (`Pumpe`), for the texts
    pub label: String,
}

/// A pipe section.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PNet {
    /// Upstream and downstream ends, only for a run with consistent flow evidence.
    pub flow: Option<[[f64; 2]; 2]>,
    /// the pipe lines
    pub lines: Vec<ElementId>,
    pub ports: Vec<PortRef>,
    /// the media of the lines, each once, in order of appearance
    pub media: Vec<String>,
    /// lines without a known medium
    pub unstyled: usize,
    /// ends of lines that touch nothing
    pub open_ends: Vec<[f64; 2]>,
    /// indices into `PGraph::arrows` of the flow arrows on the lines of this section
    pub arrows: Vec<usize>,
}

/// A flow arrow on a pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct Arrow {
    /// the triangle
    pub obj: ElementId,
    /// unit vector: where the fluid flows
    pub dir: [f64; 2],
    /// middle of the arrow
    pub at: [f64; 2],
    /// the pipe line the arrow lies on, if any
    pub line: Option<ElementId>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PFinding {
    pub rule: RuleId,
    pub severity: Severity,
    pub objs: Vec<ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
}

impl PFinding {
    /// The finding of the catalogue on `page`.
    pub fn finding(&self, page: i64) -> kxmodel::norm::Finding {
        kxmodel::norm::Finding::new(self.rule, page, self.objs.clone(), self.at, self.text.clone()).with_severity(self.severity)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PGraph {
    pub page: i64,
    pub nets: Vec<PNet>,
    /// connection points that no pipe reaches
    pub free_ports: Vec<PortRef>,
    pub arrows: Vec<Arrow>,
    pub findings: Vec<PFinding>,
}

type Pt = (i64, i64);

/// The key of a point, held to a range in which key differences cannot overflow (`kxmodel::graph::key`).
fn key(p: [f64; 2]) -> Pt {
    kxmodel::graph::key(p)
}

/// How close a point must be to a pipe to count as on it (pt): the tolerance the editor uses for connections.
const TOL: f64 = 0.6;

/// `p` lies on the segment `a`-`b` (ends included), within `TOL` of it.
fn on_line(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    if len2 < 1e-9 {
        return (p[0] - a[0]).abs() < TOL && (p[1] - a[1]).abs() < TOL;
    }
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0);
    let (cx, cy) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - cx).powi(2) + (p[1] - cy).powi(2)).sqrt() < TOL
}

struct Dsu(Vec<usize>);

impl Dsu {
    fn find(&mut self, x: usize) -> usize {
        let mut r = x;
        while self.0[r] != r {
            r = self.0[r];
        }
        let mut c = x;
        while self.0[c] != r {
            let n = self.0[c];
            self.0[c] = r;
            c = n;
        }
        r
    }

    fn union(&mut self, a: usize, b: usize) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.0[a.max(b)] = a.min(b);
        }
    }
}

/// Words that say what a port or a medium is: a port "Vorlauf" does not belong on a return pipe.
const ROLES: [&str; 8] = ["vorlauf", "rücklauf", "zuluft", "abluft", "aussenluft", "fortluft", "kaltwasser", "warmwasser"];

fn role(text: &str) -> Option<&'static str> {
    let t = text.to_lowercase();
    ROLES.iter().copied().find(|r| t.contains(r))
}

/// The pipe network of sheet `m` (number `page`); `looks` says how its elements are drawn, `devs` is the device register.
pub fn build_from(page: i64, m: &Sheet, devs: &Devices, looks: &HashMap<ElementId, Appearance>, media: &MediaTable, ports: &PortTable, find: &dyn Fn(&str) -> Option<SymbolDefinition>) -> PGraph {
    let mut g = PGraph { page, ..Default::default() };

    // pipes and dots
    let lines: Vec<(ElementId, [f64; 2], [f64; 2])> = m.wires.iter().map(|w| (w.id, w.a, w.b)).collect();
    let dots: Vec<[f64; 2]> = m.junctions.iter().map(|j| j.at).collect();
    // the style of a pipe says its medium
    let pipe: std::collections::HashSet<ElementId> = lines.iter().map(|l| l.0).collect();
    let strokes: HashMap<ElementId, &Stroke> = looks.iter().filter(|(id, _)| pipe.contains(id)).filter_map(|(id, a)| Some((*id, a.stroke.as_ref()?))).collect();

    // connection points with their names: the k-th `sPnt` of a device is the k-th point of its library symbol
    let mut by_sym: BTreeMap<Option<kxmodel::PlacementId>, Vec<usize>> = BTreeMap::new();
    let port_objs = super::ports::points_of(m);
    for (k, (_, _, sym)) in port_objs.iter().enumerate() {
        by_sym.entry(*sym).or_default().push(k);
    }
    let mut named: Vec<PortRef> = Vec::new();
    for (k, (obj, at, sym)) in port_objs.iter().enumerate() {
        let rec = sym.and_then(|p| devs.placement(p));
        let sign = rec.map(|r| r.symbol.clone()).unwrap_or_default();
        let label = rec.map(|r| r.name.clone()).filter(|v| !v.is_empty()).unwrap_or_else(|| if sign.is_empty() { "Symbol".to_string() } else { sign.clone() });
        let pos = by_sym.get(sym).and_then(|v| v.iter().position(|x| *x == k)).unwrap_or(0);
        let library = if sign.is_empty() { None } else { find(&sign) };
        let (name, was_named) = match library.map(|f| ports.ports_of(&f)).and_then(|v| v.get(pos).cloned()) {
            Some(p) => (p.name, p.named),
            None => (format!("P{}", pos + 1), false),
        };
        named.push(PortRef { sym: *sym, name, named: was_named, obj: *obj, at: *at, label });
    }

    // which things touch: line ends, ports and dots with the lines they lie on
    let n = lines.len();
    let mut dsu = Dsu((0..n).collect());
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (&lines[i], &lines[j]);
            let touch = [a.1, a.2].iter().any(|p| on_line(*p, b.1, b.2)) || [b.1, b.2].iter().any(|p| on_line(*p, a.1, a.2));
            if touch {
                dsu.union(i, j);
            }
        }
    }
    // a dot or a port joins every line it lies on
    for p in dots.iter().chain(port_objs.iter().map(|x| &x.1)) {
        let on: Vec<usize> = (0..n).filter(|i| on_line(*p, lines[*i].1, lines[*i].2)).collect();
        for w in on.windows(2) {
            dsu.union(w[0], w[1]);
        }
    }
    let mut net_of_root: HashMap<usize, usize> = HashMap::new();
    for (i, line) in lines.iter().enumerate() {
        let r = dsu.find(i);
        let k = *net_of_root.entry(r).or_insert_with(|| {
            g.nets.push(PNet::default());
            g.nets.len() - 1
        });
        g.nets[k].lines.push(line.0);
        match strokes.get(&line.0).and_then(|st| media.medium_of_stroke(st)) {
            Some(m) => {
                if !g.nets[k].media.iter().any(|x| *x == m.name.as_ref()) {
                    g.nets[k].media.push(m.name.to_string());
                }
            }
            None => g.nets[k].unstyled += 1,
        }
    }
    for pr in named {
        match (0..n).find(|i| on_line(pr.at, lines[*i].1, lines[*i].2)) {
            Some(i) => {
                let r = dsu.find(i);
                g.nets[net_of_root[&r]].ports.push(pr);
            }
            None => g.free_ports.push(pr),
        }
    }
    // flow arrows: a closed filled triangle of at most 25 pt; its middle lies on a pipe
    for sh in m.shapes.iter().filter(|x| x.kind == ShapeKind::Poly && x.filled) {
        let i = sh.id;
        let pts = &sh.points;
        if pts.len() != 4 || pts.first() != pts.last() {
            continue;
        }
        let Some(dir) = direction_of(pts) else { continue };
        let base = [(pts[1][0] + pts[2][0]) / 2.0, (pts[1][1] + pts[2][1]) / 2.0];
        let size = ((pts[0][0] - base[0]).powi(2) + (pts[0][1] - base[1]).powi(2)).sqrt();
        let wide = ((pts[1][0] - pts[2][0]).powi(2) + (pts[1][1] - pts[2][1]).powi(2)).sqrt();
        if size > 25.0 || wide > 25.0 {
            continue;
        }
        let at = [(pts[0][0] + base[0]) / 2.0, (pts[0][1] + base[1]) / 2.0];
        let k = (0..n).find(|k| on_line(at, lines[*k].1, lines[*k].2));
        if let Some(k) = k {
            let net = net_of_root[&dsu.find(k)];
            g.nets[net].arrows.push(g.arrows.len());
        }
        g.arrows.push(Arrow { obj: i, dir, at, line: k.map(|k| lines[k].0) });
    }
    // open ends: an end of a line that touches no other line, no port and no dot
    for i in 0..n {
        let r = dsu.find(i);
        let k = net_of_root[&r];
        for end in [lines[i].1, lines[i].2] {
            let other_line = (0..n).any(|j| j != i && on_line(end, lines[j].1, lines[j].2));
            let on_port = g.nets[k].ports.iter().any(|p| (p.at[0] - end[0]).abs() < TOL && (p.at[1] - end[1]).abs() < TOL);
            let on_dot = dots.iter().any(|d| (d[0] - end[0]).abs() < TOL && (d[1] - end[1]).abs() < TOL);
            if !other_line && !on_port && !on_dot && !g.nets[k].open_ends.iter().any(|e| key(*e) == key(end)) {
                g.nets[k].open_ends.push(end);
            }
        }
    }

    // plausibility
    let mid = |v: &[ElementId]| v.first().and_then(|i| lines.iter().find(|l| l.0 == *i)).map(|l| [(l.1[0] + l.2[0]) / 2.0, (l.1[1] + l.2[1]) / 2.0]);
    for net in &g.nets {
        let piped = !net.ports.is_empty() || !net.media.is_empty();
        if net.media.len() > 1 {
            g.findings.push(PFinding {
                rule: RuleId::PipeMixedMedia,
                severity: Severity::Error,
                objs: net.lines.clone(),
                at: mid(&net.lines),
                text: format!("Verschiedene Medien in einem Strang: {}", net.media.join(", ")),
            });
        }
        if !net.ports.is_empty() && net.unstyled > 0 {
            let labels: BTreeSet<String> = net.ports.iter().map(|p| format!("{} {}", p.label, p.name)).collect();
            g.findings.push(PFinding {
                rule: RuleId::PipeNoMedium,
                severity: Severity::Warning,
                objs: net.lines.clone(),
                at: mid(&net.lines),
                text: format!("Rohr ohne Medium an {}", labels.into_iter().take(3).collect::<Vec<_>>().join(", ")),
            });
        }
        // a port that says Vorlauf / Zuluft on a pipe of the other kind
        for p in &net.ports {
            let Some(want) = role(&p.name) else { continue };
            for m in &net.media {
                if let Some(have) = role(m) {
                    if have != want && !(want.contains("wasser") && have.contains("wasser")) {
                        g.findings.push(PFinding {
                            rule: RuleId::PipePortMedium,
                            severity: Severity::Warning,
                            objs: vec![p.obj],
                            at: Some(p.at),
                            text: format!("{} {}: Anschluss „{}“ an einem Rohr „{}“", p.label, p.name, p.name, m),
                        });
                    }
                }
            }
        }
        if piped {
            for e in &net.open_ends {
                g.findings.push(PFinding { rule: RuleId::PipeOpenEnd, severity: Severity::Warning, objs: net.lines.clone(), at: Some(*e), text: "Rohr endet im Leeren".into() });
            }
        }
    }
    for p in &g.free_ports {
        g.findings.push(PFinding { rule: RuleId::PipePortFree, severity: Severity::Info, objs: vec![p.obj], at: Some(p.at), text: format!("{} {}: Anschluss ohne Rohr", p.label, p.name) });
    }
    arrow_findings(&mut g, &lines);
    g
}

/// Words of a port name that say the fluid comes in, or goes out.
const INLET: [&str; 2] = ["saug", "eintritt"];
const OUTLET: [&str; 2] = ["druck", "austritt"];

fn arrow_findings(g: &mut PGraph, lines: &[(ElementId, [f64; 2], [f64; 2])]) {
    let mut out: Vec<PFinding> = Vec::new();
    for a in &g.arrows {
        if a.line.is_none() {
            out.push(PFinding { rule: RuleId::PipeArrowOffPipe, severity: Severity::Info, objs: vec![a.obj], at: Some(a.at), text: "Fliesspfeil liegt auf keinem Rohr".into() });
        }
    }
    // an arrow on the pipe that ends at a port: into an inlet, out of an outlet
    for net in &mut g.nets {
        for p in &net.ports {
            let name = p.name.to_lowercase();
            let (inlet, outlet) = (INLET.iter().any(|w| name.contains(w)), OUTLET.iter().any(|w| name.contains(w)));
            if !inlet && !outlet {
                continue;
            }
            for l in lines.iter().filter(|l| net.lines.contains(&l.0)) {
                let (near, far) = if (l.1[0] - p.at[0]).abs() < TOL && (l.1[1] - p.at[1]).abs() < TOL {
                    (l.1, l.2)
                } else if (l.2[0] - p.at[0]).abs() < TOL && (l.2[1] - p.at[1]).abs() < TOL {
                    (l.2, l.1)
                } else {
                    continue;
                };
                let (vx, vy) = (near[0] - far[0], near[1] - far[1]);
                for a in g.arrows.iter().filter(|a| a.line == Some(l.0)) {
                    let toward = a.dir[0] * vx + a.dir[1] * vy > 0.0;
                    if inlet && !toward {
                        out.push(PFinding {
                            rule: RuleId::PipeArrowWrongWay,
                            severity: Severity::Warning,
                            objs: vec![a.obj, p.obj],
                            at: Some(a.at),
                            text: format!("{} {}: der Fliesspfeil zeigt vom Eintritt weg", p.label, p.name),
                        });
                    }
                    if outlet && toward {
                        out.push(PFinding {
                            rule: RuleId::PipeArrowWrongWay,
                            severity: Severity::Warning,
                            objs: vec![a.obj, p.obj],
                            at: Some(a.at),
                            text: format!("{} {}: der Fliesspfeil zeigt zum Austritt hin", p.label, p.name),
                        });
                    }
                }
            }
        }
        // arrows along one unbranched pipe must agree
        if !net.arrows.is_empty() {
            if let Some((signs, ends)) = path_signs(net, lines, &g.arrows) {
                if signs.len() == net.arrows.len() && signs.iter().all(|s| *s == 1) {
                    net.flow = Some(ends)
                }
                if signs.len() == net.arrows.len() && signs.iter().all(|s| *s == -1) {
                    net.flow = Some([ends[1], ends[0]])
                }
                if signs.iter().any(|s| *s > 0) && signs.iter().any(|s| *s < 0) {
                    let objs: Vec<ElementId> = net.arrows.iter().map(|k| g.arrows[*k].obj).collect();
                    let at = Some(g.arrows[net.arrows[0]].at);
                    out.push(PFinding { rule: RuleId::PipeArrowsOpposed, severity: Severity::Warning, objs, at, text: "Fliesspfeile in einem Strang zeigen gegeneinander".into() });
                }
            }
        }
    }
    g.findings.extend(out);
}

/// For a net that is one unbranched run of pipes: the direction of each arrow along the run (+1 or
/// -1). `None` for a net with a tee or a loop.
type DirectedRun = (Vec<i32>, [[f64; 2]; 2]);
fn path_signs(net: &PNet, lines: &[(ElementId, [f64; 2], [f64; 2])], arrows: &[Arrow]) -> Option<DirectedRun> {
    let ls: Vec<&(ElementId, [f64; 2], [f64; 2])> = lines.iter().filter(|l| net.lines.contains(&l.0)).collect();
    let near = |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < TOL && (a[1] - b[1]).abs() < TOL;
    // end-to-end contacts only; a contact in the middle of a line is a tee
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); ls.len()];
    for i in 0..ls.len() {
        for j in 0..ls.len() {
            if i == j {
                continue;
            }
            let touch_ends = [ls[i].1, ls[i].2].iter().any(|p| near(*p, ls[j].1) || near(*p, ls[j].2));
            let in_middle = [ls[i].1, ls[i].2].iter().any(|p| on_line(*p, ls[j].1, ls[j].2) && !near(*p, ls[j].1) && !near(*p, ls[j].2));
            if in_middle {
                return None;
            }
            if touch_ends {
                next[i].push(j);
            }
        }
    }
    if next.iter().any(|v| v.len() > 2) {
        return None;
    }
    let start = next.iter().position(|v| v.len() <= 1)?;
    // walk the run from one end, orienting every line along the walk
    let mut order: Vec<(ElementId, [f64; 2], [f64; 2])> = Vec::new();
    let mut seen = vec![false; ls.len()];
    let mut cur = start;
    // the free end of the first line: the one that touches no other line
    let mut from = if next[start].iter().any(|j| near(ls[start].1, ls[*j].1) || near(ls[start].1, ls[*j].2)) { ls[start].2 } else { ls[start].1 };
    loop {
        seen[cur] = true;
        let to = if near(ls[cur].1, from) { ls[cur].2 } else { ls[cur].1 };
        order.push((ls[cur].0, from, to));
        let Some(n) = next[cur].iter().copied().find(|j| !seen[*j]) else { break };
        from = to;
        cur = n;
    }
    if order.len() != ls.len() {
        return None;
    }
    Some((
        net.arrows
            .iter()
            .filter_map(|k| {
                let a = &arrows[*k];
                let (_, f, t) = order.iter().find(|o| Some(o.0) == a.line)?;
                let dot = a.dir[0] * (t[0] - f[0]) + a.dir[1] * (t[1] - f[1]);
                Some(if dot > 1e-8 {
                    1
                } else if dot < -1e-8 {
                    -1
                } else {
                    0
                })
            })
            .collect(),
        [order.first()?.1, order.last()?.2],
    ))
}

/// Compares the network with the plant model: what a person would see on a drawing of the
/// aggregates. `labels`: the text groups on this page tell which symbol is which aggregate.
pub fn check_model(g: &PGraph, plant: &PlantModel) -> Vec<PFinding> {
    let mut out = Vec::new();
    let page_labels: Vec<&crate::principle::label::PrincipleLabel> = plant.princ_labels.iter().filter(|l| l.page == g.page && !l.aks.trim().is_empty()).collect();
    let net_of_port = |sym: kxmodel::PlacementId| -> Vec<usize> { g.nets.iter().enumerate().filter(|(_, n)| n.ports.iter().any(|p| p.sym == Some(sym))).map(|(i, _)| i).collect() };
    for l in &page_labels {
        let nets = net_of_port(l.sym);
        let free: Vec<&PortRef> = g.free_ports.iter().filter(|p| p.sym == Some(l.sym)).collect();
        // an aggregate that is drawn but has no pipe at all
        if nets.is_empty() && !free.is_empty() {
            let at = free.first().map(|p| p.at);
            out.push(PFinding {
                rule: RuleId::PipeAggregateNoPipe,
                severity: Severity::Warning,
                objs: free.iter().map(|p| p.obj).collect(),
                at,
                text: format!("Aggregat {} hat keinen Rohranschluss", l.aks),
            });
        }
        // a pump moves one medium: suction side and pressure side must agree
        let is_pump = aggregate_code(plant, &l.aks).is_some_and(|c| c == "PU");
        if is_pump {
            let media: Vec<&String> = nets.iter().flat_map(|i| g.nets[*i].media.iter()).collect();
            let mut distinct: Vec<&String> = Vec::new();
            for m in media {
                if !distinct.contains(&m) {
                    distinct.push(m);
                }
            }
            // flow and return of one circuit are no mistake: only different kinds of medium count
            let kinds: std::collections::BTreeSet<&str> = distinct.iter().map(|m| m.split_whitespace().next().unwrap_or("")).collect();
            if kinds.len() > 1 {
                let objs: Vec<ElementId> = nets.iter().flat_map(|i| g.nets[*i].ports.iter().filter(|p| p.sym == Some(l.sym)).map(|p| p.obj)).collect();
                out.push(PFinding {
                    rule: RuleId::PipePumpMedia,
                    severity: Severity::Warning,
                    objs,
                    at: None,
                    text: format!("Pumpe {}: verschiedene Medien an den Anschlüssen ({})", l.aks, distinct.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")),
                });
            }
        }
    }
    out
}

/// The AKS code (`PU`) of the aggregate with this AKS.
fn aggregate_code(plant: &PlantModel, aks: &str) -> Option<String> {
    crate::principle::label::aggregate_for(plant, aks).map(|a| a.code.clone())
}
