//! Net analysis ("Potentiale") and connection check ("Verbindungen prüfen").
//!
//! Connection rules (the same as EWF's, see `terminals.rs`):
//! * wires are `Obj Line`; wire ends meeting each other connect;
//! * a device connection (`sAns pt`) on a wire always connects (also in the
//!   middle of a wire);
//! * a wire end on the middle of another wire connects only where a
//!   junction dot (`Obj Point`) is drawn.
//!
//! Across objects and pages a potential continues through terminals
//! (`…Kle…`), two-pole cable cores (`…Kab…`) and interruption points
//! (`lAbb_*`, joined with their counterpart).
//!
//! **Einmal je Stand** (Tempo-Plan P4): `Session::potentials` hält die Blattnetze je Blatt und Blatt-Stand und die
//! Potentiale je Projektstand. Nach einer Änderung baut nur das geänderte Blatt sein Netz neu; wer danach fragt
//! (Nachlauf, Navigator, Befunde, E/A-Liste), bekommt dieselben Potentiale.

use super::xref::master_of;
use super::Session;
use crate::doc::Doc;
use crate::project::rec_index;
use kxmodel::ElementId;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

type Pt = (i64, i64);

fn key(p: [f64; 2]) -> Pt {
    ((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64)
}

fn unkey(p: Pt) -> [f64; 2] {
    [p.0 as f64 / 10.0, p.1 as f64 / 10.0]
}

/// p strictly between a and b on an axis parallel segment.
fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    if a.0 == b.0 && p.0 == a.0 {
        return p.1 > a.1.min(b.1) && p.1 < a.1.max(b.1);
    }
    if a.1 == b.1 && p.1 == a.1 {
        return p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0);
    }
    // diagonal wires: exact collinearity inside the bounding box
    let cross = (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
    cross == 0 && p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0) && p.1 > a.1.min(b.1) - 1 && p.1 < a.1.max(b.1) + 1
}

/// p liegt höchstens `tol` (in Schlüsseleinheiten, 0,1 pt) neben der Strecke a–b, auch an ihren Enden.
fn near_segment(p: Pt, a: Pt, b: Pt, tol: f64) -> bool {
    let (px, py, ax, ay, bx, by) = (p.0 as f64, p.1 as f64, a.0 as f64, a.1 as f64, b.0 as f64, b.1 as f64);
    let (dx, dy) = (bx - ax, by - ay);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 { (((px - ax) * dx + (py - ay) * dy) / len2).clamp(0.0, 1.0) } else { 0.0 };
    let (qx, qy) = (ax + t * dx - px, ay + t * dy - py);
    qx * qx + qy * qy <= tol * tol
}

struct Dsu(Vec<usize>);

impl Dsu {
    fn new(n: usize) -> Dsu {
        Dsu((0..n).collect())
    }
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
    fn push(&mut self) -> usize {
        self.0.push(self.0.len());
        self.0.len() - 1
    }
}

/// A device connection on a page.
#[derive(Clone, Debug, PartialEq)]
pub struct PinRef {
    /// the connection (`sAns`, or the `sPnt` of a terminal's second side)
    pub obj: ElementId,
    pub sym: kxmodel::PlacementId,
    pub name: String,
    pub pt: [f64; 2],
    /// the second side of a terminal (it may stay free)
    pub side: bool,
}

/// Wires, dots and device connections of one page that belong together.
#[derive(Clone, Debug, Default)]
pub struct PageNet {
    pub wires: Vec<ElementId>,
    pub dots: Vec<ElementId>,
    pub pins: Vec<PinRef>,
}

/// A wire of a page with its ends (0.1 pt precision).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seg {
    id: ElementId,
    a: Pt,
    b: Pt,
    /// line width in pt
    width: f64,
}

/// Nets of one page.
#[derive(Clone, Debug, Default)]
pub struct PageGraph {
    pub nets: Vec<PageNet>,
    pub net_of_obj: HashMap<ElementId, usize>,
    /// raw geometry for the checks
    segs: Vec<Seg>,
    dots: HashMap<Pt, ElementId>,
    pins: HashMap<Pt, Vec<PinRef>>,
    /// Durchgangspunkte (`sPnt` eines Symbols, das keine Klemme ist): hier endet eine Leitung, ohne offen zu sein
    ports: HashMap<Pt, ElementId>,
    /// je zwei Durchgangspunkte auf einer Achse: die Leitung läuft hinter dem Symbol (oder seiner Beschriftung) weiter
    links: Vec<(Pt, Pt)>,
}

impl PageGraph {
    /// Number of wires that end at `p` (0.1 pt precision, like the nets).
    pub fn wire_ends_at(&self, p: [f64; 2]) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| s.a != s.b && (s.a == k || s.b == k)).count()
    }

    /// Number of wires that run through `p` (not at their ends).
    pub fn wires_through(&self, p: [f64; 2]) -> usize {
        let k = key(p);
        self.segs.iter().filter(|s| on_segment(k, s.a, s.b)).count()
    }

    /// A junction dot lies at `p`.
    pub fn has_dot(&self, p: [f64; 2]) -> bool {
        self.dots.contains_key(&key(p))
    }

    /// Number of device connections at `p`.
    pub fn pins_at(&self, p: [f64; 2]) -> usize {
        self.pins.get(&key(p)).map_or(0, |v| v.len())
    }
}

/// Wires are lines of at least 1 pt (solid, dashed or dash-dotted like PE);
/// short-dashed lines (`5_3`, mechanical links) and thin drawing lines are not.
/// Checked on the sample: every line that touches a connection is ≥ 1 pt and
/// not `5_3`.
pub fn is_wire(o: &crate::doc::Obj) -> bool {
    o.raw_kind() == "Line" && o.style.lsize() >= 0.99 && o.style.lkind().trim() != "5_3"
}

/// Builds the nets of a page.
pub fn page_graph(doc: &Doc) -> PageGraph {
    let mut g = PageGraph::default();
    collect(doc, &mut g);
    build_nets(&mut g);
    g
}

