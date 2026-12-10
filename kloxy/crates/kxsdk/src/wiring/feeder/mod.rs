//! Field feeder: terminals, cable and field device stacked in one path, in fixed bands.
//!
//! Layout ("terminals with the field devices below", as in the sample schematic):
//!
//! ```text
//!   cabinet on top (contactor, relay, PLC channel)
//!   ── terminal line y = K ───────────  terminals, one per core, 20 pt apart, squares touch
//!   ── cable         y = K − 40 ──────  cable with cores at the same x as the terminals
//!   ── field device  y = K − 60 ──────  device pins (top row), box below
//! ```
//!
//! In the sample schematic (sheet 11) the terminals lie at 454, the cable at 414 and the motor at 394: the same
//! distances. The terminal line is free per sheet, the distances below it are the standard
//! ([`Bands`], adjustable in the company standard).

use crate::geom::P;
use kxmodel::edit::{Edit, Splice, Store, Symbol};
use kxmodel::{ElementId, Sheet, SheetId};
use serde::{Deserialize, Serialize};

mod bands;
mod fielddev;

pub use bands::{above_terminal_line, check_bands, default_line, layout_of, page_layout, snap_line, AboveLine, BandFinding};
pub use fielddev::{by_role, field_devices, resolve, FieldPaths, FieldSyms};

/// Distance terminal line → cable.
pub const CABLE_DY: f64 = 40.0;
/// Distance terminal line → pins of the field device.
pub const DEVICE_DY: f64 = 60.0;
/// Wire stub above the terminals (so one can connect from above).
pub const STUB: f64 = 20.0;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bands {
    pub cable: f64,
    pub device: f64,
}

impl Default for Bands {
    fn default() -> Self {
        Bands { cable: CABLE_DY, device: DEVICE_DY }
    }
}

/// What a field feeder draws (without library symbols).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// terminal line
    pub k: f64,
    /// x of the cores, ascending
    pub xs: Vec<f64>,
    /// terminals, left to right
    pub terms: Vec<P>,
    /// cable cores: the first carries the cable, the others are part symbols
    pub cores: Vec<P>,
    /// insertion point of the field device
    pub device: P,
    /// vertical wires from above the terminals down to the device pins
    pub wires: Vec<(P, P)>,
}

/// Plan for a field device with pins `pins` (relative to the insertion point), first pin
/// at x = `at_x`, terminal line at `k`. Only devices with all pins in one row on top.
pub fn plan(pins: &[(String, P)], at_x: f64, k: f64, b: &Bands) -> Result<Plan, String> {
    if pins.len() < 2 {
        return Err("Das Gerät hat weniger als zwei Anschlüsse.".into());
    }
    let y0 = pins[0].1[1];
    if pins.iter().any(|p| (p.1[1] - y0).abs() > 0.01) {
        return Err("Die Anschlüsse des Geräts liegen nicht in einer Reihe (z.B. Anschlüsse oben und unten).".into());
    }
    let mut xs: Vec<f64> = pins.iter().map(|p| at_x + p.1[0]).collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|a, b| (*a - *b).abs() < 0.01);
    let device = [at_x, k - b.device - y0];
    let ytop = k + STUB;
    Ok(Plan { k, terms: xs.iter().map(|x| [*x, k]).collect(), cores: xs.iter().map(|x| [*x, k - b.cable]).collect(), wires: xs.iter().map(|x| ([*x, ytop], [*x, k - b.device])).collect(), device, xs })
}

/// What was placed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// objects of the feeder on the sheet, in drawing order
    pub objects: Vec<kxmodel::ElementId>,
    pub device_tag: String,
    pub cable_tag: String,
    /// terminal strip and terminal numbers, left to right
    pub strip_tag: String,
    pub terminals: Vec<String>,
}

/// The device whose first part is `r[0]` (objects just placed).
fn placed<'a>(m: &'a Sheet, r: &[ElementId]) -> Option<&'a kxmodel::Placement> {
    m.devices.iter().find(|d| r.first() == Some(&d.id))
}

fn tag_in(m: &Sheet, r: &[ElementId]) -> String {
    placed(m, r).map(|d| d.tag()).unwrap_or_default()
}

