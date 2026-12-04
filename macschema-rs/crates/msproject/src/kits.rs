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

use crate::geom::{same, P};
use msformat::doc::Doc;
use msformat::session::Session;

/// Rail sets: name, potentials from top to bottom.
pub const RAIL_SETS: &[(&str, &[&str])] =
    &[("3L + N + PE", &["L1", "L2", "L3", "N", "PE"]), ("3L + PE", &["L1", "L2", "L3", "PE"]), ("L + N + PE", &["L", "N", "PE"]), ("24 V DC (L+ / M)", &["L+", "M"])];

pub const RAIL_STEP: f64 = 20.0;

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
}

pub const KITS: &[Kit] = &[
    Kit {
        name: "Abgang 1~",
        tip: "Leitungsschutz 1-polig, Klemmen L / N / PE, Abgang",
        phases: &["L1"],
        protect: ("LS 1L", "MGer_F", 0.0, 40.0),
        extras: &["N", "PE"],
        load: ("Abgang (3 Anschlüsse)", "LGer", 0.0),
    },
    Kit {
        name: "Abgang 3~",
        tip: "Leitungsschutz 3-polig, Klemmen L1 L2 L3 N PE, Abgang",
        phases: &["L1", "L2", "L3"],
        protect: ("LS 3L", "MGer_F", 20.0, 40.0),
        extras: &["N", "PE"],
        load: ("Abgang (5 Anschlüsse)", "LGer", 0.0),
    },
    Kit {
        name: "Motorabgang 3~",
        tip: "Motorschutzschalter, Klemmen U V W PE, Drehstrommotor",
        phases: &["L1", "L2", "L3"],
        protect: ("Motorschutzschalter", "MKon_Q", 20.0, 70.0),
        extras: &["PE"],
        load: ("Drehstrom-Motor 3~", "MGer_M", 20.0),
    },
    Kit {
        name: "Heizung 3~",
        tip: "Leitungsschutz 3-polig, Klemmen, Heizung 3PE",
        phases: &["L1", "L2", "L3"],
        protect: ("LS 3L", "MGer_F", 20.0, 40.0),
        extras: &["PE"],
        load: ("Heizung 3PE", "MGer_E", 20.0),
    },
];

/// A rail on a sheet: potential, height, left and right end.
#[derive(Clone, Debug)]
pub struct Rail {
    pub name: String,
    pub y: f64,
    pub x0: f64,
    pub x1: f64,
}

/// Rails of a page: interruption points with a named connection and the
/// horizontal wire that ends there.
pub fn rails_of(doc: &msformat::doc::Doc) -> Vec<Rail> {
    let mut out: Vec<Rail> = Vec::new();
    let lines: Vec<[f64; 4]> =
        doc.objects.iter().filter(|o| o.raw_kind() == "Line").filter_map(|o| o.raw_nums("line")).filter(|v| v.len() >= 4 && (v[1] - v[3]).abs() < 0.01).map(|v| [v[0], v[1], v[2], v[3]]).collect();
    for (a, b) in doc.groups() {
        let is_break = doc.objects[a..=b].iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("kind").map(|k| k.contains("Abb")).unwrap_or(false));
        if !is_break {
            continue;
        }
        for o in &doc.objects[a..=b] {
            if o.raw_kind() != "sAns" {
                continue;
            }
            let name = o.text().unwrap_or_default().trim().to_string();
            let Some(pt) = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]) else { continue };
            if name.is_empty() {
                continue;
            }
            if let Some(l) = lines.iter().find(|l| same([l[0], l[1]], pt) || same([l[2], l[3]], pt)) {
                // the rail goes on over junctions: follow the horizontal pieces at the same height
                let (mut x0, mut x1) = (l[0].min(l[2]), l[0].max(l[2]));
                loop {
                    let mut grown = false;
                    for m in lines.iter().filter(|m| (m[1] - l[1]).abs() < 0.01) {
                        let (a, b) = (m[0].min(m[2]), m[0].max(m[2]));
                        if a <= x1 + 0.01 && b >= x0 - 0.01 && (a < x0 - 0.01 || b > x1 + 0.01) {
                            x0 = x0.min(a);
                            x1 = x1.max(b);
                            grown = true;
                        }
                    }
                    if !grown {
                        break;
                    }
                }
                match out.iter_mut().find(|r| r.name == name) {
                    Some(r) if (r.y - l[1]).abs() < 0.01 => {
                        r.x0 = r.x0.min(x0);
                        r.x1 = r.x1.max(x1);
                    }
                    Some(_) => {}
                    None => out.push(Rail { name, y: l[1], x0, x1 }),
                }
            }
        }
    }
    out.sort_by(|a, b| b.y.total_cmp(&a.y));
    out
}