/// Wires, junction dots and device connections of a page (the raw geometry of a graph).
fn collect(doc: &Doc, g: &mut PageGraph) {
    let mut pnt = false;
    let ids: Vec<ElementId> = doc.ids().into_iter().map(ElementId::from_u32).collect();
    for (i, o) in doc.objects.iter().enumerate() {
        match o.raw_kind().as_str() {
            "sPnt" => pnt = true,
            "sAns" => {
                let (Some(s), Some(p)) = (o.raw_int("sym").filter(|s| *s > 0), o.raw_nums("pt").filter(|v| v.len() >= 2)) else { continue };
                let pt = [p[0], p[1]];
                g.pins.entry(key(pt)).or_default().push(PinRef { obj: ids[i], sym: crate::devices::placement_id(s), name: o.text().unwrap_or_default().trim().to_string(), pt, side: false });
            }
            "Line" if is_wire(o) => {
                if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                    g.segs.push(Seg { id: ids[i], a: key([v[0], v[1]]), b: key([v[2], v[3]]), width: o.style.lsize() });
                }
            }
            "Point" => {
                if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                    g.dots.insert(key([v[0], v[1]]), ids[i]);
                }
            }
            _ => {}
        }
    }
    // `sPnt` in einem Symbol des Stromlaufs (gemessen am echten Schema eines Anwenders, Abgleich mit EWF Ausgabe):
    // * Klemme mit einem Anschluss: `sPnt` ist ihre zweite Seite (gleicher Name, gleiche Symbolnummer), Leitungen enden auf beiden;
    // * sonst Durchgang: die Leitung ist an Symbol oder Beschriftung unterbrochen und läuft dahinter weiter; je zwei Punkte
    //   auf einer Achse gehören zusammen.
    if !pnt {
        return;
    }
    for (s, e) in doc.all_groups() {
        let objs = &doc.objects[s..=e];
        let pnts: Vec<(usize, [f64; 2])> =
            objs.iter().enumerate().filter(|(_, o)| o.raw_kind() == "sPnt").filter_map(|(i, o)| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|p| (s + i, [p[0], p[1]]))).collect();
        if pnts.is_empty() {
            continue;
        }
        let terminal = objs.iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.contains("Kle")));
        let mut ans = objs.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| Some((o.raw_int("sym").filter(|s| *s > 0)?, o.text().unwrap_or_default().trim().to_string())));
        if let (true, Some((sym, name)), None) = (terminal, ans.next(), ans.next()) {
            for (i, pt) in pnts {
                g.pins.entry(key(pt)).or_default().push(PinRef { obj: ids[i], sym: crate::devices::placement_id(sym), name: name.clone(), pt, side: true });
            }
            continue;
        }
        let keys: Vec<Pt> = pnts.iter().map(|(_, p)| key(*p)).collect();
        for (k, (i, _)) in keys.iter().zip(&pnts) {
            g.ports.entry(*k).or_insert(ids[*i]);
        }
        let mut used = vec![false; keys.len()];
        for a in 0..keys.len() {
            if used[a] {
                continue;
            }
            let near = (0..keys.len())
                .filter(|b| *b != a && !used[*b] && (keys[*b].0 == keys[a].0 || keys[*b].1 == keys[a].1))
                .min_by_key(|b| (keys[*b].0 - keys[a].0).abs() + (keys[*b].1 - keys[a].1).abs());
            if let Some(b) = near {
                used[a] = true;
                used[b] = true;
                g.links.push((keys[a], keys[b]));
            }
        }
    }
}

/// The nets of a graph with raw geometry.
fn build_nets(g: &mut PageGraph) {
    // point ids
    let mut ids: HashMap<Pt, usize> = HashMap::new();
    let mut dsu = Dsu::new(0);
    let mut id = |p: Pt, dsu: &mut Dsu| *ids.entry(p).or_insert_with(|| dsu.push());
    let cut: Vec<Pt> = g.pins.keys().chain(g.dots.keys()).copied().collect();
    for &Seg { a, b, .. } in &g.segs {
        let ia = id(a, &mut dsu);
        let ib = id(b, &mut dsu);
        dsu.union(ia, ib);
        for &p in &cut {
            if on_segment(p, a, b) {
                let ip = id(p, &mut dsu);
                dsu.union(ia, ip);
            }
        }
    }
    // Durchgang hinter einem Symbol: beide Punkte sind eine Leitung
    for &(a, b) in &g.links {
        let ia = id(a, &mut dsu);
        let ib = id(b, &mut dsu);
        dsu.union(ia, ib);
    }
    for p in g.pins.keys().chain(g.dots.keys()) {
        id(*p, &mut dsu);
    }
    let mut net_of_root: HashMap<usize, usize> = HashMap::new();
    let mut net = |p: Pt, dsu: &mut Dsu, nets: &mut Vec<PageNet>| {
        let r = dsu.find(ids[&p]);
        *net_of_root.entry(r).or_insert_with(|| {
            nets.push(PageNet::default());
            nets.len() - 1
        })
    };
    for &Seg { id: i, a, .. } in &g.segs {
        let n = net(a, &mut dsu, &mut g.nets);
        g.nets[n].wires.push(i);
        g.net_of_obj.insert(i, n);
    }
    // in fester Reihenfolge (das Modell trägt die Netze und wird verglichen)
    let mut dots: Vec<(Pt, ElementId)> = g.dots.iter().map(|(p, i)| (*p, *i)).collect();
    dots.sort();
    for (p, i) in dots {
        let n = net(p, &mut dsu, &mut g.nets);
        g.nets[n].dots.push(i);
        g.net_of_obj.insert(i, n);
    }
    let mut pin_keys: Vec<Pt> = g.pins.keys().copied().collect();
    pin_keys.sort();
    for p in pin_keys {
        let n = net(p, &mut dsu, &mut g.nets);
        for pin in g.pins[&p].clone() {
            g.net_of_obj.insert(pin.obj, n);
            g.nets[n].pins.push(pin);
        }
    }
}