fn pin_in(m: &Sheet, r: &[ElementId]) -> String {
    placed(m, r).and_then(|d| d.pins.first().map(|p| p.name.clone())).unwrap_or_default()
}

/// Places `symbol` at `at`; the parts of the new device, or `None` when the store refuses.
fn place_one<S: Store + ?Sized>(s: &mut S, sheet: SheetId, symbol: &Symbol, at: P, tag: Option<String>, new: &mut Vec<ElementId>) -> Option<Vec<ElementId>> {
    let done = s.apply(&Edit::Place { sheet, symbol: symbol.clone(), at, tag, turn: vec![], splice: Splice::default() }).ok()?;
    new.extend(&done.new);
    Some(done.new)
}

/// Places a cable with one core per point in `cores` (the first, `first`, carries the cable, the others are part
/// symbols `next`) and numbers the cores 1…n from left to right. Returns the objects of the first core. For field
/// feeders and kits.
pub fn place_cable<S: Store + ?Sized>(s: &mut S, sheet: SheetId, cores: &[P], first: &Symbol, next: &Symbol) -> Option<Vec<ElementId>> {
    place_cable_into(s, sheet, cores, first, next, &mut Vec::new())
}

fn place_cable_into<S: Store + ?Sized>(s: &mut S, sheet: SheetId, cores: &[P], first: &Symbol, next: &Symbol, new: &mut Vec<ElementId>) -> Option<Vec<ElementId>> {
    let placed_cores: Vec<Option<Vec<ElementId>>> = cores.iter().enumerate().map(|(n, at)| place_one(s, sheet, if n == 0 { first } else { next }, *at, None, new)).collect();
    let master = placed_cores.first().cloned().flatten()?;
    let m = s.sheet(sheet)?;
    // the cores of the new cable, left to right as placed
    let names: Vec<(ElementId, String)> = placed_cores.iter().flatten().filter_map(|r| placed(&m, r)?.pins.first().map(|p| (p.id, p.name.trim().to_string()))).collect();
    for (n, (pin, name)) in names.into_iter().enumerate() {
        let want = (n + 1).to_string();
        if name != want {
            let _ = s.apply(&Edit::SetPinName { sheet, pin, name: want });
        }
    }
    Some(master)
}

/// The terminals a feeder or kit places: the first of a strip, the following ones, own ones for PE and N.
pub struct Terminals<'a> {
    pub first: &'a Symbol,
    pub next: &'a Symbol,
    pub pe: Option<&'a Symbol>,
    pub n: Option<&'a Symbol>,
}

/// What hangs in one path: wires, devices, a cable (`cores`, first and following core) and terminals with their
/// conductor names.
pub struct Hanging<'a> {
    pub wires: &'a [(P, P)],
    pub devices: &'a [(&'a Symbol, P)],
    pub cores: &'a [P],
    pub cable: Option<(&'a Symbol, &'a Symbol)>,
    pub terms: &'a [(&'a str, P)],
}

/// Draws the feeder after `pl`: wires, device, cable (cores numbered 1…n), finally the terminals on
/// the wires (they continue the sheet's strip, the first starts a section with the
/// sheet's strip tag). `names`: pin name per core, PE and N get their own terminals. `new_strip`: the feeder
/// starts its own strip with terminal 1 (tags by path: one strip per path like `-260X1` in the reference project).
pub fn place<S: Store + ?Sized>(s: &mut S, sheet: SheetId, pl: &Plan, names: &[String], y: &FieldSyms, auto_dots: bool, new_strip: bool) -> Placed {
    let terms: Vec<(&str, P)> = pl.terms.iter().enumerate().map(|(n, at)| (names.get(n).map(|x| x.as_str()).unwrap_or(""), *at)).collect();
    let parts = Hanging { wires: &pl.wires, devices: &[(&y.device, pl.device)], cores: &pl.cores, cable: Some((&y.cab_first, &y.cab_next)), terms: &terms };
    let t = Terminals { first: &y.term_first, next: &y.term_next, pe: y.term_pe.as_ref(), n: y.term_n.as_ref() };
    place_hanging(s, sheet, &parts, &t, auto_dots, new_strip)
}

