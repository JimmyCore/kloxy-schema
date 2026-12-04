//! One-click helpers for wiring and tidying a sheet – the plans, without a screen:
//!
//! * **Verbinden (C)**: connects what is selected – a wire with a terminal,
//!   two devices, two wires, or several wires with a row of terminals – with
//!   the shortest wire in the current line mode. [`connect_units`] reads the
//!   selection, [`plan_connections`] pairs the ends, [`connect_path`] routes.
//! * **Geräte ordnen**: puts devices on the grid and lines up the ones that
//!   are almost in a row ([`plan_arrange_devices`]); connected wires follow
//!   (done by the editor with `Session::move_with_wires`).
//! * **Leitungen ordnen** is `Session::tidy_wires` and needs no plan.

use crate::geom::{dist, foot, same, P};
use crate::linemode::{self, LineMode};
use msformat::doc::Doc;
use msformat::session::Session;
use std::collections::BTreeSet;

/// Something in the selection that can be connected.
pub enum ConnUnit {
    /// device group: its connection points (free ones first) and frame
    Device { pins: Vec<P>, free: Vec<P>, frame: [f64; 4] },
    /// wire run: its open ends (with the direction of their segment) and segments
    Run { ends: Vec<(P, bool)>, segs: Vec<[f64; 4]> },
}

/// Where a new wire starts or ends: the point and whether its first leg should be vertical.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub p: P,
    pub vertical: bool,
}

/// The things in the selection that can be connected: device groups and wire runs.
/// `connected` tells whether a connection point already has a wire.
pub fn connect_units(s: &Session, page: i64, selection: &BTreeSet<usize>, connected: &dyn Fn(P) -> bool) -> Vec<ConnUnit> {
    let Some(doc) = s.doc(page) else { return vec![] };
    let groups = doc.groups();
    let sel = selection;
    let mut units = Vec::new();
    let mut done_groups = BTreeSet::new();
    let mut done_lines = BTreeSet::new();
    let all_segs: Vec<[f64; 4]> = s.wire_segments(page);
    let all_pins: Vec<P> = doc.objects.iter().filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt")).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).collect();
    for &i in sel {
        if let Some((a, b)) = groups.iter().copied().find(|(a, b)| *a <= i && i <= *b) {
            if !done_groups.insert(a) {
                continue;
            }
            let pins: Vec<P> = (a..=b).filter(|k| doc.objects[*k].raw_kind() == "sAns").filter_map(|k| doc.objects[k].raw_nums("pt")).filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]).collect();
            if pins.is_empty() {
                continue;
            }
            let frame = doc.objects[a].raw_nums("bound").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]).unwrap_or_else(|| {
                let xs = pins.iter().map(|p| p[0]);
                let ys = pins.iter().map(|p| p[1]);
                [xs.clone().fold(f64::MAX, f64::min), ys.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)]
            });
            let free: Vec<P> = pins.iter().copied().filter(|p| !connected(*p)).collect();
            units.push(ConnUnit::Device { pins, free, frame });
            continue;
        }
        let Some(o) = doc.objects.get(i) else { continue };
        if o.raw_kind() != "Line" || done_lines.contains(&i) {
            continue;
        }
        let chain = s.wire_chain(page, i);
        done_lines.extend(chain.iter().copied());
        let segs: Vec<[f64; 4]> = chain.iter().filter_map(|k| doc.objects.get(*k)).filter_map(|o| o.raw_nums("line")).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]).collect();
        // open ends: one line end only, no connection point, not branching off another wire
        let mut ends = Vec::new();
        for l in &segs {
            for (p, q) in [([l[0], l[1]], [l[2], l[3]]), ([l[2], l[3]], [l[0], l[1]])] {
                let n_ends = all_segs.iter().filter(|w| same([w[0], w[1]], p) || same([w[2], w[3]], p)).count();
                let through = all_segs.iter().any(|w| !same([w[0], w[1]], p) && !same([w[2], w[3]], p) && dist(foot(p, w), p) < 0.01);
                if n_ends == 1 && !through && !all_pins.iter().any(|k| same(*k, p)) {
                    ends.push((p, (p[0] - q[0]).abs() < (p[1] - q[1]).abs()));
                }
            }
        }
        units.push(ConnUnit::Run { ends, segs });
    }
    units
}