/// Leiter und Netze eines Blatts aus seinem Graphen (Regel M4): Die Stücke eines Leiters stossen an glatten Knicken
/// aneinander (genau zwei Enden, kein Anschluss, kein Punkt, kein Durchgangspunkt, keine Leitung, die dort durchläuft);
/// an jedem anderen Punkt endet ein Leiter, und was dort ist, sagt sein Ende. Netze und ihre Teile sind die des Graphen.
pub fn conductors(g: &PageGraph) -> (Vec<kxmodel::Conductor>, Vec<kxmodel::Net>, HashMap<ElementId, usize>) {
    use kxmodel::{Conductor, End, Net};
    let mut ends: HashMap<Pt, Vec<(usize, bool)>> = HashMap::new();
    for (k, s) in g.segs.iter().enumerate() {
        if s.a != s.b {
            ends.entry(s.a).or_default().push((k, false));
            ends.entry(s.b).or_default().push((k, true));
        }
    }
    let through = |p: Pt| g.segs.iter().find(|s| on_segment(p, s.a, s.b)).map(|s| s.id);
    let bend = |p: Pt| ends.get(&p).is_some_and(|v| v.len() == 2) && !g.pins.contains_key(&p) && !g.dots.contains_key(&p) && !g.ports.contains_key(&p) && through(p).is_none();
    let link = |p: Pt| {
        g.links
            .iter()
            .find_map(|(a, b)| {
                if *a == p {
                    Some(*b)
                } else if *b == p {
                    Some(*a)
                } else {
                    None
                }
            })
            .and_then(|q| g.ports.get(&q).copied())
    };
    let end_at = |p: Pt| {
        if let Some(pin) = g.pins.get(&p).and_then(|v| v.first()) {
            End::Pin(pin.obj)
        } else if let Some(d) = g.dots.get(&p) {
            End::Junction(*d)
        } else if let Some(port) = g.ports.get(&p) {
            End::Through { port: *port, to: link(p) }
        } else if ends.get(&p).is_some_and(|v| v.len() >= 2) {
            End::Joint
        } else if let Some(w) = through(p) {
            End::OnWire(w)
        } else {
            End::Free
        }
    };
    let mut seen = vec![false; g.segs.len()];
    let mut out: Vec<Conductor> = Vec::new();
    for k in 0..g.segs.len() {
        if seen[k] {
            continue;
        }
        seen[k] = true;
        let s = g.segs[k];
        // vom Stück aus nach beiden Seiten über glatte Knicke weiter
        let mut wires = std::collections::VecDeque::from([s.id]);
        let mut path = std::collections::VecDeque::from([s.a, s.b]);
        for forward in [true, false] {
            loop {
                let p = if forward { *path.back().unwrap() } else { *path.front().unwrap() };
                if s.a == s.b || !bend(p) {
                    break;
                }
                let Some(&(n, at_b)) = ends[&p].iter().find(|(n, _)| !seen[*n]) else { break };
                seen[n] = true;
                let t = g.segs[n];
                let far = if at_b { t.a } else { t.b };
                if forward {
                    wires.push_back(t.id);
                    path.push_back(far);
                } else {
                    wires.push_front(t.id);
                    path.push_front(far);
                }
            }
        }
        let path: Vec<Pt> = path.into();
        let wires: Vec<ElementId> = wires.into();
        // was mitten auf einem Stück anschliesst
        let mut taps: Vec<End> = Vec::new();
        for w in path.windows(2) {
            for (p, v) in &g.pins {
                if on_segment(*p, w[0], w[1]) {
                    taps.extend(v.iter().map(|x| End::Pin(x.obj)));
                }
            }
            for (p, d) in &g.dots {
                if on_segment(*p, w[0], w[1]) {
                    taps.push(End::Junction(*d));
                }
            }
        }
        taps.sort_by_key(|t| match t {
            End::Pin(x) | End::Junction(x) => *x,
            _ => ElementId::default(),
        });
        let (first, last) = (path[0], path[path.len() - 1]);
        let net = g.net_of_obj.get(&s.id).copied().unwrap_or(0);
        out.push(Conductor { id: wires[0], wires, path: path.iter().map(|p| unkey(*p)).collect(), a: end_at(first), b: end_at(last), taps, net });
    }
    let mut nets: Vec<Net> = g
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<ElementId> = n.pins.iter().map(|p| p.obj).collect();
            pins.sort();
            pins.dedup();
            Net { conductors: Vec::new(), wires: n.wires.clone(), junctions: n.dots.clone(), pins }
        })
        .collect();
    for (i, c) in out.iter().enumerate() {
        if let Some(n) = nets.get_mut(c.net) {
            n.conductors.push(i);
        }
    }
    (out, nets, g.net_of_obj.clone())
}

/// How serious a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// One result of the connection check.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub page: i64,
    /// objects concerned (to select)
    pub objs: Vec<ElementId>,
    /// place on the page (marker)
    pub at: Option<[f64; 2]>,
    pub text: String,
}

/// Potentials of the whole project: page nets joined across objects and pages.
#[derive(Clone, Debug, Default)]
pub struct Potentials {
    /// Blattnetze je Blatt (geteilt mit dem Zwischenspeicher; ein Prinzipschema hat ein leeres)
    pub graphs: HashMap<i64, Arc<PageGraph>>,
    /// potential id per (page, page net)
    pub of_net: HashMap<(i64, usize), usize>,
    /// names per potential (connection names of interruption points, e.g. "L1")
    pub names: HashMap<usize, BTreeSet<String>>,
    /// connections of every symbol: sym -> [(page, page net, connection name)]
    pub sym_pins: HashMap<kxmodel::PlacementId, Vec<(i64, usize, String)>>,
    /// symbol kind and master link per sym
    pub kinds: HashMap<kxmodel::PlacementId, String>,
    pub masters: HashMap<kxmodel::PlacementId, kxmodel::PlacementId>,
    /// library name of every symbol ("Schliesser", "Öffner", "Schütz -11" …)
    pub sym_names: HashMap<kxmodel::PlacementId, String>,
}

impl Potentials {
    /// Potential of object `obj` (wire, dot or connection) on page `page`.
    pub fn of_object(&self, page: i64, obj: ElementId) -> Option<usize> {
        let n = *self.graphs.get(&page)?.net_of_obj.get(&obj)?;
        self.of_net.get(&(page, n)).copied()
    }

    /// Wires and dots of potential `pot` on page `page`.
    pub fn objects_on(&self, pot: usize, page: i64) -> Vec<ElementId> {
        let Some(g) = self.graphs.get(&page) else { return vec![] };
        let mut v = Vec::new();
        for (n, net) in g.nets.iter().enumerate() {
            if self.of_net.get(&(page, n)) == Some(&pot) {
                v.extend(net.wires.iter().copied());
                v.extend(net.dots.iter().copied());
            }
        }
        // feste Reihenfolge (die Netze eines Blatts entstehen über eine HashMap)
        v.sort_unstable();
        v
    }

    /// Pages that potential `pot` touches.
    pub fn pages_of(&self, pot: usize) -> BTreeSet<i64> {
        self.of_net.iter().filter(|(_, p)| **p == pot).map(|((pg, _), _)| *pg).collect()
    }