/// Draws what hangs in one path, in this order: wires, devices, cable, then the terminals onto the wires (one to the
/// left at the same height continues it; the first of a new section carries the sheet's strip tag). `new_strip`: the
/// terminals start their own strip.
pub fn place_hanging<S: Store + ?Sized>(s: &mut S, sheet: SheetId, parts: &Hanging, t: &Terminals, auto_dots: bool, new_strip: bool) -> Placed {
    let mut new = Vec::new();
    // with dots the junctions are set once after the last wire; without, none
    if let Ok(done) = s.apply(&Edit::AddWires { sheet, pieces: parts.wires.to_vec(), stroke: None, junctions: auto_dots }) {
        new.extend(done.new);
    }
    let dev_range = parts.devices.iter().map(|(sym, at)| place_one(s, sheet, sym, *at, None, &mut new)).collect::<Vec<_>>().into_iter().next().flatten();
    let master = match parts.cable {
        Some((first, next)) if !parts.cores.is_empty() => place_cable_into(s, sheet, parts.cores, first, next, &mut new),
        _ => None,
    };
    let mut out = Placed::default();
    for (n, (cond, at)) in parts.terms.iter().enumerate() {
        let (left, strip_tag) = if new_strip { (false, None) } else { s.sheet(sheet).map(|m| crate::wiring::kits::strip_context(&m, *at)).unwrap_or((false, None)) };
        let follow = left || n > 0;
        let (sym, bmk) = if follow {
            let special = match *cond {
                "PE" => t.pe,
                "N" => t.n,
                _ => None,
            };
            (special.unwrap_or(t.next), None)
        } else {
            (t.first, strip_tag)
        };
        if let Some(r) = place_one(s, sheet, sym, *at, bmk, &mut new) {
            if let Some(m) = s.sheet(sheet) {
                if out.strip_tag.is_empty() {
                    out.strip_tag = tag_in(&m, &r);
                }
                out.terminals.push(pin_in(&m, &r));
            }
        }
    }
    if let Some(m) = s.sheet(sheet) {
        // what is still there, in drawing order (placing a terminal on a wire splits it)
        let mut objects: Vec<(usize, ElementId)> = new.iter().filter_map(|id| Some((m.pos_of(*id)?, *id))).collect();
        objects.sort_unstable();
        objects.dedup();
        out.objects = objects.into_iter().map(|x| x.1).collect();
        if let Some(r) = &dev_range {
            out.device_tag = tag_in(&m, r);
        }
        if let Some(r) = &master {
            out.cable_tag = tag_in(&m, r);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pins(v: &[(&str, f64, f64)]) -> Vec<(String, P)> {
        v.iter().map(|(n, x, y)| (n.to_string(), [*x, *y])).collect()
    }

    #[test]
    fn a_motor_feeder_hangs_in_the_bands() {
        // three-phase motor: U1 V1 W1 PE at -20 0 20 40, first pin to lie at x = 320 → device at x = 340
        let p = pins(&[("U1", -20.0, 0.0), ("V1", 0.0, 0.0), ("W1", 20.0, 0.0), ("PE", 40.0, 0.0)]);
        let pl = plan(&p, 340.0, 454.0, &Bands::default()).unwrap();
        assert_eq!(pl.xs, vec![320.0, 340.0, 360.0, 380.0]);
        assert_eq!(pl.terms[0], [320.0, 454.0]);
        assert_eq!(pl.cores[0], [320.0, 414.0]);
        assert_eq!(pl.device, [340.0, 394.0]);
        assert_eq!(pl.wires[3], ([380.0, 474.0], [380.0, 394.0]));
        // two rows are refused
        let two = pins(&[("Y1", 0.0, 0.0), ("Y2", 80.0, 0.0), ("N", 40.0, -40.0)]);
        assert!(plan(&two, 100.0, 400.0, &Bands::default()).unwrap_err().contains("nicht in einer Reihe"));
        assert!(plan(&p[..1], 0.0, 0.0, &Bands::default()).is_err());
    }
}
