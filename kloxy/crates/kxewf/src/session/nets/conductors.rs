//! Conductors of a page: wire pieces joined at smooth bends, with their ends.

use super::*;

/// Conductors and nets of a page from its graph: the pieces of a conductor meet at smooth bends
/// (exactly two ends, no pin, no junction, no pass-through point, no wire running through there);
/// at every other point a conductor ends, and what is there is its end. Nets and their parts are those of the graph.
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
        // from the piece onward to both sides across smooth bends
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
        // what connects in the middle of a piece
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
        out.push(Conductor { id: wires[0], wires, path: path.iter().map(|p| unkey(*p)).collect(), a: end_at(first), b: end_at(last), taps, net, attrs: Default::default() });
    }
    let mut nets: Vec<Net> = g
        .nets
        .iter()
        .map(|n| {
            let mut pins: Vec<ElementId> = n.pins.iter().map(|p| p.obj).collect();
            pins.sort();
            pins.dedup();
            Net { conductors: Vec::new(), wires: n.wires.clone(), junctions: n.dots.clone(), pins, potential: None }
        })
        .collect();
    for (i, c) in out.iter().enumerate() {
        if let Some(n) = nets.get_mut(c.net) {
            n.conductors.push(i);
        }
    }
    (out, nets, g.net_of_obj.clone())
}