    /// Display name: "L1", "L1 / X1:3" … or empty.
    pub fn name(&self, pot: usize) -> String {
        self.names.get(&pot).map(|s| s.iter().cloned().collect::<Vec<_>>().join(" / ")).unwrap_or_default()
    }
}

fn conducts_through(kind: &str, pins: usize) -> bool {
    kind.contains("Kle") || (kind.contains("Kab") && pins == 2)
}

/// Connection names that belong to one switching path or coil:
/// 1–2, 3–4, 13–14, 21–22, 95–96, A1–A2 …
fn switch_pair(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_uppercase(), b.trim().to_ascii_uppercase());
    if (a == "A1" && b == "A2") || (a == "A2" && b == "A1") {
        return true;
    }
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(x), Ok(y)) => {
            let (lo, hi) = (x.min(y), x.max(y));
            hi == lo + 1 && lo % 2 == 1 && lo / 10 == hi / 10
        }
        _ => false,
    }
}

fn is_break(kind: &str) -> bool {
    kind.to_ascii_lowercase().starts_with("labb")
}

/// Zwischenspeicher der Netze einer Sitzung (`Session::potentials`).
#[derive(Default)]
pub(crate) struct NetCache {
    /// je Blatt: Stand des Blatts, ob es als Prinzipschema gilt, sein Blattnetz
    graphs: HashMap<i64, (u64, bool, Arc<PageGraph>)>,
    /// je Blatt: Stand und ob der Inhalt nach einem Prinzipschema aussieht (mehr Symbole ohne Art als Geräte)
    looks: HashMap<i64, (u64, bool)>,
    /// die Potentiale und der Stand, aus dem sie gebaut sind
    pot: Option<(NetStamp, Arc<Potentials>)>,
    /// Kanalbericht zu diesen Potentialen (`Session::channel_report`)
    pub(crate) chan: Option<(Arc<Potentials>, Arc<super::chantext::ChanReport>)>,
    /// je Blatt die Verbindungsprüfung zu seinem Blattnetz
    checks: HashMap<i64, (Arc<PageGraph>, Arc<PageCheck>)>,
}

/// Stand des Projekts für die Netze: je Blatt (Nummer, Stand, Prinzipschema) und der Stand der Projektdatei.
#[derive(PartialEq)]
struct NetStamp {
    pages: Vec<(i64, u64, bool)>,
    main: u64,
}

/// Zeigt der Inhalt ein Prinzipschema? Mindestens zwei Symbole ohne Art und mehr davon als Geräte (ein einzelnes
/// Symbol ohne Art, ein Logo oder ein Stempel, macht noch keines).
fn looks_principle(doc: &Doc) -> bool {
    let (mut princ, mut dev) = (0, 0);
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        if o.raw_get("kind").map(|k| k.trim().is_empty()).unwrap_or(true) {
            princ += 1;
        } else {
            dev += 1;
        }
    }
    princ >= 2 && princ > dev
}

impl Session {
    /// Is this page a principle diagram (pipes, ducts, symbols without a tag), not an electrical
    /// schematic? The person's choice (`sheet_kind_override`) comes first; else a page title with
    /// "Prinzip" says so, else the page shows more symbols without a kind than devices. Nets, the
    /// connection check and the wire lists leave such pages out: a pipe is no wire.
    pub fn is_principle_sheet(&self, num: i64) -> bool {
        if let Some(k) = self.sheet_kind_override.get(&num) {
            return *k;
        }
        let titled = match self.project() {
            Some(p) => p.page_by_num(num).is_some_and(|pg| pg.txt.to_lowercase().contains("prinzip")),
            None => self.title().to_lowercase().contains("prinzip"),
        };
        if titled {
            return true;
        }
        let Some(doc) = self.doc(num) else { return false };
        let mut cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((gen, looks)) = cache.looks.get(&num) {
            if *gen == doc.gen() {
                return *looks;
            }
        }
        let looks = looks_principle(doc);
        cache.looks.insert(num, (doc.gen(), looks));
        looks
    }

    /// Das nächste Schema-Blatt nach `num` in der Reihenfolge des Projekts: kein Prinzip-, Schaltschrank- oder
    /// Listenblatt. `None` auf dem letzten (dort führen Schienen nicht weiter).
    pub fn schema_page_after(&self, num: i64) -> Option<i64> {
        let pages: Vec<i64> = self.page_list().into_iter().map(|p| p.0).collect();
        let at = pages.iter().position(|p| *p == num)?;
        pages[at + 1..].iter().copied().find(|&n| !self.is_principle_sheet(n) && self.model(n).is_some_and(|m| m.tables.is_empty() && m.works().next().is_none()))
    }