/// Where new rails go: like on the nearest sheet before that has rails,
/// else below the top edge of the drawing frame. Returns (x0, x1, y of the first rail).
pub fn rail_geometry(s: &mut Session, page: i64) -> (f64, f64, f64) {
    let mut nums: Vec<i64> = s.page_list().iter().map(|p| p.0).filter(|n| *n != page).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
    for n in nums.into_iter().take(6) {
        if s.ensure_loaded(n).is_err() {
            continue;
        }
        // only rails across the sheet count (short stubs would give tiny rails)
        let wide = s.doc(page).map(|d| d.header().frame[2]).filter(|w| *w > 200.0).unwrap_or(1400.0) * 0.4;
        let rails: Vec<Rail> = s.doc(n).map(rails_of).unwrap_or_default().into_iter().filter(|r| r.x1 - r.x0 >= wide).collect();
        if let Some(r) = rails.first() {
            let x0 = rails.iter().map(|r| r.x0).fold(f64::MAX, f64::min);
            let x1 = rails.iter().map(|r| r.x1).fold(f64::MIN, f64::max);
            return (x0, x1, r.y);
        }
    }
    let h = s.doc(page).map(|d| d.header());
    match h {
        Some(h) if h.frame[2] > 200.0 => {
            let f = h.frame;
            let top = f[1] + f[3];
            (f[0] + 80.0, f[0] + f[2] - 80.0, top - 94.0)
        }
        _ => (120.0, 1560.0, 1054.0),
    }
}

/// Rails of set `set` as they would be inserted at `geometry` = (x0, x1, y0).
pub fn plan_rails(set: usize, geometry: (f64, f64, f64)) -> Vec<Rail> {
    let (x0, x1, y0) = geometry;
    RAIL_SETS[set].1.iter().enumerate().map(|(i, n)| Rail { name: n.to_string(), y: y0 - RAIL_STEP * i as f64, x0, x1 }).collect()
}

/// Rails of set `set` that are missing on a sheet that already has `have`.
/// They take the length of the rails there and go next to their neighbours in
/// the set (`L2` below `L1`, `PE` below `N` …), on a height that is free:
/// `busy` are the heights of other horizontal wires across the rails.
/// Without rails on the sheet this is [`plan_rails`].
pub fn plan_missing(set: usize, have: &[Rail], geometry: (f64, f64, f64), busy: &[f64]) -> Vec<Rail> {
    let names = RAIL_SETS[set].1;
    if have.is_empty() {
        return plan_rails(set, geometry);
    }
    let x0 = have.iter().map(|r| r.x0).fold(f64::MAX, f64::min);
    let x1 = have.iter().map(|r| r.x1).fold(f64::MIN, f64::max);
    let mut taken: Vec<f64> = have.iter().map(|r| r.y).chain(busy.iter().copied()).collect();
    let free = |y: f64, taken: &[f64]| !taken.iter().any(|t| (t - y).abs() < RAIL_STEP / 2.0);
    let find = |n: &str| have.iter().find(|r| r.name == n || (n == "L1" && r.name == "L") || (n == "L" && r.name == "L1"));
    let mut out = Vec::new();
    let Some(first) = names.iter().position(|n| find(n).is_some()) else {
        // none of this set on the sheet: below the lowest rail there
        let low = have.iter().map(|r| r.y).fold(f64::MAX, f64::min);
        let mut y = low;
        for n in names {
            y -= RAIL_STEP;
            while !free(y, &taken) {
                y -= RAIL_STEP;
            }
            taken.push(y);
            out.push(Rail { name: n.to_string(), y, x0, x1 });
        }
        return out;
    };
    // rails above the first one that exists go upwards from it
    let mut y = find(names[first]).map(|r| r.y).unwrap_or(geometry.2);
    for n in names[..first].iter().rev() {
        y += RAIL_STEP;
        while !free(y, &taken) {
            y += RAIL_STEP;
        }
        taken.push(y);
        out.push(Rail { name: n.to_string(), y, x0, x1 });
    }
    // the others below their predecessor
    let mut y = find(names[first]).map(|r| r.y).unwrap_or(geometry.2);
    for n in &names[first..] {
        if let Some(r) = find(n) {
            y = r.y;
            continue;
        }
        y -= RAIL_STEP;
        while !free(y, &taken) {
            y -= RAIL_STEP;
        }
        taken.push(y);
        out.push(Rail { name: n.to_string(), y, x0, x1 });
    }
    out.sort_by(|a, b| b.y.total_cmp(&a.y));
    out
}

