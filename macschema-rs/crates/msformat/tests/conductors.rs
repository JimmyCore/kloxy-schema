//! Etappe E2.4, Regel M4: Leiter mit ihren Enden im Modell. Prüfschalter aus dem Plan: Die Netze, die sich allein aus
//! den Enden der Leiter ergeben (Anschluss, Verbindungspunkt, Durchgang, Stoss verbinden; «auf einer Leitung» und «frei»
//! nicht), sind genau die Netze der bisherigen Netzlogik, auf jedem Blatt des Beispielprojekts und von EWFs eigenem
//! Schema.

mod common;
use common::*;
use kxmodel::{ElementId, End, Sheet, P};
use msformat::session::Session;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Node {
    Wire(ElementId),
    Obj(ElementId),
    Point(i64, i64),
}

#[derive(Default)]
struct Dsu {
    at: HashMap<Node, usize>,
    up: Vec<usize>,
}

impl Dsu {
    fn id(&mut self, n: Node) -> usize {
        let k = self.up.len();
        let i = *self.at.entry(n).or_insert(k);
        if i == k {
            self.up.push(k);
        }
        i
    }
    fn find(&mut self, n: Node) -> usize {
        let mut x = self.id(n);
        while self.up[x] != x {
            self.up[x] = self.up[self.up[x]];
            x = self.up[x];
        }
        x
    }
    fn union(&mut self, a: Node, b: Node) {
        let (a, b) = (self.find(a), self.find(b));
        if a != b {
            self.up[a.max(b)] = a.min(b);
        }
    }
}

fn point(p: P) -> Node {
    Node::Point((p[0] * 10.0).round() as i64, (p[1] * 10.0).round() as i64)
}

/// Prüft ein Blatt; liefert (Leiter, Enden an Anschlüssen).
fn compare(m: &Sheet, what: &str) -> (usize, usize) {
    // wo die punktförmigen Teile liegen (Anschlüsse, Durchgangspunkte, Verbindungspunkte)
    let mut loc: HashMap<ElementId, P> = HashMap::new();
    for t in m.devices.iter().chain(&m.locked_devices).flat_map(|d| &d.texts).chain(&m.loose_texts) {
        if let Some(p) = t.at {
            loc.insert(t.id, p);
        }
    }
    for j in &m.junctions {
        loc.insert(j.id, j.at);
    }
    let mut d = Dsu::default();
    let on = |d: &mut Dsu, from: Node, x: ElementId| {
        d.union(from, Node::Obj(x));
        if let Some(p) = loc.get(&x) {
            d.union(Node::Obj(x), point(*p));
        }
    };
    let mut at_pins = 0;
    for c in &m.conductors {
        let me = Node::Wire(c.wires[0]);
        for w in &c.wires {
            d.union(me, Node::Wire(*w));
        }
        let (pa, pb) = c.end_points().expect("Verlauf");
        for (e, p) in [(c.a, pa), (c.b, pb)].into_iter().chain(c.taps.iter().map(|t| (*t, pa))) {
            match e {
                End::Pin(x) => {
                    at_pins += 1;
                    on(&mut d, me, x);
                }
                End::Junction(x) => on(&mut d, me, x),
                End::Through { port, to } => {
                    on(&mut d, me, port);
                    if let Some(to) = to {
                        on(&mut d, Node::Obj(port), to);
                    }
                }
                End::Joint => d.union(me, point(p)),
                End::OnWire(_) | End::Free => {}
            }
        }
    }
    // Anschlüsse und Punkte am selben Ort hängen zusammen (wie im Graphen)
    for n in &m.nets {
        for x in n.pins.iter().chain(&n.junctions) {
            on(&mut d, Node::Obj(*x), *x);
        }
    }
    // jedes Netz ist genau eine Gruppe, verschiedene Netze sind verschiedene Gruppen
    let mut root_of_net: HashMap<usize, usize> = HashMap::new();
    for (k, n) in m.nets.iter().enumerate() {
        let parts: Vec<Node> = n.wires.iter().map(|w| Node::Wire(*w)).chain(n.junctions.iter().chain(&n.pins).map(|x| Node::Obj(*x))).collect();
        let roots: Vec<usize> = parts.iter().map(|p| d.find(*p)).collect();
        assert!(roots.windows(2).all(|r| r[0] == r[1]), "{what}: Netz {k} zerfällt nach den Enden der Leiter: {n:?}");
        if let Some(r) = roots.first() {
            if let Some(other) = root_of_net.insert(*r, k) {
                panic!("{what}: die Enden der Leiter verbinden die Netze {other} und {k}: {:?} / {n:?}", m.nets[other]);
            }
        }
    }
    // jede Leitung gehört zu genau einem Leiter
    let mut count: HashMap<ElementId, usize> = HashMap::new();
    for c in &m.conductors {
        for w in &c.wires {
            *count.entry(*w).or_default() += 1;
        }
    }
    for w in &m.wires {
        assert_eq!(count.get(&w.id), Some(&1), "{what}: Leitung {:?} in {} Leitern", w.id, count.get(&w.id).unwrap_or(&0));
    }
    let bent = m.conductors.iter().filter(|c| c.wires.len() >= 2).count();
    if bent > 0 {
        eprintln!("{what}: {bent} geknickte Leiter");
    }
    (m.conductors.len(), at_pins)
}