    /// Nets of all pages joined to potentials. Loads all pages. Principle diagrams get an empty graph.
    /// Einmal je Stand: ohne Änderung seit der letzten Frage dieselben Potentiale, nach einer Änderung bauen nur
    /// geänderte Blätter ihr Netz neu (siehe Modulbeschreibung).
    pub fn potentials(&mut self) -> std::io::Result<Arc<Potentials>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let pages: Vec<(i64, u64, bool)> = nums.iter().map(|n| (*n, self.pages[n].doc.gen(), self.is_principle_sheet(*n))).collect();
        let stamp = NetStamp { pages, main: self.main_gen };
        // gesperrt nur zum Nachsehen und Ablegen: rechnet ein Arbeiter auf einer Lese-Kopie, wartet der Kern nicht
        let known = {
            let cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
            if let Some((st, pot)) = &cache.pot {
                if *st == stamp {
                    return Ok(pot.clone());
                }
            }
            cache.graphs.clone()
        };
        let mut pot = Potentials::default();
        for (n, gen, princ) in &stamp.pages {
            let graph = match known.get(n) {
                Some((g, p, graph)) if g == gen && p == princ => graph.clone(),
                _ => Arc::new(if *princ { PageGraph::default() } else { page_graph(&self.pages[n].doc) }),
            };
            pot.graphs.insert(*n, graph);
        }
        // index all page nets
        let mut keys: Vec<(i64, usize)> = Vec::new();
        for n in &nums {
            for k in 0..pot.graphs[n].nets.len() {
                keys.push((*n, k));
            }
        }
        let index: HashMap<(i64, usize), usize> = keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
        let mut dsu = Dsu::new(keys.len());
        let kinds: HashMap<kxmodel::PlacementId, String> =
            self.project().map(|p| p.symbols().map(|s| (crate::devices::placement_id(rec_index(s)), s.get_str("kind").unwrap_or_default().trim().to_string())).collect()).unwrap_or_default();
        let masters: HashMap<kxmodel::PlacementId, kxmodel::PlacementId> =
            self.project().map(|p| p.symbols().filter_map(|s| Some((crate::devices::placement_id(rec_index(s)), crate::devices::placement_id(master_of(s)?)))).collect()).unwrap_or_default();
        // where each symbol's connections are: sym -> [(page, net, name)]
        let mut sym_pins: HashMap<kxmodel::PlacementId, Vec<(i64, usize, String)>> = HashMap::new();
        for n in &nums {
            for (k, net) in pot.graphs[n].nets.iter().enumerate() {
                for p in &net.pins {
                    sym_pins.entry(p.sym).or_default().push((*n, k, p.name.clone()));
                }
            }
        }
        let mut names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (sym, pins) in &sym_pins {
            let kind = kinds.get(sym).map(|s| s.as_str()).unwrap_or("");
            if conducts_through(kind, pins.len()) {
                for w in pins.windows(2) {
                    dsu.union(index[&(w[0].0, w[0].1)], index[&(w[1].0, w[1].1)]);
                }
            }
            if is_break(kind) {
                for (pg, k, name) in pins {
                    if !name.is_empty() {
                        names.entry(index[&(*pg, *k)]).or_default().insert(name.clone());
                    }
                }
                if let Some(other) = masters.get(sym).and_then(|m| sym_pins.get(m)) {
                    if let (Some(a), Some(b)) = (pins.first(), other.first()) {
                        dsu.union(index[&(a.0, a.1)], index[&(b.0, b.1)]);
                    }
                }
            }
        }
        let mut root_names: HashMap<usize, BTreeSet<String>> = HashMap::new();
        for (i, k) in keys.iter().enumerate() {
            let r = dsu.find(i);
            pot.of_net.insert(*k, r);
            if let Some(ns) = names.get(&i) {
                root_names.entry(r).or_default().extend(ns.iter().cloned());
            }
        }
        pot.names = root_names;
        pot.sym_pins = sym_pins;
        pot.kinds = kinds;
        pot.masters = masters;
        pot.sym_names =
            self.project().map(|p| p.symbols().map(|s| (crate::devices::placement_id(rec_index(s)), s.get_str("name").unwrap_or_default().trim().to_string())).collect()).unwrap_or_default();
        let pot = Arc::new(pot);
        let mut cache = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner());
        // nur die Blätter dieses Stands behalten (gelöschte fallen weg)
        cache.graphs = stamp.pages.iter().map(|(n, gen, princ)| (*n, (*gen, *princ, pot.graphs[n].clone()))).collect();
        cache.pot = Some((stamp, pot.clone()));
        Ok(pot)
    }

    /// Connection check over all pages ("Verbindungen prüfen").
    pub fn check_connections(&mut self) -> std::io::Result<Vec<Finding>> {
        let pot = self.potentials()?;
        let mut out: Vec<Finding> = Vec::new();
        let kinds = &pot.kinds;
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            // a principle diagram has pipes, no wires: nothing to check
            if self.is_principle_sheet(*n) {
                continue;
            }
            let g = &pot.graphs[n];
            let known = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.get(n).filter(|(og, _)| Arc::ptr_eq(og, g)).map(|(_, c)| c.clone());
            let check = match known {
                Some(c) => c,
                None => {
                    let c = Arc::new(page_check(*n, g, &self.pages[n].doc));
                    self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.insert(*n, (g.clone(), c.clone()));
                    c
                }
            };
            out.extend(check.fixed.iter().cloned());
            // Kurzschluss und offene Anschlüsse hängen von der Geräteart (Projektdatei) ab: hier gefiltert
            let kind = |s: kxmodel::PlacementId| kinds.get(&s).map(|k| k.as_str()).unwrap_or("");
            let mut tags: HashMap<kxmodel::PlacementId, String> = HashMap::new();
            for c in &check.shorts {
                let k = kind(c.sym);
                if k.contains("Kle") || k.contains("Kab") || is_break(k) {
                    continue;
                }
                let tag = tags.entry(c.sym).or_insert_with(|| self.tag_of(c.sym, *n));
                out.push(Finding {
                    severity: Severity::Error,
                    page: *n,
                    objs: c.objs.clone(),
                    at: Some(c.at),
                    text: format!("Kurzschluss: {tag} {}–{} ist überbrückt (beide Anschlüsse auf derselben Leitung)", c.names.0, c.names.1),
                });
            }
            for c in &check.loose {
                if is_break(kind(c.sym)) {
                    continue;
                }
                let tag = tags.entry(c.sym).or_insert_with(|| self.tag_of(c.sym, *n));
                out.push(Finding { severity: Severity::Info, page: *n, objs: c.objs.clone(), at: Some(c.at), text: format!("Anschluss {} von {tag} ist nicht angeschlossen", c.names.0) });
            }
        }
        // Prüfungen gelöschter Blätter fallen weg
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.retain(|n, _| pot.graphs.contains_key(n));
        // different source potentials in one net (L1 with N, L1 with L2 …)
        let mut seen: HashSet<usize> = HashSet::new();
        for n in &nums {
            for k in 0..pot.graphs[n].nets.len() {
                let Some(&id) = pot.of_net.get(&(*n, k)) else { continue };
                if !seen.insert(id) {
                    continue;
                }
                let names: Vec<&String> =
                    pot.names.get(&id).map(|s| s.iter().filter(|x| super::sim::source_side(x).is_some() || x.trim().to_ascii_uppercase().starts_with("PE")).collect()).unwrap_or_default();
                if names.len() >= 2 {
                    let page = pot.pages_of(id).iter().next().copied().unwrap_or(*n);
                    let objs = pot.objects_on(id, page);
                    out.push(Finding {
                        severity: Severity::Error,
                        page,
                        objs,
                        at: None,
                        text: format!("Verschiedene Potentiale verbunden: {}", names.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" und ")),
                    });
                }
            }
        }
        // project: interruption points without counterpart
        if let Some(p) = self.project() {
            let has_back: HashSet<i64> = p.symbols().filter_map(master_of).collect();
            // (ein fehlendes Gegenstück liesse `p.sym` linear suchen: einmal alle Nummern)
            let ids: HashSet<i64> = p.symbols().map(rec_index).collect();
            let mut list = Vec::new();
            for s in p.symbols() {
                let kind = s.get_str("kind").unwrap_or_default();
                let id = rec_index(s);
                if is_break(kind.trim()) && !master_of(s).is_some_and(|m| ids.contains(&m)) && !has_back.contains(&id) {
                    if let Some(page) = s.get_str("pge").and_then(|x| x.trim().parse().ok()).and_then(|i| p.page_by_index(i)).map(|pg| pg.num) {
                        list.push((page, id, s.get_str("ans").unwrap_or_default()));
                    }
                }
            }
            for (page, id, ans) in list {
                let objs = self.locate(crate::devices::placement_id(id)).map(|(_, o)| o).unwrap_or_default();
                out.push(Finding { severity: Severity::Warning, page, objs, at: None, text: format!("Unterbrechungsstelle {} ohne Gegenstück", ans.trim()) });
            }
        }
        out.sort_by(|a, b| (a.severity, a.page).cmp(&(b.severity, b.page)));
        Ok(out)
    }

    /// Kennzeichen der Darstellung `p` für Meldungen ("-K1", oder "Sym 12", wenn sie keines hat).
    pub fn tag_of(&self, p: kxmodel::PlacementId, page: i64) -> String {
        self.tag_of_sym(p.as_i64(), page)
    }

    /// Kennzeichen des Geräts `d`, wie es auf Blatt `page` steht, in einer Zeile (`=Anlage` und `+Ort` nur, wo sie vom
    /// Blatt abweichen); leer, wenn es das Gerät nicht gibt.
    pub fn device_tag(&self, d: kxmodel::DeviceId, page: i64) -> String {
        self.project().and_then(|p| p.ken(d.as_i64())).map(|k| self.display_tag(k, page).replace('\n', "")).unwrap_or_default()
    }

    /// "-K1" (or "Sym 12") for messages.
    pub(crate) fn tag_of_sym(&self, sym: i64, page: i64) -> String {
        let p = match self.project() {
            Some(p) => p,
            None => return format!("Sym {sym}"),
        };
        let t = p
            .sym(sym)
            .and_then(|r| r.get_str("ken"))
            .and_then(|k| k.trim().parse::<i64>().ok())
            .and_then(|k| p.ken(k).cloned())
            .map(|k| self.display_tag(&k, page).replace('\n', ""))
            .unwrap_or_default();
        if t.is_empty() {
            format!("Sym {sym}")
        } else {
            t
        }
    }
}

