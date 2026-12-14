//! Quick insert, the geometry (no screen): supply rails (L1 L2 L3 N PE) and
//! ready-made circuits ("Pakete") such as fuse + terminals + outgoing wires, or a
//! motor feeder.
//!
//! Rails are drawn the way EWF projects do it: one horizontal wire
//! per potential between an interruption point "Verweis <" on the left and
//! "Verweis >" on the right, the potential as connection name. The
//! interruption points are linked to the neighbouring sheets afterwards.
//!
//! A package hangs from the rails: [`kit_geometry`] computes where its wires,
//! devices and terminals go; the editor looks up the library symbols and draws.

use super::feeder::{place_hanging, Hanging, Placed, Terminals};
use crate::geom::P;
use kxmodel::edit::{Store, Symbol};
use kxmodel::SheetId;

pub use super::rails::{
    busy_heights, crossed_by, default_rail_sets, goes_on, is_rail_potential, missing_rails, plan_missing, plan_rails, put_rails, rail_geometry, rails_of, strip_context, BreakSyms, Rail, RailSet,
    RAIL_STEP,
};

/// A ready-made circuit hanging from the rails.
pub struct Kit {
    pub name: &'static str,
    pub tip: &'static str,
    /// conductors through the protective device (rail names)
    pub phases: &'static [&'static str],
    /// protective device: library name, kind, x offset of the insertion point, pin distance top → bottom
    pub protect: (&'static str, &'static str, f64, f64),
    /// conductors straight from the rails to the terminals
    pub extras: &'static [&'static str],
    /// load / outgoing symbol below the terminals: name, kind, x offset
    pub load: (&'static str, &'static str, f64),
    /// the load sits in the field: a cable (one core per conductor) runs from the terminals to it, as in a field feeder
    pub cable: bool,
}

pub const KITS: &[Kit] = &[
    Kit {
        name: "Abgang 1~",
        tip: "Leitungsschutz 1-polig, Klemmen L / N / PE, Abgang",
        phases: &["L1"],
        protect: ("LS 1L", "MGer_F", 0.0, 40.0),
        extras: &["N", "PE"],
        load: ("Abgang (3 Anschlüsse)", "LGer", 0.0),
        cable: false,
    },
    Kit {
        name: "Abgang 3~",
        tip: "Leitungsschutz 3-polig, Klemmen L1 L2 L3 N PE, Abgang",
        phases: &["L1", "L2", "L3"],
        protect: ("LS 3L", "MGer_F", 20.0, 40.0),
        extras: &["N", "PE"],
        load: ("Abgang (5 Anschlüsse)", "LGer", 0.0),
        cable: false,
    },
    Kit {
        name: "Motorabgang 3~",
        tip: "Motorschutzschalter, Klemmen U V W PE, Kabel, Drehstrommotor",
        phases: &["L1", "L2", "L3"],
        protect: ("Motorschutzschalter", "MKon_Q", 20.0, 70.0),
        extras: &["PE"],
        load: ("Drehstrom-Motor 3~", "MGer_M", 20.0),
        cable: true,
    },
    Kit {
        name: "Heizung 3~",
        tip: "Leitungsschutz 3-polig, Klemmen, Kabel, Heizung 3PE",
        phases: &["L1", "L2", "L3"],
        protect: ("LS 3L", "MGer_F", 20.0, 40.0),
        extras: &["PE"],
        load: ("Heizung 3PE", "MGer_E", 20.0),
        cable: true,
    },
];

impl Kit {
    /// Rail set to insert first when the sheet has none: single-phase packages
    /// follow the set last used when that was "L + N + PE".
    pub fn rail_set_for(&self, last_used: u8) -> usize {
        if self.phases.len() == 1 && last_used == 2 {
            2
        } else {
            0
        }
    }
}

/// What a package draws at a given place (without library symbols).
#[derive(Default, Clone, Debug, PartialEq)]
pub struct KitGeometry {
    pub wires: Vec<(P, P)>,
    /// terminals in order (the first one may start a strip): conductor name, point
    pub terms: Vec<(String, P)>,
    /// protective device: library name, kind, insertion point
    pub protect: (&'static str, &'static str, P),
    /// load / outgoing symbol: library name, kind, insertion point
    pub load: (&'static str, &'static str, P),
    /// cable cores between terminals and load, one per conductor from left to right (the first carries the cable)
    pub cores: Vec<P>,
}

