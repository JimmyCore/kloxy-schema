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
//! **Once per state**: `Session::potentials` keeps the page nets per page and page state and the
//! potentials per project state. After a change only the changed page rebuilds its net; whoever asks afterwards
//! (follow-up, navigator, findings, I/O list) gets the same potentials.

use super::xref::master_of;
use super::Session;
use crate::doc::Doc;
use crate::project::rec_index;
use kxmodel::ElementId;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

mod check;
mod potentials;
mod wiring;

pub use check::{Finding, Severity};
pub use kxmodel::graph::conductors;
pub(crate) use potentials::NetCache;
pub use potentials::Potentials;
pub use wiring::{plan_wires_on, wire_geometry, WirePlan};

// the geometry rules live in `kxmodel::graph`; the nets read EWF only in `collect`
pub(crate) use kxmodel::graph::{junction_points, key, near_segment, on_segment, pair_ports, unkey, Dsu, GraphInput, Pt, Seg, WirePiece};
pub use kxmodel::graph::{PageGraph, PageNet, PinRef};

pub use crate::estimate::is_wire;

/// Builds the nets of a page.
pub fn page_graph(doc: &Doc) -> PageGraph {
    PageGraph::build(collect(doc))
}

/// Wires, junction dots and device connections of a page (the raw geometry of a graph).
fn collect(doc: &Doc) -> GraphInput {
    let mut input = GraphInput::default();
    let mut pnt = false;
    let ids: Vec<ElementId> = doc.ids().into_iter().map(ElementId::from_u32).collect();
    for (i, o) in doc.objects.iter().enumerate() {
        match o.raw_kind().as_str() {
            "sPnt" => pnt = true,
            "sAns" => {
                let (Some(s), Some(p)) = (o.raw_int("sym").filter(|s| *s > 0), o.raw_nums("pt").filter(|v| v.len() >= 2)) else { continue };
                let pt = [p[0], p[1]];
                input.pins.push(PinRef { obj: ids[i], sym: crate::devices::placement_id(s), name: o.text().unwrap_or_default().trim().to_string(), pt, side: false });
            }
            "Line" if is_wire(o) => {
                if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                    input.wires.push(WirePiece { id: ids[i], a: [v[0], v[1]], b: [v[2], v[3]], width: o.style.lsize() });
                }
            }
            "Point" => {
                if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                    input.dots.push(([v[0], v[1]], ids[i]));
                }
            }
            _ => {}
        }
    }
    // `sPnt` in a symbol of the circuit diagram (measured on a real user schematic, compared with EWF output):
    // * terminal with one pin: `sPnt` is its second side (same name, same symbol number), wires end on both;
    // * else pass-through: the wire is interrupted at the symbol or label and continues behind it; two points
    //   on one axis belong together.
    if !pnt {
        return input;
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
                input.pins.push(PinRef { obj: ids[i], sym: crate::devices::placement_id(sym), name: name.clone(), pt, side: true });
            }
            continue;
        }
        input.ports.extend(pnts.iter().map(|(i, p)| (*p, ids[*i])));
        let points: Vec<[f64; 2]> = pnts.iter().map(|(_, p)| *p).collect();
        input.links.extend(pair_ports(&points));
    }
    input
}