fn all_pages(dir: &Path, name: &str) -> (usize, usize, usize) {
    let mut s = Session::open(dir).unwrap();
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let (mut pages, mut cond, mut pins) = (0, 0, 0);
    for n in nums {
        s.ensure_loaded(n).unwrap();
        let m = s.model(n).unwrap();
        let (c, p) = compare(&m, &format!("{name} Blatt {n}"));
        pages += 1;
        cond += c;
        pins += p;
    }
    (pages, cond, pins)
}

#[test]
fn the_ends_of_the_conductors_give_the_same_nets_as_before() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let (pages, cond, pins) = all_pages(&demo, "Mehrzweckhalle Nord");
    eprintln!("Mehrzweckhalle Nord: {pages} Blätter, {cond} Leiter, {pins} Enden an Anschlüssen");
    assert!(pages > 5 && cond > 50 && pins > 50, "{pages} {cond} {pins}");
    if let Some((_base, dir)) = setup("conductors") {
        let (pages, cond, pins) = all_pages(&dir, "Schema_A3");
        eprintln!("Schema_A3: {pages} Blätter, {cond} Leiter, {pins} Enden an Anschlüssen");
        assert!(cond > 100, "{cond}");
    }
}

#[test]
fn a_conductor_runs_from_pin_to_pin_over_its_bends() {
    let demo = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
    let mut s = Session::open(&demo).unwrap();
    s.ensure_loaded(101).unwrap();
    let m = s.model(101).unwrap();
    let pin = |e: End| match e {
        End::Pin(x) => m.devices.iter().find(|d| d.pins.iter().any(|p| p.id == x)).map(|d| (d.tag(), d.pins.iter().find(|p| p.id == x).unwrap().name.clone())),
        _ => None,
    };
    // ein Leiter von Anschluss zu Anschluss: seine Enden liegen auf den Anschlüssen
    let c = m.conductors.iter().find(|c| pin(c.a).is_some() && pin(c.b).is_some()).expect("ein Leiter zwischen zwei Anschlüssen");
    let (a, b) = c.end_points().unwrap();
    let at = |e: End| m.devices.iter().flat_map(|d| &d.pins).find(|p| End::Pin(p.id) == e).map(|p| p.at).unwrap();
    assert!(kxmodel::same(a, at(c.a)) && kxmodel::same(b, at(c.b)));
    // über Knicke: die Stücke liegen in der Reihenfolge des Verlaufs, ein Knick ist kein Ende
    let bent: Vec<_> = m.conductors.iter().filter(|c| c.wires.len() >= 2).collect();
    assert!(!bent.is_empty(), "ein geknickter Leiter auf Blatt 101");
    for c in &bent {
        assert_eq!(c.path.len(), c.wires.len() + 1);
        for (w, seg) in c.wires.iter().zip(c.path.windows(2)) {
            let wire = m.wires.iter().find(|x| x.id == *w).unwrap();
            assert!((kxmodel::same(wire.a, seg[0]) && kxmodel::same(wire.b, seg[1])) || (kxmodel::same(wire.a, seg[1]) && kxmodel::same(wire.b, seg[0])));
        }
    }
    // Netz und Leiter finden sich gegenseitig
    assert_eq!(m.conductor_of(bent[0].wires[1]).map(|x| x.id), Some(bent[0].id));
    assert_eq!(m.net_of(c.wires[0]), Some(c.net));
    if let End::Pin(x) = c.a {
        assert_eq!(m.net_of(x), Some(c.net));
        assert!(m.conductors_at(c.a).any(|x| x.id == c.id));
    }
    eprintln!("{:?} {:?} → {:?} {:?}", pin(c.a), c.a, pin(c.b), c.b);
}