/// Ein Anschluss-Befund, bevor die Geräteart bekannt ist: Kurzschluss (zwei Anschlüsse) oder offener Anschluss.
#[derive(Clone, Debug)]
struct PinCheck {
    sym: kxmodel::PlacementId,
    objs: Vec<ElementId>,
    at: [f64; 2],
    names: (String, String),
}

/// Die Verbindungsprüfung eines Blatts, einmal je Blattnetz (also je Blatt-Stand).
#[derive(Clone, Debug, Default)]
pub(crate) struct PageCheck {
    /// Befunde, die nur vom Blatt abhängen
    fixed: Vec<Finding>,
    shorts: Vec<PinCheck>,
    loose: Vec<PinCheck>,
}

/// Prüft ein Blatt: offene Enden, Abzweige ohne Punkt, Punkte, übereinanderliegende Leitungen, dazu die Kandidaten für
/// Kurzschluss und offene Anschlüsse.
fn page_check(page: i64, g: &PageGraph, doc: &Doc) -> PageCheck {
    let mut pc = PageCheck::default();
    let mut f = |sev: Severity, objs: Vec<ElementId>, at: Option<[f64; 2]>, text: String| pc.fixed.push(Finding { severity: sev, page, objs, at, text });
    // how many wire ends meet at each point
    let mut ends: HashMap<Pt, Vec<ElementId>> = HashMap::new();
    for &Seg { id: i, a, b, .. } in &g.segs {
        if a == b {
            f(Severity::Warning, vec![i], Some(unkey(a)), "Leitung ohne Länge".into());
            continue;
        }
        ends.entry(a).or_default().push(i);
        ends.entry(b).or_default().push(i);
    }
    // Fortsetzungszeichen „//“: schräge Striche über den Leitungsenden (Leitung geht im Feld weiter). Ein Ende darauf
    // ist gewollt offen und kein Abzweig.
    let marks: Vec<(Pt, Pt)> = doc
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| (key([v[0], v[1]]), key([v[2], v[3]]))))
        .filter(|(a, b)| a.0 != b.0 && a.1 != b.1)
        .collect();
    let on_mark = |p: Pt| marks.iter().any(|(a, b)| near_segment(p, *a, *b, 10.0));
    // Schiene, die hier aufhört: eine waagrechte Leitung, die an einer Unterbrechungsstelle «vom Blatt davor» beginnt,
    // darf am anderen Ende frei enden (letztes Schema-Blatt, `insert.net` setzt dort keine Weiterführung)
    let from_prev: HashSet<i64> =
        doc.objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().eq_ignore_ascii_case("lAbb_prv"))).filter_map(|o| o.raw_int("sym")).collect();
    let rail_end = |p: Pt, w: ElementId| {
        g.segs.iter().find(|s| s.id == w).is_some_and(|s| {
            let other = if s.a == p { s.b } else { s.a };
            s.a.1 == s.b.1 && g.pins.get(&other).is_some_and(|v| v.iter().any(|r| from_prev.contains(&r.sym.as_i64())))
        })
    };
    let mut reported: HashSet<Pt> = HashSet::new();
    let mut end_keys: Vec<&Pt> = ends.keys().collect();
    end_keys.sort();
    for p in end_keys {
        let wires = &ends[p];
        if g.pins.contains_key(p) || g.dots.contains_key(p) || g.ports.contains_key(p) || on_mark(*p) {
            continue;
        }
        let through: Vec<&Seg> = g.segs.iter().filter(|s| on_segment(*p, s.a, s.b)).collect();
        // Bündel-Darstellung: Einzelleitungen münden in eine dicke Sammelleitung (lsize ≥ 2), ohne Abzweig
        if !through.is_empty() && through.iter().all(|s| s.width >= 1.9) {
            continue;
        }
        let middle: Vec<ElementId> = through.iter().map(|s| s.id).collect();
        let has_pins = |w: &ElementId| g.net_of_obj.get(w).map(|k| !g.nets[*k].pins.is_empty()).unwrap_or(false);
        if !middle.is_empty() && (wires.iter().any(has_pins) || middle.iter().any(has_pins)) {
            let mut objs = wires.clone();
            objs.extend(middle);
            f(Severity::Error, objs, Some(unkey(*p)), "Abzweig ohne Verbindungspunkt: die Leitung endet auf einer anderen, ist aber nicht verbunden".into());
            reported.insert(*p);
        } else if wires.len() == 1 && !rail_end(*p, wires[0]) && g.net_of_obj.get(&wires[0]).map(|k| !g.nets[*k].pins.is_empty()).unwrap_or(false) {
            f(Severity::Warning, wires.clone(), Some(unkey(*p)), "Offenes Leitungsende".into());
        }
    }
    // dots that join nothing
    for (p, &i) in &g.dots {
        let branches = ends.get(p).map(|v| v.len()).unwrap_or(0) + g.segs.iter().filter(|s| on_segment(*p, s.a, s.b)).count() * 2;
        if branches == 0 {
            f(Severity::Warning, vec![i], Some(unkey(*p)), "Verbindungspunkt liegt auf keiner Leitung".into());
        } else if branches < 3 && !g.pins.contains_key(p) {
            f(Severity::Info, vec![i], Some(unkey(*p)), "Verbindungspunkt ohne Abzweig (überflüssig)".into());
        }
    }
    // overlapping wires on the same axis
    for (x, &Seg { id: i, a, b, .. }) in g.segs.iter().enumerate() {
        for &Seg { id: j, a: c, b: d, .. } in &g.segs[x + 1..] {
            let horiz = a.1 == b.1 && c.1 == d.1 && a.1 == c.1 && a.0 != b.0 && c.0 != d.0;
            let vert = a.0 == b.0 && c.0 == d.0 && a.0 == c.0 && a.1 != b.1 && c.1 != d.1;
            let ov = if horiz {
                a.0.max(b.0).min(c.0.max(d.0)) - a.0.min(b.0).max(c.0.min(d.0))
            } else if vert {
                a.1.max(b.1).min(c.1.max(d.1)) - a.1.min(b.1).max(c.1.min(d.1))
            } else {
                0
            };
            if ov > 0 {
                f(Severity::Warning, vec![i, j], Some(unkey(c)), "Leitungen liegen übereinander".into());
            }
        }
    }
    // device with two connections on the same net (bridged / short circuit)
    let mut per_sym: HashMap<kxmodel::PlacementId, Vec<(usize, &PinRef)>> = HashMap::new();
    for (k, net) in g.nets.iter().enumerate() {
        for p in &net.pins {
            per_sym.entry(p.sym).or_default().push((k, p));
        }
    }
    let mut syms: Vec<&kxmodel::PlacementId> = per_sym.keys().collect();
    syms.sort();
    for s in syms {
        let pins = &per_sym[s];
        for (x, (k1, p1)) in pins.iter().enumerate() {
            for (k2, p2) in &pins[x + 1..] {
                if k1 == k2 && key(p1.pt) != key(p2.pt) && !g.nets[*k1].wires.is_empty() && switch_pair(&p1.name, &p2.name) {
                    pc.shorts.push(PinCheck { sym: *s, objs: vec![p1.obj, p2.obj], at: p1.pt, names: (p1.name.clone(), p2.name.clone()) });
                }
            }
        }
    }
    // connections without wire (only devices that are wired elsewhere)
    for (k, net) in g.nets.iter().enumerate() {
        if !net.wires.is_empty() || net.pins.len() != 1 {
            continue;
        }
        let p = &net.pins[0];
        // die zweite Seite einer Klemme (`sPnt`) darf frei bleiben
        if p.side {
            continue;
        }
        let wired = per_sym.get(&p.sym).map(|v| v.iter().any(|(k2, _)| *k2 != k && !g.nets[*k2].wires.is_empty())).unwrap_or(false);
        if wired {
            pc.loose.push(PinCheck { sym: p.sym, objs: vec![p.obj], at: p.pt, names: (p.name.clone(), String::new()) });
        }
    }
    let _ = reported;
    pc
}

