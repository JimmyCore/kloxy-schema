//! The terminal plan on the model: where each terminal leads to along the wiring as it is drawn now.
//!
//! From the first connection of a terminal the wires are followed upwards and downwards. Cable cores on the way are
//! passed (the one below is the core of the terminal); the first connection of another device ends the way. The side with
//! the cable is the field side (default: below), the other side is the cabinet.

use crate::graph::{key, Pt};
use crate::{Class, PlacementId, Sheet};
use std::collections::{HashMap, HashSet, VecDeque};

/// A connection of a device: the placement and the place of the connection among its connections.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PinAt {
    pub placement: PlacementId,
    pub index: usize,
}

/// Where a terminal leads to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TerminalLinks {
    /// the cable core on the field side
    pub cable: Option<PinAt>,
    /// the first connection of a device on the field side
    pub outer: Option<PinAt>,
    /// the first connection of a device on the cabinet side
    pub inner: Option<PinAt>,
}

/// A connection with what is needed to follow a wire to it.
#[derive(Clone, Copy)]
struct Pin {
    at: PinAt,
    cable: bool,
}

struct Graph {
    adj: HashMap<Pt, Vec<Pt>>,
    pins: HashMap<Pt, Vec<Pin>>,
}

/// `p` lies on the inside of the axis-parallel segment `a`–`b`.
fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    if a.0 == b.0 && p.0 == a.0 {
        return p.1 > a.1.min(b.1) && p.1 < a.1.max(b.1);
    }
    if a.1 == b.1 && p.1 == a.1 {
        return p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0);
    }
    false
}

/// Wires end where they meet each other or a connection; an end on the middle of another wire connects only at a junction
/// dot, a connection always splits the wire.
fn build(sheet: &Sheet) -> Graph {
    let mut pins: HashMap<Pt, Vec<Pin>> = HashMap::new();
    for d in sheet.devices.iter().chain(&sheet.locked_devices) {
        let Some(placement) = d.placement else { continue };
        for (index, p) in d.pins.iter().enumerate() {
            pins.entry(key(p.at)).or_default().push(Pin { at: PinAt { placement, index }, cable: d.class == Class::Cable });
        }
    }
    let segs: Vec<(Pt, Pt)> = sheet.wires.iter().map(|w| (key(w.a), key(w.b))).filter(|(a, b)| a != b).collect();
    let dots: HashSet<Pt> = sheet.junctions.iter().map(|j| key(j.at)).collect();
    let mut cut: HashSet<Pt> = pins.keys().copied().collect();
    cut.extend(dots);
    let mut adj: HashMap<Pt, Vec<Pt>> = HashMap::new();
    for (a, b) in segs {
        let mut pts: Vec<Pt> = cut.iter().copied().filter(|p| on_segment(*p, a, b)).collect();
        pts.push(a);
        pts.push(b);
        pts.sort_by_key(|p| (p.0 - a.0).abs() + (p.1 - a.1).abs());
        pts.dedup();
        for w in pts.windows(2) {
            adj.entry(w[0]).or_default().push(w[1]);
            adj.entry(w[1]).or_default().push(w[0]);
        }
    }
    Graph { adj, pins }
}

/// Follows the wires from `start` in direction `up` (first step only): the cable cores passed and the first connection of
/// a device other than `own`.
fn trace(g: &Graph, start: Pt, up: bool, own: PlacementId) -> (Vec<Pin>, Option<Pin>) {
    let mut seen: HashSet<Pt> = HashSet::new();
    seen.insert(start);
    let mut q: VecDeque<(Pt, Vec<Pin>)> = VecDeque::new();
    for n in g.adj.get(&start).into_iter().flatten() {
        if (up && n.1 > start.1) || (!up && n.1 < start.1) {
            q.push_back((*n, Vec::new()));
        }
    }
    while let Some((p, mut cables)) = q.pop_front() {
        if !seen.insert(p) {
            continue;
        }
        if let Some(ps) = g.pins.get(&p) {
            let mut device = None;
            for pin in ps.iter().filter(|pin| pin.at.placement != own) {
                if pin.cable {
                    cables.push(*pin);
                } else if device.is_none() {
                    device = Some(*pin);
                }
            }
            if device.is_some() {
                return (cables, device);
            }
        }
        for n in g.adj.get(&p).into_iter().flatten() {
            if !seen.contains(n) {
                q.push_back((*n, cables.clone()));
            }
        }
    }
    (Vec::new(), None)
}

/// Where every terminal of the sheet leads to, in drawing order of the terminals.
pub fn terminal_links(sheet: &Sheet) -> Vec<(PlacementId, TerminalLinks)> {
    let g = build(sheet);
    let mut out = Vec::new();
    for d in sheet.devices.iter().filter(|d| d.class == Class::Terminal) {
        let (Some(placement), Some(first)) = (d.placement, d.pins.first()) else { continue };
        let start = key(first.at);
        let up = trace(&g, start, true, placement);
        let down = trace(&g, start, false, placement);
        // the field side is the one with the cable (default: below)
        let (ext, int) = if up.0.is_empty() || !down.0.is_empty() { (down, up) } else { (up, down) };
        out.push((placement, TerminalLinks { cable: ext.0.first().map(|c| c.at), outer: ext.1.map(|d| d.at), inner: int.1.map(|d| d.at) }));
    }
    out
}
