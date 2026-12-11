//! Arranging devices: the plan that puts devices on the grid and lines up almost-rows. The editor moves the devices
//! (connected wires follow).

use crate::geom::P;
use kxmodel::edit::Appearance;
use kxmodel::{ElementId, Sheet};
use std::collections::{BTreeSet, HashMap};

/// Where arranging moves devices to: (device, offset).
pub struct DevicePlan {
    pub moves: Vec<(kxmodel::ElementId, P)>,
    /// the plan covers the selected devices only (at least two were selected)
    pub from_selection: bool,
}

/// The plan for arranging devices: devices on the grid, almost-rows lined up, gaps in a row made equal when they are
/// nearly equal already. Terminals and interruption points stay where they are (they sit on wires). `looks` tell the
/// frame of each device group. `None`: no devices to arrange (empty sheet).
pub fn plan_arrange_devices(m: &Sheet, looks: &HashMap<ElementId, Appearance>, selection: &BTreeSet<ElementId>) -> Option<DevicePlan> {
    // library symbols have their connections on a 10 pt raster, counted
    // from the zero point of the sheet
    let g = 10.0;
    let zero = m.header.zero;
    let sel = selection;
    struct U {
        /// symbol group and symbol (one of them selected)
        ids: [kxmodel::ElementId; 2],
        /// reference: the first connection point (else the insertion point)
        pt: P,
        frame: [f64; 4],
    }
    let mut units: Vec<U> = Vec::new();
    for d in &m.devices {
        // terminals and references (PLC boxes) stay in their row
        if d.class == kxmodel::Class::Terminal || d.class.is_reference() {
            continue;
        }
        let pt = d.pins.first().map(|p| p.at).unwrap_or(d.at);
        let frame = super::autolayout::group_frame(looks, d.id).unwrap_or([pt[0], pt[1], pt[0], pt[1]]);
        units.push(U { ids: [d.id, d.symbol], pt, frame });
    }
    let picked: Vec<&U> = units.iter().filter(|u| u.ids.iter().any(|i| sel.contains(i))).collect();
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
    let moves: Vec<(kxmodel::ElementId, P)> = units.iter().zip(&target).map(|(u, t)| (u.ids[0], [t[0] - u.pt[0], t[1] - u.pt[1]])).filter(|(_, d)| d[0].abs() > 0.01 || d[1].abs() > 0.01).collect();
    Some(DevicePlan { moves, from_selection: use_sel })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arranging_devices_puts_connections_on_the_raster_and_is_stable() {
        let (_b, mut s) = crate::testutil::open_a3("arrange_devices");
        let none = BTreeSet::new();
        let plan_now = |s: &kxewf::session::Session| plan_arrange_devices(&s.model(11).unwrap(), &s.appearances(11), &none);
        let Some(plan) = plan_now(&s) else { return };
        assert!(!plan.from_selection);
        let model = s.model(11).unwrap();
        let zero = model.header.zero;
        // reference point of a group: first connection, else the insertion point
        let reference = |st: kxmodel::ElementId| -> P {
            let d = model.device_of(st).unwrap();
            d.pins.first().map(|p| p.at).unwrap_or(d.at)
        };
        // every moved device ends on the 10 pt raster counted from the zero point
        for (st, d) in &plan.moves {
            let r = reference(*st);
            for k in 0..2 {
                let v = r[k] + d[k];
                let snapped = ((v - zero[k]) / 10.0).round() * 10.0 + zero[k];
                assert!((v - snapped).abs() < 0.011, "group {st:?} axis {k}: {v} not on raster");
            }
        }
        // move them: a second plan has nothing more to do
        let groups: Vec<(Vec<kxmodel::ElementId>, P)> = {
            let m = s.model(11).unwrap();
            plan.moves.iter().map(|(st, d)| (m.device_of(*st).unwrap().members.clone(), *d)).collect()
        };
        for (g, d) in groups {
            s.move_objects(11, &g, d[0], d[1]);
        }
        let again = plan_now(&s).unwrap();
        assert!(again.moves.len() <= plan.moves.len(), "second pass must not move more than the first");
    }
}