/// Heights of horizontal wires that run along a stretch of `[x0, x1]` (more than a quarter of it).
pub fn busy_heights(doc: &Doc, x0: f64, x1: f64) -> Vec<f64> {
    let need = (x1 - x0).abs() * 0.25;
    doc.objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line"))
        .filter(|v| v.len() >= 4 && (v[1] - v[3]).abs() < 0.01)
        .filter(|v| v[0].max(v[2]).min(x1) - v[0].min(v[2]).max(x0) > need)
        .map(|v| v[1])
        .collect()
}

/// Devices, texts and shapes that the rails run through (wires and the
/// interruption points of the rails themselves do not count).
pub fn crossed_by(doc: &Doc, rails: &[Rail]) -> usize {
    let hits = |b: [f64; 4]| rails.iter().any(|r| b[1] - 2.0 < r.y && b[3] + 2.0 > r.y && b[0] < r.x1 && b[2] > r.x0);
    let union = |a: Option<[f64; 4]>, b: [f64; 4]| {
        Some(match a {
            None => b,
            Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
        })
    };
    let mut n = 0;
    let mut grouped = vec![false; doc.objects.len()];
    for (a, b) in doc.groups() {
        for g in grouped.iter_mut().take(b + 1).skip(a) {
            *g = true;
        }
        let objs = &doc.objects[a..=b];
        if objs.iter().any(|o| o.raw_kind() == "Symb" && o.raw_get("kind").map(|k| k.contains("Abb")).unwrap_or(false)) {
            continue;
        }
        let bb = objs.iter().filter(|o| o.raw_kind() != "Line").filter_map(|o| o.bbox()).fold(None, union);
        if bb.map(hits).unwrap_or(false) {
            n += 1;
        }
    }
    for (i, o) in doc.objects.iter().enumerate() {
        // wires, dots and the locked objects of the form (frame, title block) do not count
        let k = o.raw_kind();
        if grouped[i] || matches!(k.as_str(), "Line" | "Dot") || k.starts_with("Feld") || k.ends_with("_lck") {
            continue;
        }
        if o.bbox().map(hits).unwrap_or(false) {
            n += 1;
        }
    }
    n
}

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
    Ok(g)
}

