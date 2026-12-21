//! Conductors and nets of a kloxy sheet, with the potentials and conductor attributes the wire pieces carry. The
//! geometry goes into the same graph every format uses (`kxmodel::graph`): wire pieces, junctions and pins in drawing
//! order, then per device its pass-through points and the second sides of its terminal.

use crate::file::{Device, Item, Part, ProjectData, SheetFile};
use crate::map;
use kxmodel::graph::{conductors, GraphInput, PageGraph, PinRef, WirePiece};
use kxmodel::{ElementId, PlacementId, Sheet};
use std::collections::HashMap;

fn e(n: u32) -> ElementId {
    ElementId::from_u32(n)
}

/// The raw geometry of a sheet file.
pub(crate) fn input(f: &SheetFile) -> GraphInput {
    let mut input = GraphInput::default();
    let items: HashMap<u32, &Item> = f.items.iter().map(|i| (i.id(), i)).collect();
    // pins of devices by part id, with the placement of their device
    let mut pins: HashMap<u32, (&Device, &Part)> = HashMap::new();
    for d in f.items.iter().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }) {
        for p in &d.parts {
            pins.insert(p.id(), (d, p));
        }
    }
    for id in &f.head.order {
        if let Some((d, Part::Pin { name, at, .. })) = pins.get(id) {
            if let Some(sym) = d.placement {
                input.pins.push(PinRef { obj: e(*id), sym: PlacementId::from_i64(sym), name: name.trim().to_string(), pt: *at, side: false });
            }
            continue;
        }
        match items.get(id) {
            Some(Item::Wire { a, b, stroke, .. }) => input.wires.push(WirePiece { id: e(*id), a: *a, b: *b, width: stroke.width_pt }),
            Some(Item::Junction { at, .. }) => input.dots.push((*at, e(*id))),
            Some(Item::DeviceText { field, text, at: Some(at), placement: Some(sym), .. }) if field == "pin" => {
                input.pins.push(PinRef { obj: e(*id), sym: PlacementId::from_i64(*sym), name: text.trim().to_string(), pt: *at, side: false })
            }
            _ => {}
        }
    }
    // devices in drawing order: second sides of a terminal, else pass-through points and their pairs
    let pos: HashMap<u32, usize> = f.head.order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
    let mut devices: Vec<&Device> = f.items.iter().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }).collect();
    devices.sort_by_key(|d| (pos.get(&d.id).copied(), d.id));
    for d in devices {
        let at: HashMap<u32, kxmodel::P> = d.parts.iter().filter_map(|p| if let Part::Port { id, at, .. } = p { Some((*id, *at)) } else { None }).collect();
        let pin_name = d.parts.iter().find_map(|p| if let Part::Pin { name, .. } = p { Some(name.trim().to_string()) } else { None });
        for p in &d.parts {
            let Part::Port { id, at: pt, side, link, .. } = p else { continue };
            if *side {
                if let (Some(sym), Some(name)) = (d.placement, &pin_name) {
                    input.pins.push(PinRef { obj: e(*id), sym: PlacementId::from_i64(sym), name: name.clone(), pt: *pt, side: true });
                }
                continue;
            }
            input.ports.push((*pt, e(*id)));
            // a pair is listed once, from the point drawn first
            if let Some(other) = link.and_then(|l| at.get(&l).map(|q| (l, *q))) {
                let first = d.parts.iter().position(|q| q.id() == *id) < d.parts.iter().position(|q| q.id() == other.0);
                if first {
                    input.links.push((*pt, other.1));
                }
            }
        }
    }
    input
}

/// Fills conductors and nets of `s` from the file: the graph, then the potential of each net from the first of its
/// wire pieces that names one, else from the interruption points on it, and the attributes of each conductor from its
/// first piece.
pub fn apply(s: &mut Sheet, f: &SheetFile, data: &ProjectData) {
    let g = PageGraph::build(input(f));
    apply_graph(s, f, data, &g);
}

pub(crate) fn apply_graph(s: &mut Sheet, f: &SheetFile, data: &ProjectData, g: &PageGraph) {
    (s.conductors, s.nets, s.net_index) = conductors(g);
    let wires: HashMap<ElementId, &Item> = f.items.iter().filter(|i| matches!(i, Item::Wire { .. })).map(|i| (e(i.id()), i)).collect();
    let potentials: HashMap<u32, kxmodel::Potential> = data.potentials.iter().map(|p| (p.id, map::potential(p))).collect();
    let breaks = s.break_potentials();
    for (net, from_breaks) in s.nets.iter_mut().zip(breaks) {
        net.potential = net
            .wires
            .iter()
            .find_map(|w| match wires.get(w) {
                Some(Item::Wire { potential: Some(p), .. }) => potentials.get(p).cloned(),
                _ => None,
            })
            .or(from_breaks);
    }
    for c in s.conductors.iter_mut() {
        if let Some(Item::Wire { conductor: Some(rec), .. }) = wires.get(&c.id) {
            c.attrs = map::conductor(rec);
        }
    }
}