/// The symbols a kit places: its protective device and load, the terminals, and the cable cores when the load sits in
/// the field.
#[derive(Clone, Debug)]
pub struct KitSyms {
    pub protect: Symbol,
    pub load: Symbol,
    pub term_first: Symbol,
    pub term_next: Symbol,
    pub term_pe: Option<Symbol>,
    pub term_n: Option<Symbol>,
    pub cable: Option<(Symbol, Symbol)>,
}

/// Draws kit geometry `g` on `sheet`: the wires with dots at the rails, protective device and load, the cable, then the
/// terminals onto the wires (one to the left at the same height continues it; the first of a new section carries the
/// strip tag of the sheet).
pub fn place_kit<S: Store + ?Sized>(s: &mut S, sheet: SheetId, g: &KitGeometry, y: &KitSyms) -> Placed {
    let terms: Vec<(&str, P)> = g.terms.iter().map(|(c, at)| (c.as_str(), *at)).collect();
    let parts = Hanging { wires: &g.wires, devices: &[(&y.protect, g.protect.2), (&y.load, g.load.2)], cores: &g.cores, cable: y.cable.as_ref().map(|(a, b)| (a, b)), terms: &terms };
    let t = Terminals { first: &y.term_first, next: &y.term_next, pe: y.term_pe.as_ref(), n: y.term_n.as_ref() };
    place_hanging(s, sheet, &parts, &t, true, false)
}

/// Geometry of package `k` hanging from `rails`, its first conductor at `x0`.
pub fn kit_geometry(k: usize, rails: &[Rail], x0: f64) -> Result<KitGeometry, String> {
    kit_geometry_on(k, rails, x0, None)
}

/// Like [`kit_geometry`], with the terminals on the sheet's terminal line `line = (k, device below terminals)` when it
/// lies below the protective device (field side at the bottom of the sheet, as in the standard schema); the load
/// hangs that far below the terminals.
pub fn kit_geometry_on(k: usize, rails: &[Rail], x0: f64, line: Option<(f64, f64)>) -> Result<KitGeometry, String> {
    kit_geometry_at(k, rails, x0, line, None)
}