/// Terminal strip around a new terminal at `at`: is there a terminal to the left on the
/// same height (then the new one continues it), and the strip tag of the sheet
/// (the first terminal of a new section carries it).
pub fn strip_context(d: &Doc, at: P) -> (bool, Option<String>) {
    let mut left = false;
    let mut tag = None;
    for (a, b) in d.groups() {
        let Some(sy) = d.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb") else { continue };
        let kind = sy.raw_get("kind").unwrap_or_default();
        if !kind.trim().ends_with("Kle_X") {
            continue;
        }
        if let Some(pt) = sy.raw_nums("pt").filter(|v| v.len() >= 2) {
            if (pt[1] - at[1]).abs() < 0.5 && pt[0] < at[0] {
                left = true;
            }
        }
        if tag.is_none() && kind.trim().starts_with('M') {
            tag = d.objects[a..=b].iter().find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()).map(|t| t.trim().to_string()).filter(|t| !t.is_empty());
        }
    }
    (left, tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_set() -> Vec<Rail> {
        plan_rails(0, (100.0, 900.0, 1000.0))
    }

    #[test]
    fn rail_sets_are_lists_of_potentials_from_top_to_bottom() {
        let r = full_set();
        assert_eq!(r.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["L1", "L2", "L3", "N", "PE"]);
        assert_eq!(r[0].y, 1000.0);
        assert_eq!(r[1].y, 1000.0 - RAIL_STEP);
        assert!(r.iter().all(|r| r.x0 == 100.0 && r.x1 == 900.0));
        for (_, pots) in RAIL_SETS {
            assert_eq!(plan_rails(RAIL_SETS.iter().position(|s| s.1 == *pots).unwrap(), (0.0, 1.0, 0.0)).len(), pots.len());
        }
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
        let only_l = plan_rails(2, (0.0, 100.0, 500.0)); // L, N, PE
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

    #[test]
    fn sample_sheet_rails_and_strips_are_read_without_trouble() {
        let Some((_b, s)) = crate::testutil::open("kits_sheet") else { return };
        let doc = s.doc(11).unwrap();
        let rails = rails_of(doc);
        // sorted from top to bottom
        assert!(rails.windows(2).all(|w| w[0].y >= w[1].y));
        assert!(rails.iter().all(|r| r.x0 <= r.x1 && !r.name.is_empty()));
        // a terminal to the left on the same height continues its strip
        for (a, b) in doc.groups() {
            let Some(sy) = doc.objects[a..=b].iter().find(|o| o.raw_kind() == "Symb") else { continue };
            if !sy.raw_get("kind").unwrap_or_default().trim().ends_with("Kle_X") {
                continue;
            }
            let Some(pt) = sy.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
            let (left, _) = strip_context(doc, [pt[0] + 100.0, pt[1]]);
            assert!(left, "terminal at {pt:?} is left of a point 100 pt to its right");
            let (left, _) = strip_context(doc, [pt[0] + 100.0, pt[1] + 200.0]);
            let _ = left; // other heights depend on the sheet
            return;
        }
    }

    fn rail(n: &str, y: f64) -> Rail {
        Rail { name: n.into(), y, x0: 120.0, x1: 1560.0 }
    }

    #[test]
    fn missing_rails_go_next_to_their_neighbours() {
        // sheet with L1 at the top and N at the bottom (control sheet)
        let have = vec![rail("L1", 1054.0), rail("N", 334.0)];
        let m = plan_missing(0, &have, (120.0, 200.0, 1054.0), &[]);
        let got: Vec<(&str, f64)> = m.iter().map(|r| (r.name.as_str(), r.y)).collect();
        assert_eq!(got, [("L2", 1034.0), ("L3", 1014.0), ("PE", 314.0)]);
        // the length comes from the rails of the sheet, not from the geometry
        assert!(m.iter().all(|r| r.x0 == 120.0 && r.x1 == 1560.0));
        // an occupied height is skipped
        let m = plan_missing(0, &have, (0.0, 0.0, 0.0), &[1034.0]);
        assert_eq!((m[0].name.as_str(), m[0].y), ("L2", 1014.0));
        assert_eq!(m[1].y, 994.0);
        // L1 missing above L2
        let m = plan_missing(0, &[rail("L2", 1034.0)], (0.0, 0.0, 0.0), &[]);
        assert_eq!((m[0].name.as_str(), m[0].y), ("L1", 1054.0));
        // nothing there: the plain set
        assert_eq!(plan_missing(0, &[], (100.0, 900.0, 1000.0), &[]).len(), 5);
        // L counts as L1
        assert!(plan_missing(2, &[rail("L1", 1054.0), rail("N", 1034.0), rail("PE", 1014.0)], (0.0, 0.0, 0.0), &[]).is_empty());
        // another set below the rails that are there
        let m = plan_missing(3, &[rail("L1", 1054.0)], (0.0, 0.0, 0.0), &[]);
        assert_eq!(m.iter().map(|r| r.y).collect::<Vec<_>>(), [1034.0, 1014.0]);
    }

    #[test]
    fn rails_continue_over_junctions_in_the_sample() {
        let Some((_b, mut s)) = crate::testutil::open("kits_junctions") else { return };
        s.ensure_loaded(12).unwrap();
        let rails = rails_of(s.doc(12).unwrap());
        assert!(!rails.is_empty());
        // EWF splits the rail at every junction: still one rail across the sheet
        // (N on this sheet really is a short piece that bends down)
        let l1 = rails.iter().find(|r| r.name == "L1").unwrap();
        assert!(l1.x1 - l1.x0 > 1000.0, "L1 only {}..{}", l1.x0, l1.x1);
        // and the next sheet takes that length for new rails
        let (x0, x1, _) = rail_geometry(&mut s, 13);
        assert!(x1 - x0 > 1000.0, "{x0}..{x1}");
    }

    #[test]
    fn rail_geometry_falls_back_to_the_drawing_frame() {
        let Some((_b, mut s)) = crate::testutil::open("kits_geometry") else { return };
        let (x0, x1, y) = rail_geometry(&mut s, 11);
        assert!(x0 < x1 && y > 0.0, "{x0} {x1} {y}");
    }
}