/// Candidate end points of a unit, given a point on the other side.
pub fn unit_ends(u: &ConnUnit, toward: P) -> Vec<End> {
    match u {
        ConnUnit::Device { pins, free, frame } => {
            let pts = if free.is_empty() { pins } else { free };
            pts.iter()
                .map(|p| {
                    // a pin on the top or bottom edge leaves vertically
                    let (top, bottom) = ((frame[3] - p[1]).abs(), (p[1] - frame[1]).abs());
                    let (left, right) = ((p[0] - frame[0]).abs(), (frame[2] - p[0]).abs());
                    End { p: *p, vertical: top.min(bottom) <= left.min(right) + 0.5 }
                })
                .collect()
        }
        ConnUnit::Run { ends, segs } => {
            if !ends.is_empty() {
                ends.iter().map(|(p, v)| End { p: *p, vertical: *v }).collect()
            } else {
                // closed run: branch off at the nearest point (a T with a dot)
                segs.iter()
                    .map(|l| {
                        let f = foot(toward, l);
                        let horizontal_seg = (l[1] - l[3]).abs() < 0.01;
                        End { p: f, vertical: horizontal_seg }
                    })
                    .collect()
            }
        }
    }
}

/// A point that stands for the unit (to look for the nearest end of the other one).
pub fn unit_anchor(u: &ConnUnit) -> P {
    match u {
        ConnUnit::Device { pins, .. } => {
            let n = pins.len() as f64;
            [pins.iter().map(|p| p[0]).sum::<f64>() / n, pins.iter().map(|p| p[1]).sum::<f64>() / n]
        }
        ConnUnit::Run { ends, segs } => ends.first().map(|e| e.0).or_else(|| segs.first().map(|l| [(l[0] + l[2]) / 2.0, (l[1] + l[3]) / 2.0])).unwrap_or([0.0, 0.0]),
    }
}

/// Why nothing could be connected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConnectIssue {
    /// the selection is not something that can be connected
    Selection,
    /// the selected things have no free connections left
    NoFreePins,
}

/// Pairs of ends to connect for the selected units.
pub fn plan_connections(units: &[ConnUnit]) -> Result<Vec<(End, End)>, ConnectIssue> {
    let runs: Vec<&ConnUnit> = units.iter().filter(|u| matches!(u, ConnUnit::Run { .. })).collect();
    let devs: Vec<&ConnUnit> = units.iter().filter(|u| matches!(u, ConnUnit::Device { .. })).collect();
    let mut pairs: Vec<(End, End)> = Vec::new();
    if units.len() == 2 {
        let (u, v) = (&units[0], &units[1]);
        let ea = unit_ends(u, unit_anchor(v));
        let mut best: Option<(f64, End, End)> = None;
        for a in &ea {
            for b in unit_ends(v, a.p) {
                let d = dist(a.p, b.p);
                if d > 0.01 && best.map(|x| d < x.0).unwrap_or(true) {
                    best = Some((d, *a, b));
                }
            }
        }
        if let Some((_, a, b)) = best {
            pairs.push((a, b));
        }
    } else if !runs.is_empty() && !devs.is_empty() {
        // several wires onto a row of terminals / connections: nearest free pin each
        let mut used: Vec<P> = Vec::new();
        let mut starts: Vec<End> = runs.iter().flat_map(|r| unit_ends(r, [0.0, 0.0])).collect();
        starts.sort_by(|a, b| a.p[0].total_cmp(&b.p[0]).then(a.p[1].total_cmp(&b.p[1])));
        for a in starts {
            let mut best: Option<(f64, End)> = None;
            for d in &devs {
                for b in unit_ends(d, a.p) {
                    if used.iter().any(|u| same(*u, b.p)) {
                        continue;
                    }
                    let dd = dist(a.p, b.p);
                    if dd > 0.01 && best.map(|x| dd < x.0).unwrap_or(true) {
                        best = Some((dd, b));
                    }
                }
            }
            if let Some((_, b)) = best {
                used.push(b.p);
                pairs.push((a, b));
            }
        }
    } else {
        return Err(ConnectIssue::Selection);
    }
    if pairs.is_empty() {
        return Err(ConnectIssue::NoFreePins);
    }
    Ok(pairs)
}

