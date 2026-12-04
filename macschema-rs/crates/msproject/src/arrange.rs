//! Several objects at once: align and distribute evenly (the plans).
//!
//! Units are whole devices (all parts of a device group move together) and
//! single objects; wires are left out when devices or texts are selected,
//! they follow the devices (connected wire ends are pulled along).

use crate::geom::prim_bbox;
use msformat::doc::Doc;
use msformat::draw::Item;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Align {
    Left,
    Right,
    Top,
    Bottom,
    CenterH,
    CenterV,
}

/// Offsets (dx, dy) that align the boxes (x0, y0, x1, y1).
pub fn align_plan(boxes: &[[f64; 4]], a: Align) -> Vec<(f64, f64)> {
    let x0 = boxes.iter().map(|b| b[0]).fold(f64::MAX, f64::min);
    let x1 = boxes.iter().map(|b| b[2]).fold(f64::MIN, f64::max);
    let y0 = boxes.iter().map(|b| b[1]).fold(f64::MAX, f64::min);
    let y1 = boxes.iter().map(|b| b[3]).fold(f64::MIN, f64::max);
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    boxes
        .iter()
        .map(|b| match a {
            Align::Left => (x0 - b[0], 0.0),
            Align::Right => (x1 - b[2], 0.0),
            Align::Top => (0.0, y1 - b[3]),
            Align::Bottom => (0.0, y0 - b[1]),
            Align::CenterH => (cx - (b[0] + b[2]) / 2.0, 0.0),
            Align::CenterV => (0.0, cy - (b[1] + b[3]) / 2.0),
        })
        .collect()
}

/// Offsets for equal gaps; the outer boxes stay (order of `boxes` is kept in the result).
pub fn distribute_plan(boxes: &[[f64; 4]], horizontal: bool) -> Vec<(f64, f64)> {
    let (lo, hi) = if horizontal { (0, 2) } else { (1, 3) };
    let mut order: Vec<usize> = (0..boxes.len()).collect();
    order.sort_by(|a, b| boxes[*a][lo].total_cmp(&boxes[*b][lo]));
    let total: f64 = boxes.iter().map(|b| b[hi] - b[lo]).sum();
    let span = boxes[*order.last().unwrap_or(&0)][hi] - boxes[order[0]][lo];
    let gap = (span - total) / (boxes.len() as f64 - 1.0);
    let mut out = vec![(0.0, 0.0); boxes.len()];
    let mut pos = boxes[order[0]][lo];
    for i in order {
        let d = pos - boxes[i][lo];
        pos += (boxes[i][hi] - boxes[i][lo]) + gap;
        out[i] = if horizontal { (d, 0.0) } else { (0.0, d) };
    }
    out
}

/// One thing that is moved as a whole: all objects of a device group, or a single object.
pub struct Unit {
    pub ids: Vec<usize>,
    pub b: [f64; 4],
}