/// A plan of what drawing new wires does (see [`plan_wires_on`]).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WirePlan {
    /// junction dots that get set
    pub dots: Vec<[f64; 2]>,
    /// places where a new wire crosses another one without connecting
    pub crossings: Vec<[f64; 2]>,
}

/// Wires, junction dots and device connections of a page without the nets (one cheap pass; the basis of [`plan_wires_on`]).
pub fn wire_geometry(doc: &Doc) -> PageGraph {
    let mut g = PageGraph::default();
    collect(doc, &mut g);
    g
}

/// What drawing the wires `segs` (in this order, each as `add_wire` with `auto_dots`, else as `add_line`) does to the page
/// whose geometry is `g`: the junction dots that get set and the places where a new wire crosses another one without
/// connecting. The same rules as `auto_junctions`: the preview of the wire tool is exactly the click. The page itself is not
/// touched.
pub fn plan_wires_on(g: &PageGraph, segs: &[[f64; 4]], auto_dots: bool) -> WirePlan {
    let mut plan = WirePlan::default();
    // new wires get stand-in ids no page hands out; every set dot is remembered for the next wire
    let mut extra: Vec<Seg> = Vec::new();
    let mut dots: HashSet<Pt> = HashSet::new();
    for (k, s) in segs.iter().enumerate() {
        let (a, b) = (key([s[0], s[1]]), key([s[2], s[3]]));
        if a == b {
            continue;
        }
        for c in crossings_of(g, &extra, &dots, a, b) {
            if !plan.crossings.contains(&c) {
                plan.crossings.push(c);
            }
        }
        let i = ElementId::from_u32(u32::MAX - k as u32);
        extra.push(Seg { id: i, a, b, width: 1.0 });
        if auto_dots {
            for p in junction_points(g, &extra, &dots, &[i]) {
                dots.insert(p);
                plan.dots.push(unkey(p));
            }
        }
    }
    // a later wire of the path can end in a crossing and join the two: then it is no crossing any more
    plan.crossings.retain(|c| !dots.contains(&key(*c)));
    plan
}