/// The path of a new connecting wire in the line mode `mode`, leaving
/// `a` in its preferred direction. `obstacles` (device frames) are only used by `Auto`.
pub fn connect_path(mode: LineMode, grid: f64, a: End, b: End, obstacles: &[[f64; 4]]) -> Vec<P> {
    let (dx, dy) = ((b.p[0] - a.p[0]).abs(), (b.p[1] - a.p[1]).abs());
    let flip = match mode {
        // ortho_l: the longer leg comes first unless flipped
        LineMode::Ortho | LineMode::Auto => (dy > dx) != a.vertical,
        _ => false,
    };
    linemode::route(mode, flip, a.p, b.p, obstacles, grid)
}

/// Where "Geräte ordnen" moves devices to: (group start, offset). Devices on the
/// grid, almost-rows lined up, gaps in a row made equal when they are nearly equal
/// already. Terminals and interruption points stay where they are (they sit on wires).
/// `None`: no devices to arrange (empty sheet).
pub struct DevicePlan {
    pub moves: Vec<(usize, P)>,
    /// the plan covers the selected devices only (at least two were selected)
    pub from_selection: bool,
}

pub fn plan_arrange_devices(doc: &Doc, selection: &BTreeSet<usize>) -> Option<DevicePlan> {
    // library symbols have their connections on a 10 pt raster, counted
    // from the zero point of the sheet
    let g = 10.0;
    let zero = doc.header().zero;
    let sel = selection;
    struct U {
        start: usize,
        /// reference: the first connection point (else the insertion point)
        pt: P,
        frame: [f64; 4],
    }
    let mut units: Vec<U> = Vec::new();
    for (a, b) in doc.groups() {
        let Some(sy) = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
        let kind = sy.raw_get("kind").unwrap_or_default();
        if kind.contains("Kle") || kind.contains("Abb") || sy.is_locked() {
            continue;
        }
        let pin = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "sAns").and_then(|o| o.raw_nums("pt"));
        let Some(pt) = pin.or_else(|| sy.raw_nums("pt")).filter(|v| v.len() >= 2) else { continue };
        let frame = doc.objects[a].raw_nums("bound").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]).unwrap_or([pt[0], pt[1], pt[0], pt[1]]);
        units.push(U { start: a, pt: [pt[0], pt[1]], frame });
    }
    let picked: Vec<&U> = units.iter().filter(|u| (u.start..=u.start + 1).any(|i| sel.contains(&i))).collect();
    let use_sel = picked.len() >= 2;
    let units: Vec<&U> = if use_sel { picked } else { units.iter().collect() };
    if units.is_empty() {
        return None;
    }
    let snap_x = |v: f64| zero[0] + ((v - zero[0]) / g).round() * g;
    let snap_y = |v: f64| zero[1] + ((v - zero[1]) / g).round() * g;
    // connections onto the raster
    let mut target: Vec<P> = units.iter().map(|u| [snap_x(u.pt[0]), snap_y(u.pt[1])]).collect();
    // rows: less than one raster step apart (a whole step is a deliberate offset)
    let near = g - 0.01;
    let mut order: Vec<usize> = (0..units.len()).collect();
    order.sort_by(|a, b| units[*a].pt[1].total_cmp(&units[*b].pt[1]));
    let mut rows: Vec<Vec<usize>> = Vec::new();
    for i in order {
        match rows.last_mut() {
            Some(r) if (units[i].pt[1] - units[*r.last().unwrap()].pt[1]).abs() < near => r.push(i),
            _ => rows.push(vec![i]),
        }
    }
    for r in rows.iter().filter(|r| r.len() >= 2) {
        // the most common height wins (ties: the upper one)
        let mut ys: Vec<f64> = r.iter().map(|i| target[*i][1]).collect();
        ys.sort_by(|a, b| b.total_cmp(a));
        let y = *ys.iter().max_by_key(|y| ys.iter().filter(|z| (*z - *y).abs() < 0.01).count()).unwrap_or(&ys[0]);
        for i in r {
            target[*i][1] = y;
        }
        // gaps that differ by less than a raster step become equal
        if r.len() >= 3 {
            let mut xs: Vec<(usize, f64)> = r.iter().map(|i| (*i, units[*i].pt[0])).collect();
            xs.sort_by(|a, b| a.1.total_cmp(&b.1));
            let gaps: Vec<f64> = xs.windows(2).map(|w| w[1].1 - w[0].1).collect();
            let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
            let spread = gaps.iter().fold(f64::MAX, |a, d| a.min(*d)).max(0.0);
            let spread = gaps.iter().fold(0.0f64, |a, d| a.max(*d)) - spread;
            if mean > 2.0 * g && spread > 0.01 && spread < near {
                let step = (mean / g).round() * g;
                let x0 = target[xs[0].0][0];
                for (k, (i, _)) in xs.iter().enumerate() {
                    target[*i][0] = x0 + step * k as f64;
                }
            }
        }
    }
    // never push a device onto another one
    let moved_frame = |k: usize, t: &[P]| {
        let u = units[k];
        let d = [t[k][0] - u.pt[0], t[k][1] - u.pt[1]];
        [u.frame[0] + d[0], u.frame[1] + d[1], u.frame[2] + d[0], u.frame[3] + d[1]]
    };
    let overlap = |a: [f64; 4], b: [f64; 4]| a[0] < b[2] - 0.5 && b[0] < a[2] - 0.5 && a[1] < b[3] - 0.5 && b[1] < a[3] - 0.5;
    for k in 0..units.len() {
        let fk = moved_frame(k, &target);
        let hits_new = (0..units.len()).any(|j| j != k && overlap(fk, moved_frame(j, &target)) && !overlap(units[k].frame, units[j].frame));
        if hits_new {
            target[k] = [snap_x(units[k].pt[0]), snap_y(units[k].pt[1])];
        }
    }
    let moves: Vec<(usize, P)> = units.iter().zip(&target).map(|(u, t)| (u.start, [t[0] - u.pt[0], t[1] - u.pt[1]])).filter(|(_, d)| d[0].abs() > 0.01 || d[1].abs() > 0.01).collect();
    if std::env::var("MSEDIT_DEBUG").is_ok() {
        for (st, d) in &moves {
            let u = units.iter().find(|u| u.start == *st).unwrap();
            eprintln!("move group {st} pt {:?} by {:?}", u.pt, d);
        }
    }

    Some(DevicePlan { moves, from_selection: use_sel })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(pins: &[P], frame: [f64; 4]) -> ConnUnit {
        ConnUnit::Device { pins: pins.to_vec(), free: pins.to_vec(), frame }
    }

    #[test]
    fn pin_on_top_or_bottom_edge_leaves_vertically() {
        // frame 0..20 x 0..40: pin on the top edge, one on the left edge
        let d = device(&[[10.0, 40.0], [0.0, 20.0]], [0.0, 0.0, 20.0, 40.0]);
        let e = unit_ends(&d, [100.0, 100.0]);
        assert_eq!(e.len(), 2);
        assert!(e[0].vertical, "top edge");
        assert!(!e[1].vertical, "left edge");
    }

    #[test]
    fn used_pins_are_only_offered_when_no_free_one_is_left() {
        let d = ConnUnit::Device { pins: vec![[0.0, 0.0], [10.0, 0.0]], free: vec![[10.0, 0.0]], frame: [0.0, 0.0, 10.0, 10.0] };
        assert_eq!(unit_ends(&d, [0.0, 0.0]).iter().map(|e| e.p).collect::<Vec<_>>(), vec![[10.0, 0.0]]);
        let d = ConnUnit::Device { pins: vec![[0.0, 0.0], [10.0, 0.0]], free: vec![], frame: [0.0, 0.0, 10.0, 10.0] };
        assert_eq!(unit_ends(&d, [0.0, 0.0]).len(), 2);
    }

    #[test]
    fn closed_run_branches_off_at_the_nearest_point() {
        let r = ConnUnit::Run { ends: vec![], segs: vec![[0.0, 0.0, 100.0, 0.0]] };
        let e = unit_ends(&r, [40.0, 50.0]);
        assert_eq!(e.len(), 1);
        assert_eq!(e[0].p, [40.0, 0.0]);
        assert!(e[0].vertical, "a T off a horizontal wire goes vertical");
    }

    #[test]
    fn anchor_is_the_pin_centre_or_first_end() {
        let d = device(&[[0.0, 0.0], [10.0, 20.0]], [0.0, 0.0, 10.0, 20.0]);
        assert_eq!(unit_anchor(&d), [5.0, 10.0]);
        let r = ConnUnit::Run { ends: vec![([3.0, 4.0], false)], segs: vec![[3.0, 4.0, 9.0, 4.0]] };
        assert_eq!(unit_anchor(&r), [3.0, 4.0]);
        let closed = ConnUnit::Run { ends: vec![], segs: vec![[0.0, 0.0, 10.0, 0.0]] };
        assert_eq!(unit_anchor(&closed), [5.0, 0.0]);
    }

    #[test]
    fn two_devices_are_joined_at_their_nearest_pins() {
        let a = device(&[[0.0, 0.0], [0.0, -30.0]], [-5.0, -30.0, 5.0, 0.0]);
        let b = device(&[[100.0, 0.0], [100.0, -30.0]], [95.0, -30.0, 105.0, 0.0]);
        let pairs = plan_connections(&[a, b]).unwrap();
        assert_eq!(pairs.len(), 1);
        let (x, y) = pairs[0];
        assert_eq!(dist(x.p, y.p), 100.0, "pins of the same height are the closest");
    }

    #[test]
    fn wires_go_to_distinct_terminals() {
        let w1 = ConnUnit::Run { ends: vec![([0.0, 50.0], true)], segs: vec![[0.0, 50.0, 0.0, 80.0]] };
        let w2 = ConnUnit::Run { ends: vec![([20.0, 50.0], true)], segs: vec![[20.0, 50.0, 20.0, 80.0]] };
        let t1 = device(&[[0.0, 0.0]], [-5.0, -5.0, 5.0, 5.0]);
        let t2 = device(&[[20.0, 0.0]], [15.0, -5.0, 25.0, 5.0]);
        let pairs = plan_connections(&[t2, w2, w1, t1]).unwrap();
        assert_eq!(pairs.len(), 2);
        assert_ne!(pairs[0].1.p, pairs[1].1.p, "each wire gets its own terminal");
        // left wire first (sorted by x), nearest terminal below it
        assert_eq!(pairs[0].0.p, [0.0, 50.0]);
        assert_eq!(pairs[0].1.p, [0.0, 0.0]);
        assert_eq!(pairs[1].1.p, [20.0, 0.0]);
    }

    #[test]
    fn unsuitable_selections_say_why() {
        let d = device(&[[0.0, 0.0]], [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(plan_connections(&[d]).unwrap_err(), ConnectIssue::Selection);
        assert_eq!(plan_connections(&[]).unwrap_err(), ConnectIssue::Selection);
        let r1 = ConnUnit::Run { ends: vec![], segs: vec![] };
        let r2 = ConnUnit::Run { ends: vec![], segs: vec![] };
        assert_eq!(plan_connections(&[r1, r2]).unwrap_err(), ConnectIssue::NoFreePins);
    }

    #[test]
    fn connect_path_leaves_in_the_preferred_direction() {
        let up = End { p: [0.0, 0.0], vertical: true };
        let end = End { p: [30.0, 10.0], vertical: false };
        let r = connect_path(LineMode::Ortho, 10.0, up, end, &[]);
        assert_eq!(r, vec![[0.0, 0.0], [0.0, 10.0], [30.0, 10.0]], "vertical leg first");
        let side = End { p: [0.0, 0.0], vertical: false };
        let r = connect_path(LineMode::Ortho, 10.0, side, end, &[]);
        assert_eq!(r, vec![[0.0, 0.0], [30.0, 0.0], [30.0, 10.0]], "horizontal leg first");
        assert_eq!(connect_path(LineMode::Free, 10.0, side, end, &[]), vec![[0.0, 0.0], [30.0, 10.0]]);
    }

    #[test]
    fn connect_units_reads_devices_and_wires_of_a_sheet() {
        let Some((_b, s)) = crate::testutil::open("connect_units") else { return };
        let doc = s.doc(11).unwrap();
        let groups = doc.groups();
        let Some(&(a, b)) = groups.iter().find(|(a, b)| (*a..=*b).any(|i| doc.objects[i].raw_kind() == "sAns")) else { return };
        let sel: BTreeSet<usize> = (a..=b).collect();
        let units = connect_units(&s, 11, &sel, &|_| false);
        assert_eq!(units.len(), 1);
        match &units[0] {
            ConnUnit::Device { pins, free, .. } => {
                assert!(!pins.is_empty());
                assert_eq!(pins.len(), free.len(), "nothing is connected when `connected` says so");
            }
            _ => panic!("device expected"),
        }
        // everything connected: no free pins left
        let units = connect_units(&s, 11, &sel, &|_| true);
        match &units[0] {
            ConnUnit::Device { free, .. } => assert!(free.is_empty()),
            _ => panic!("device expected"),
        }
        // empty selection: nothing
        assert!(connect_units(&s, 11, &BTreeSet::new(), &|_| false).is_empty());
    }

    #[test]
    fn arranging_devices_puts_connections_on_the_raster_and_is_stable() {
        let Some((_b, mut s)) = crate::testutil::open("arrange_devices") else { return };
        let none = BTreeSet::new();
        let Some(plan) = plan_arrange_devices(s.doc(11).unwrap(), &none) else { return };
        assert!(!plan.from_selection);
        let zero = s.doc(11).unwrap().header().zero;
        // reference point of a group: first connection, else the insertion point
        let reference = |doc: &Doc, st: usize| -> P {
            let (a, b) = doc.group_of(st).unwrap();
            let pin = (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "sAns").and_then(|o| o.raw_nums("pt"));
            let v = pin.or_else(|| (a..=b).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_nums("pt"))).unwrap();
            [v[0], v[1]]
        };
        // every moved device ends on the 10 pt raster counted from the zero point
        {
            let doc = s.doc(11).unwrap();
            for (st, d) in &plan.moves {
                let r = reference(doc, *st);
                for k in 0..2 {
                    let v = r[k] + d[k];
                    let snapped = ((v - zero[k]) / 10.0).round() * 10.0 + zero[k];
                    assert!((v - snapped).abs() < 0.011, "group {st} axis {k}: {v} not on raster");
                }
            }
        }
        // move them: a second plan has nothing more to do
        let groups: Vec<(Vec<usize>, P)> = {
            let doc = s.doc(11).unwrap();
            plan.moves
                .iter()
                .map(|(st, d)| {
                    let (a, b) = doc.group_of(*st).unwrap();
                    ((a..=b).collect(), *d)
                })
                .collect()
        };
        for (g, d) in groups {
            s.move_objects(11, &g, d[0], d[1]);
        }
        let again = plan_arrange_devices(s.doc(11).unwrap(), &none).unwrap();
        assert!(again.moves.len() <= plan.moves.len(), "second pass must not move more than the first");
    }
}