/// Selected devices / objects with their bounding boxes.
pub fn arrange_units(doc: &Doc, items: &[Item], selection: &BTreeSet<usize>) -> Vec<Unit> {
    let groups = doc.groups();
    let sel = selection;
    let only_wires = sel.iter().all(|i| matches!(doc.objects.get(*i).map(|o| o.kind()).as_deref(), Some("Line") | Some("Point")));
    // unit key: group start, or the object itself
    let mut boxes: BTreeMap<usize, (Vec<usize>, [f64; 4])> = BTreeMap::new();
    for it in items.iter() {
        let Some(o) = it.obj else { continue };
        if !sel.contains(&o) {
            continue;
        }
        let kind = doc.objects[o].kind();
        if !only_wires && matches!(kind.as_str(), "Line" | "Point") && doc.group_of(o).is_none() {
            continue;
        }
        let key = groups.iter().find(|(s, e)| *s <= o && o <= *e).map(|g| g.0).unwrap_or(o);
        let b = prim_bbox(&it.prim);
        if !(b[0].is_finite() && b[2].is_finite()) || b[0] > b[2] {
            continue;
        }
        let e = boxes.entry(key).or_insert_with(|| (Vec::new(), b));
        e.1 = [e.1[0].min(b[0]), e.1[1].min(b[1]), e.1[2].max(b[2]), e.1[3].max(b[3])];
    }
    for (key, e) in boxes.iter_mut() {
        e.0 = match groups.iter().find(|g| g.0 == *key) {
            Some((s, en)) => (*s..=*en).collect(),
            None => vec![*key],
        };
    }
    boxes.into_values().map(|(ids, b)| Unit { ids, b }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aligning() {
        let b = [[10.0, 0.0, 30.0, 20.0], [50.0, 40.0, 60.0, 50.0], [100.0, 10.0, 130.0, 30.0]];
        assert_eq!(align_plan(&b, Align::Left), vec![(0.0, 0.0), (-40.0, 0.0), (-90.0, 0.0)]);
        assert_eq!(align_plan(&b, Align::Right), vec![(100.0, 0.0), (70.0, 0.0), (0.0, 0.0)]);
        assert_eq!(align_plan(&b, Align::Top), vec![(0.0, 30.0), (0.0, 0.0), (0.0, 20.0)]);
        assert_eq!(align_plan(&b, Align::Bottom), vec![(0.0, 0.0), (0.0, -40.0), (0.0, -10.0)]);
        // centre line of the whole selection: x 10..130 -> 70
        let c = align_plan(&b, Align::CenterH);
        assert_eq!(c[0], (50.0, 0.0), "centre 20 -> 70");
        assert_eq!(c[1], (15.0, 0.0));
        assert_eq!(c[2], (-45.0, 0.0));
    }

    #[test]
    fn distributing() {
        // widths 20, 10, 30 between x 10 and 130: gaps (120 - 60) / 2 = 30
        let b = [[10.0, 0.0, 30.0, 20.0], [50.0, 0.0, 60.0, 20.0], [100.0, 0.0, 130.0, 20.0]];
        let d = distribute_plan(&b, true);
        assert_eq!(d[0], (0.0, 0.0));
        assert_eq!(d[1], (10.0, 0.0), "second box starts at 60 = 30 + gap 30");
        assert_eq!(d[2], (0.0, 0.0), "last box: 60 + 10 + 30 = 100, stays");
        // unordered input keeps its order in the result
        let b2 = [b[2], b[0], b[1]];
        let d2 = distribute_plan(&b2, true);
        assert_eq!(d2, vec![d[2], d[0], d[1]]);
        let v = distribute_plan(&[[0.0, 0.0, 10.0, 10.0], [0.0, 12.0, 10.0, 22.0], [0.0, 60.0, 10.0, 70.0]], false);
        assert_eq!(v[1], (0.0, 18.0), "starts at 0 + 10 + gap 20 = 30, was at 12");
    }

    #[test]
    fn plans_for_one_box_do_not_move_anything() {
        let b = [[10.0, 0.0, 30.0, 20.0]];
        assert_eq!(align_plan(&b, Align::CenterV), vec![(0.0, 0.0)]);
        assert_eq!(align_plan(&b, Align::Left), vec![(0.0, 0.0)]);
    }

    #[test]
    fn center_v_moves_to_the_common_middle() {
        let b = [[0.0, 0.0, 10.0, 10.0], [0.0, 40.0, 10.0, 50.0]];
        // overall y 0..50 -> middle 25; box centres 5 and 45
        assert_eq!(align_plan(&b, Align::CenterV), vec![(0.0, 20.0), (0.0, -20.0)]);
    }

    #[test]
    fn units_follow_device_groups_and_skip_loose_wires() {
        let Some((_b, s)) = crate::testutil::open("arrange_units") else { return };
        let doc = s.doc(11).unwrap();
        let items = msformat::draw::doc_items(doc, &s.logos());
        let groups = doc.groups();
        let Some(&(a, b)) = groups.first() else { return };
        let lines: Vec<usize> = doc.objects.iter().enumerate().filter(|(i, o)| o.kind() == "Line" && doc.group_of(*i).is_none()).map(|(i, _)| i).take(2).collect();
        // device selected: one unit with the whole group, loose wires are not units
        let mut sel: BTreeSet<usize> = (a..=b).collect();
        sel.extend(lines.iter().copied());
        let units = arrange_units(doc, &items, &sel);
        assert_eq!(units.len(), 1, "only the device");
        assert_eq!(units[0].ids, (a..=b).collect::<Vec<_>>());
        assert!(units[0].b[0] <= units[0].b[2] && units[0].b[1] <= units[0].b[3]);
        // only wires selected: each wire is its own unit
        if lines.len() == 2 {
            let sel: BTreeSet<usize> = lines.iter().copied().collect();
            let units = arrange_units(doc, &items, &sel);
            assert_eq!(units.len(), 2);
            assert!(units.iter().all(|u| u.ids.len() == 1));
        }
        // nothing selected, nothing to arrange
        assert!(arrange_units(doc, &items, &BTreeSet::new()).is_empty());
    }
}

