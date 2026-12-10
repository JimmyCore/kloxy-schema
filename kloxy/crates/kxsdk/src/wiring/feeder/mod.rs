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
use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::session::Session;
use serde::{Deserialize, Serialize};

mod bands;
mod fielddev;

pub use bands::{above_terminal_line, check_bands, default_line, layout_of, page_layout, snap_line, terminal_rows, AboveLine, BandFinding};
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

/// The device just placed (objects `r`) from the sheet model.
fn placed(doc: &Doc, r: &[kxmodel::ElementId]) -> Option<kxmodel::Placement> {
    let m = kxewf::model::sheet(doc);
    m.devices.iter().find(|d| r.first() == Some(&d.id)).cloned()
}

fn tag_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).map(|d| d.tag()).unwrap_or_default()
}

fn pin_in(doc: &Doc, r: &[kxmodel::ElementId]) -> String {
    placed(doc, r).and_then(|d| d.pins.first().map(|p| p.name.clone())).unwrap_or_default()
}

/// Places a cable with one core per point in `cores` (the first, `first`, carries the cable, the others are part
/// symbols `next`) and numbers the cores 1…n. Returns the objects of the first core. For field feeders and kits.
pub fn place_cable(s: &mut Session, page: i64, cores: &[P], first: &SymbolFile, next: &SymbolFile) -> Option<Vec<kxmodel::ElementId>> {
    let mut master = None;
    for (n, at) in cores.iter().enumerate() {
        let r = crate::ops::place(s, page, if n == 0 { first } else { next }, *at, None).ok();
        if n == 0 {
            master = r;
        }
    }
    let ken = master.clone().and_then(|r| {
        let d = s.doc(page)?;
        let sym_id = placed(d, &r)?.placement?;
        s.devices().placement(sym_id)?.device
    });
    if let Some(k) = ken {
        let _ = s.number_terminals("Kab_W", Some(k), 1, false, "");
    }
    master
}

/// Draws the feeder after `pl`: wires, device, cable (cores numbered 1…n), finally the terminals on
/// the wires (they continue the sheet's strip, the first starts a section with the
/// sheet's strip tag). `names`: pin name per core, PE and N get their own terminals. `new_strip`: the feeder
/// starts its own strip with terminal 1 (tags by path: one strip per path like `-260X1` in the reference project).
pub fn place(s: &mut Session, page: i64, pl: &Plan, names: &[String], y: &FieldSyms, auto_dots: bool, new_strip: bool) -> Placed {
    let from = s.next_id(page);
    // with dots the junctions are set once after the last wire; without, none
    crate::ops::add_wires(s, page, &pl.wires, None, auto_dots);
    let dev_range = crate::ops::place(s, page, y.device, pl.device, None).ok();
    let master = place_cable(s, page, &pl.cores, y.cab_first, y.cab_next);
    let mut out = Placed::default();
    for (n, at) in pl.terms.iter().enumerate() {
        let (left, strip_tag) = if new_strip { (false, None) } else { s.doc(page).map(|d| crate::wiring::kits::strip_context(d, *at)).unwrap_or((false, None)) };
        let follow = left || n > 0;
        let cond = names.get(n).map(|x| x.as_str()).unwrap_or("");
        let (sym, bmk) = if follow {
            let special = match cond {
                "PE" => y.term_pe,
                "N" => y.term_n,
                _ => None,
            };
            (special.unwrap_or(y.term_next), None)
        } else {
            (y.term_first, strip_tag)
        };
        if let Ok(r) = crate::ops::place(s, page, sym, *at, bmk.as_deref()) {
            if let Some(d) = s.doc(page) {
                if out.strip_tag.is_empty() {
                    out.strip_tag = tag_in(d, &r);
                }
                out.terminals.push(pin_in(d, &r));
            }
        }
    }
    out.objects = s.added_since(page, from);
    if let Some(d) = s.doc(page) {
        if let Some(r) = &dev_range {
            out.device_tag = tag_in(d, r);
        }
        if let Some(r) = &master {
            out.cable_tag = tag_in(d, r);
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