/// Junction points for the wires `new` among the wires of the graph plus `extra` (sorted, without doubles); the rule
/// behind `auto_junctions`. `extra_dots`: dots set in the meantime.
fn junction_points(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, new: &[ElementId]) -> Vec<Pt> {
    let all = || g.segs.iter().chain(extra.iter());
    // wire ends at a point (counted only for the few ends of the new wires, no map of the whole page)
    let ends_at = |p: Pt| all().filter(|s| s.a != s.b && (s.a == p || s.b == p)).count();
    let free = |p: &Pt| !g.dots.contains_key(p) && !extra_dots.contains(p) && !g.pins.contains_key(p);
    let mut add: Vec<Pt> = Vec::new();
    for &Seg { id: i, a, b, .. } in all().filter(|s| new.contains(&s.id)) {
        if a == b {
            continue;
        }
        for e in [a, b] {
            let t = all().any(|s| s.id != i && on_segment(e, s.a, s.b));
            if free(&e) && (t || ends_at(e) >= 3) {
                add.push(e);
            }
        }
        for &Seg { id: j, a: c, b: d, .. } in all() {
            if j == i {
                continue;
            }
            for e in [c, d] {
                if free(&e) && on_segment(e, a, b) {
                    add.push(e);
                }
            }
        }
    }
    add.sort();
    add.dedup();
    add
}

/// Where the segment a–b crosses wires (of the graph and `extra`) in the inside of both (no end touches the other wire) and
/// nothing connects there (no dot, no device connection).
fn crossings_of(g: &PageGraph, extra: &[Seg], extra_dots: &HashSet<Pt>, a: Pt, b: Pt) -> Vec<[f64; 2]> {
    let o = |p: Pt, q: Pt, r: Pt| (q.0 as i128 - p.0 as i128) * (r.1 as i128 - p.1 as i128) - (q.1 as i128 - p.1 as i128) * (r.0 as i128 - p.0 as i128);
    let mut out: Vec<[f64; 2]> = Vec::new();
    let (lo, hi) = ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)));
    for &Seg { a: c, b: d, .. } in g.segs.iter().chain(extra.iter()) {
        // bounding boxes apart: no crossing (cheap test first)
        if c == d || c.0.max(d.0) < lo.0 || c.0.min(d.0) > hi.0 || c.1.max(d.1) < lo.1 || c.1.min(d.1) > hi.1 {
            continue;
        }
        let (o1, o2, o3, o4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
        if o1 == 0 || o2 == 0 || o3 == 0 || o4 == 0 || (o1 > 0) == (o2 > 0) || (o3 > 0) == (o4 > 0) {
            continue;
        }
        // intersection point (parameter along a–b)
        let t = o3 as f64 / (o3 - o4) as f64;
        let p = key([(a.0 as f64 + t * (b.0 - a.0) as f64) / 10.0, (a.1 as f64 + t * (b.1 - a.1) as f64) / 10.0]);
        if g.dots.contains_key(&p) || extra_dots.contains(&p) || g.pins.contains_key(&p) {
            continue;
        }
        let q = unkey(p);
        if !out.contains(&q) {
            out.push(q);
        }
    }
    out
}

impl Session {
    /// Draws a wire and sets the junction dots it needs (see
    /// [`Session::auto_junctions`]). Returns the line and the dots added.
    pub fn add_wire(&mut self, num: i64, a: [f64; 2], b: [f64; 2], style: &crate::style::Style) -> Option<(kxmodel::ElementId, usize)> {
        let i = self.add_line(num, a, b, style)?;
        let dots = self.auto_junctions(num, &[i]);
        Some((i, dots))
    }

    /// Junction dots for the wires `new`: where an end of a new wire lies on
    /// the middle of another wire, where an existing wire ends on the middle
    /// of a new wire, and where three or more wire ends meet. Never on a
    /// device connection (those connect anyway). Returns the dots added.
    pub fn auto_junctions(&mut self, num: i64, new: &[kxmodel::ElementId]) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let add = junction_points(&page_graph(doc), &[], &HashSet::new(), new);
        for p in &add {
            self.add_point(num, unkey(*p));
        }
        add.len()
    }

    /// What drawing the wires `segs` one after the other would do to page `num` (see [`plan_wires_on`]); nothing is changed.
    pub fn plan_wires(&self, num: i64, segs: &[[f64; 4]], auto_dots: bool) -> WirePlan {
        match self.doc(num) {
            Some(doc) => plan_wires_on(&wire_geometry(doc), segs, auto_dots),
            None => WirePlan::default(),
        }
    }

    /// Points a wire snaps to: device connections, wire ends, junction dots.
    pub fn snap_points(&self, num: i64) -> Vec<[f64; 2]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        let g = page_graph(doc);
        let mut v: Vec<Pt> = g.pins.keys().chain(g.dots.keys()).copied().collect();
        for s in &g.segs {
            v.push(s.a);
            v.push(s.b);
        }
        // pipe and duct connections of principle symbols (`sPnt`) attract the wire tool as well
        v.extend(self.port_points(num).into_iter().map(|(p, _)| key(p)));
        v.sort();
        v.dedup();
        v.into_iter().map(unkey).collect()
    }
}

impl Session {
    /// Pipe and duct connections (`sPnt`) of the symbols on a page: point and symbol id (0 = none).
    pub fn port_points(&self, num: i64) -> Vec<([f64; 2], Option<kxmodel::PlacementId>)> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects
            .iter()
            .enumerate()
            .filter(|(_, o)| o.raw_kind() == "sPnt")
            .filter_map(|(i, o)| {
                let p = o.raw_nums("pt").filter(|v| v.len() >= 2)?;
                Some(([p[0], p[1]], self.sym_of_object_slots(num, i).map(crate::devices::placement_id)))
            })
            .collect()
    }

    /// Wire segments of a page (x0, y0, x1, y1), for snapping onto wires.
    pub fn wire_segments(&self, num: i64) -> Vec<[f64; 4]> {
        let Some(doc) = self.doc(num) else { return vec![] };
        doc.objects.iter().filter(|o| is_wire(o)).filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]])).collect()
    }
}

impl PageGraph {
    /// Wire segments (x0, y0, x1, y1) of net `k`.
    pub fn net_segments(&self, k: usize) -> Vec<[f64; 4]> {
        let Some(net) = self.nets.get(k) else { return vec![] };
        self.segs
            .iter()
            .filter(|s| net.wires.contains(&s.id))
            .map(|s| {
                let (a, b) = (unkey(s.a), unkey(s.b));
                [a[0], a[1], b[0], b[1]]
            })
            .collect()
    }
}