/// Like [`kit_geometry_on`], with the protective device on the height `protect` of the sheet layout (its insertion
/// point) when that lies 40 to 200 pt below the lowest rail of the package; else 60 pt below the rails.
pub fn kit_geometry_at(k: usize, rails: &[Rail], x0: f64, line: Option<(f64, f64)>, protect: Option<f64>) -> Result<KitGeometry, String> {
    let kit = &KITS[k];
    let rail = |name: &str| rails.iter().find(|r| r.name == name).or_else(|| if name == "L1" { rails.iter().find(|r| r.name == "L") } else { None });
    let mut ys = Vec::new();
    for (i, n) in kit.phases.iter().chain(kit.extras.iter()).enumerate() {
        let r = rail(n).ok_or_else(|| format!("{}: auf diesem Blatt fehlt die Schiene {n}.", kit.name))?;
        // the conductor must hang from the rail, not from the air next to it
        let x = x0 + RAIL_STEP * i as f64;
        if x < r.x0 - 0.5 || x > r.x1 + 0.5 {
            return Err(format!("{}: die Schiene {n} reicht nicht bis hierher (sie geht von x {:.0} bis {:.0}).", kit.name, r.x0, r.x1));
        }
        ys.push(r.y);
    }
    let yb = ys.iter().copied().fold(f64::MAX, f64::min);
    let (pname, pkind, pdx, drop) = kit.protect;
    let top = protect.filter(|p| *p <= yb - 40.0 && *p >= yb - 200.0).unwrap_or(yb - 60.0);
    let bottom = top - drop;
    let (yt, yend) = match line {
        Some((kl, dev)) if kl <= bottom - 60.0 => (kl, kl - dev.max(40.0)),
        _ => (bottom - 60.0, bottom - 120.0),
    };
    let np = kit.phases.len();
    let mut g = KitGeometry { protect: (pname, pkind, [x0 + pdx, top]), load: (kit.load.0, kit.load.1, [x0 + kit.load.2, yend]), ..Default::default() };
    for (i, y) in ys.iter().enumerate() {
        let x = x0 + RAIL_STEP * i as f64;
        if i < np {
            g.wires.push(([x, *y], [x, top]));
            g.wires.push(([x, bottom], [x, yend]));
        } else {
            g.wires.push(([x, *y], [x, yend]));
        }
        let name = kit.phases.iter().chain(kit.extras.iter()).nth(i).copied().unwrap_or("");
        g.terms.push((name.to_string(), [x, yt]));
    }
    // the cable in the band of the field feeder (40 below the terminals); if the load is closer, halfway between
    let gap = yt - yend;
    if kit.cable && gap >= 20.0 {
        let cy = if gap >= crate::wiring::feeder::CABLE_DY + 20.0 { yt - crate::wiring::feeder::CABLE_DY } else { yt - (gap / 2.0 / 10.0).round() * 10.0 };
        g.cores = (0..ys.len()).map(|i| [x0 + RAIL_STEP * i as f64, cy]).collect();
    }
    Ok(g)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_set() -> Vec<Rail> {
        plan_rails(&default_rail_sets()[0], (100.0, 900.0, 1000.0))
    }

    #[test]
    fn every_kit_fits_on_the_full_rail_set() {
        for (k, kit) in KITS.iter().enumerate() {
            let g = kit_geometry(k, &full_set(), 200.0).unwrap_or_else(|e| panic!("{}: {e}", kit.name));
            let n = kit.phases.len() + kit.extras.len();
            assert_eq!(g.terms.len(), n, "one terminal per conductor");
            // conductors are 20 pt apart, starting at x0
            for (i, (_, at)) in g.terms.iter().enumerate() {
                assert_eq!(at[0], 200.0 + RAIL_STEP * i as f64);
            }
            // devices hang below the rails, the load below the terminals
            assert!(g.protect.2[1] < 1000.0 - 4.0 * RAIL_STEP);
            assert!(g.load.2[1] < g.terms[0].1[1]);
            // every wire is vertical
            assert!(g.wires.iter().all(|(a, b)| a[0] == b[0] && a[1] != b[1]));
        }
    }

    #[test]
    fn three_phase_kit_has_two_wires_per_phase_and_one_per_extra() {
        let k = KITS.iter().position(|k| k.name == "Abgang 3~").unwrap();
        let g = kit_geometry(k, &full_set(), 200.0).unwrap();
        assert_eq!(g.wires.len(), 3 * 2 + 2);
        // first wire: from rail L1 down to the protective device
        assert_eq!(g.wires[0].0, [200.0, 1000.0]);
        assert_eq!(g.wires[0].1[1], g.protect.2[1]);
    }

    #[test]
    fn kit_only_hangs_from_rails_that_reach_its_place() {
        let mut rails = full_set();
        rails[3].x1 = 200.0; // N ends at x 200
        let k1 = KITS.iter().position(|k| k.name == "Abgang 1~").unwrap();
        let e = kit_geometry(k1, &rails, 600.0).unwrap_err();
        assert!(e.contains("Schiene N"), "{e}");
        assert!(kit_geometry(k1, &rails, 150.0).is_ok());
        assert!(kit_geometry(k1, &full_set(), 950.0).is_err(), "right of the rails");
    }

    #[test]
    fn missing_rail_is_reported_by_name() {
        let only_l = plan_rails(&default_rail_sets()[2], (0.0, 100.0, 500.0)); // L, N, PE
        let k3 = KITS.iter().position(|k| k.name == "Abgang 3~").unwrap();
        let e = kit_geometry(k3, &only_l, 0.0).unwrap_err();
        assert!(e.contains("L2") || e.contains("L1"), "{e}");
        // a single-phase kit takes L for L1
        let k1 = KITS.iter().position(|k| k.name == "Abgang 1~").unwrap();
        assert!(kit_geometry(k1, &only_l, 0.0).is_ok());
    }

    #[test]
    fn single_phase_kits_follow_the_last_used_set() {
        let k1 = KITS.iter().find(|k| k.name == "Abgang 1~").unwrap();
        let k3 = KITS.iter().find(|k| k.name == "Abgang 3~").unwrap();
        assert_eq!(k1.rail_set_for(2), 2);
        assert_eq!(k1.rail_set_for(0), 0);
        assert_eq!(k3.rail_set_for(2), 0);
    }
}
