//! One-click helpers for wiring and tidying a sheet – the plans, without a screen:
//!
//! * **Verbinden (C)**: connects what is selected – a wire with a terminal,
//!   two devices, two wires, or several wires with a row of terminals – with
//!   the shortest wire in the current line mode. [`connect_units`] reads the
//!   selection, [`plan_connections`] pairs the ends, [`connect_path`] routes.
//! * **Geräte ordnen**: see [`plan_arrange_devices`] (in `arrange`).
//! * **Leitungen ordnen** is `Session::tidy_wires` and needs no plan.

use crate::geom::{dist, foot, same, P};
use crate::wiring::linemode::{self, LineMode};
use kxmodel::edit::Appearance;
use kxmodel::{ElementId, Sheet};
use std::collections::{BTreeSet, HashMap};

pub use super::arrange::{plan_arrange_devices, DevicePlan};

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

/// The box a device group fills, as its first part (the begin of the group) covers it.
pub fn group_frame(looks: &HashMap<ElementId, Appearance>, group: ElementId) -> Option<kxmodel::Rect> {
    looks.get(&group).and_then(|a| a.outline)
}

/// The things in the selection that can be connected: device groups and wire runs.
/// `looks` tell how the elements of the sheet are drawn (the frame of a device); `connected` tells whether a
/// connection point already has a wire.
pub fn connect_units(m: &Sheet, looks: &HashMap<ElementId, Appearance>, selection: &BTreeSet<ElementId>, connected: &dyn Fn(P) -> bool) -> Vec<ConnUnit> {
    let sel = selection;
    let mut units = Vec::new();
    let mut done_groups = BTreeSet::new();
    let mut done_lines = BTreeSet::new();
    let all_segs: Vec<[f64; 4]> = m.wires.iter().map(|w| [w.a[0], w.a[1], w.b[0], w.b[1]]).collect();
    let all_pins: Vec<P> = m.devices.iter().chain(&m.locked_devices).flat_map(|d| d.pins.iter().map(|p| p.at)).collect();
    let fabric = kxmodel::follow::Fabric::of(m);
    for &i in sel {
        if let Some(d) = m.device_of(i) {
            if !done_groups.insert(d.id) {
                continue;
            }
            let pins: Vec<P> = d.pins.iter().map(|p| p.at).collect();
            if pins.is_empty() {
                continue;
            }
            let frame = group_frame(looks, d.id).unwrap_or_else(|| {
                let xs = pins.iter().map(|p| p[0]);
                let ys = pins.iter().map(|p| p[1]);
                [xs.clone().fold(f64::MAX, f64::min), ys.clone().fold(f64::MAX, f64::min), xs.fold(f64::MIN, f64::max), ys.fold(f64::MIN, f64::max)]
            });
            let free: Vec<P> = pins.iter().copied().filter(|p| !connected(*p)).collect();
            units.push(ConnUnit::Device { pins, free, frame });
            continue;
        }
        if !m.is_line(i) || done_lines.contains(&i) {
            continue;
        }
        let chain = fabric.chain(i);
        done_lines.extend(chain.iter().copied());
        let segs: Vec<[f64; 4]> = chain.iter().filter_map(|k| m.line_ends(*k)).map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect();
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
}

/// Route the complete selection before writing any segment. Existing rails stay fixed.
pub fn route_selection(sheet: &Sheet, pairs: &[(End, End)], frames: &[[f64; 4]], grid: f64) -> Result<Vec<Vec<P>>, String> {
    let [x, y, width, height] = sheet.header.frame;
    let bounds = (width > 0. && height > 0.).then_some([x, y, x + width, y + height]).or_else(|| sheet.header.page_area());
    let mut frames = frames.to_vec();
    frames.extend(sheet.locked_devices.iter().filter_map(|d| d.frame.or(d.bbox)));
    let mut wires: Vec<_> = sheet.wires.iter().map(|w| (w.a, w.b)).collect();
    let mut anchors: Vec<_> = sheet.devices.iter().chain(&sheet.locked_devices).flat_map(|d| d.pins.iter().map(|p| p.at)).chain(sheet.junctions.iter().map(|j| j.at)).collect();
    anchors.extend(wires.iter().flat_map(|(a, b)| [*a, *b]));
    let mut order: Vec<_> = pairs.iter().enumerate().collect();
    let key = |v: End| (kxmodel::graph::key(v.p), v.vertical);
    order.sort_by_key(|(_, (a, b))| (key(*a), key(*b)));
    let mut result = vec![vec![]; pairs.len()];
    for (i, (a, b)) in order {
        let points: Vec<_> = anchors.iter().copied().filter(|&p| p != a.p && p != b.p).collect();
        let keep = linemode::Keep { wires: &wires, points: &points, bounds };
        let path = linemode::route_clear(a.p, b.p, &frames, &keep, grid).ok_or_else(|| format!("Kein freier Weg für Verbindung {}. Blattgrenzen und belegte Anschlüsse prüfen.", i + 1))?;
        wires.extend(path.windows(2).map(|p| (p[0], p[1])));
        anchors.extend_from_slice(&path);
        result[i] = path;
    }
    Ok(result)
}

#[test]
fn routes_keep_rails_and_are_stable_under_reordering() {
    let mut sheet = Sheet::default();
    sheet.header.frame = [0., 0., 120., 100.];
    let end = |p| End { p, vertical: false };
    let mut pairs = [(end([10., 10.]), end([110., 10.])), (end([10., 70.]), end([110., 70.]))];
    let obstacles = [[40., 0., 60., 20.]];
    let paths = route_selection(&sheet, &pairs, &obstacles, 10.).unwrap();
    assert!(paths[0].len() > 2);
    pairs.reverse();
    let mut reversed = route_selection(&sheet, &pairs, &obstacles, 10.).unwrap();
    reversed.reverse();
    assert_eq!(paths, reversed);
    assert!(route_selection(&sheet, &pairs, &[[40., -10., 60., 110.]], 10.).is_err());
}

#[test]
fn dense_routes_preserve_manual_rails_on_offset_sheets() {
    use kxmodel::{ElementId, SheetKind, Wire};
    for kind in [SheetKind::Electrical, SheetKind::Principle] {
        for rotated in [false, true] {
            let point = |x, y| if rotated { [y, x] } else { [x, y] };
            let end = |x, y| End { p: point(x, y), vertical: rotated };
            let mut sheet = Sheet::default();
            sheet.kind.value = kind;
            sheet.header.frame = [50., 50., 420., 420.];
            sheet.wires.push(Wire { id: ElementId::from_u32(1), a: point(60., 70.), b: point(450., 70.), width: 1. });
            let original = sheet.wires.clone();
            let mut pairs: Vec<_> = (0..16)
                .map(|i| {
                    let h = 100. + 20. * i as f64;
                    (end(80., h), end(440., h))
                })
                .collect();
            let path = route_selection(&sheet, &pairs, &[], 10.).unwrap();
            for (line, (a, b)) in path.iter().zip(&pairs) {
                assert_eq!(*line, [a.p, b.p]);
            }
            pairs.reverse();
            let mut replay = route_selection(&sheet, &pairs, &[], 10.).unwrap();
            replay.reverse();
            assert_eq!(path, replay);
            pairs.push((end(440., 430.), end(471., 430.)));
            assert!(route_selection(&sheet, &pairs, &[], 10.).is_err());
            assert_eq!(sheet.wires, original);
        }
    }
}
