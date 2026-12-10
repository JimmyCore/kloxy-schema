//! Break points of a wire that goes on on another sheet: which ones belong together, and which tag a new one takes so
//! that it finds its counterpart. One rule for every store; each store reads its points and writes the links.

use crate::{DeviceId, Family, PlacementId, Role};

/// A break point as the pairing sees it.
#[derive(Clone, Debug, PartialEq)]
pub struct BreakPoint {
    pub id: PlacementId,
    /// points to the right (`>`, the wire goes on on a later sheet); else to the left (`<`)
    pub onward: bool,
    /// sheet number
    pub page: i64,
    /// the potential, the name of its connection (`L1`, `N`, `+24V`)
    pub potential: String,
    /// the device whose tag it carries: two points of one potential pair when it is the same
    pub device: Option<DeviceId>,
    /// the tag of that device, empty when none
    pub tag: String,
}

/// The links of one break point: its counterpart on another sheet, and the one of the other direction on the same
/// sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BreakLinks {
    pub id: PlacementId,
    pub across: Option<PlacementId>,
    pub here: Option<PlacementId>,
}

/// The direction of a break point from the family of its symbol: `Some(true)` to the right, `Some(false)` to the left;
/// `None` for anything else (PLC channels are references too, but no break points).
pub fn direction(family: &Family, role: Role) -> Option<bool> {
    if !matches!(role, Role::Linked | Role::LinkedPart) {
        return None;
    }
    match family.as_str().trim().to_ascii_lowercase().as_str() {
        "abb_nxt" => Some(true),
        "abb_prv" => Some(false),
        _ => None,
    }
}

/// Pairs the points: a `>` takes the `<` of the same potential and tag on the nearest later sheet that has one (both
/// ways), and a `<` of the same potential and tag on its own sheet. A point without counterpart gets none. In the
/// order of `points`.
pub fn pair(points: &[BreakPoint]) -> Vec<BreakLinks> {
    let mut across: std::collections::HashMap<PlacementId, PlacementId> = Default::default();
    let mut here: std::collections::HashMap<PlacementId, PlacementId> = Default::default();
    let fits = |a: &BreakPoint, b: &BreakPoint| !b.onward && b.potential == a.potential && b.device == a.device;
    for a in points.iter().filter(|a| a.onward) {
        if let Some(b) = points.iter().filter(|b| fits(a, b) && b.page > a.page).min_by_key(|b| (b.page, b.id)) {
            across.insert(a.id, b.id);
            across.insert(b.id, a.id);
        }
        if let Some(b) = points.iter().find(|b| fits(a, b) && b.page == a.page) {
            here.insert(a.id, b.id);
            here.insert(b.id, a.id);
        }
    }
    points.iter().map(|p| BreakLinks { id: p.id, across: across.get(&p.id).copied(), here: here.get(&p.id).copied() }).collect()
}

/// The point whose tag a new point of `potential` on sheet `page` takes, so that it pairs: for a `>` the `<` on the
/// nearest later sheet, for a `<` the `>` on the nearest sheet before; else the nearest point of that potential, else
/// any point on the sheet. Only points of a device lend their tag.
pub fn tag_source<'a>(points: &'a [BreakPoint], page: i64, potential: &str, onward: bool) -> Option<&'a BreakPoint> {
    let potential = potential.trim();
    let points: Vec<&BreakPoint> = points.iter().filter(|p| p.device.is_some()).collect();
    let points = points.into_iter();
    let same = |p: &&BreakPoint| p.potential == potential;
    let counterpart = if onward {
        points.clone().filter(same).filter(|p| !p.onward && p.page > page).min_by_key(|p| p.page)
    } else {
        points.clone().filter(same).filter(|p| p.onward && p.page < page).max_by_key(|p| p.page)
    };
    counterpart.or_else(|| points.clone().filter(same).min_by_key(|p| (p.page - page).abs())).or_else(|| points.clone().find(|p| p.page == page))
}

/// The sheets with a point of `potential`, and whether it points to the right; ordered by sheet.
pub fn pages(points: &[BreakPoint], potential: &str) -> Vec<(i64, bool)> {
    let potential = potential.trim();
    let mut out: Vec<(i64, bool)> = points.iter().filter(|p| p.potential == potential).map(|p| (p.page, p.onward)).collect();
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pt(id: i64, onward: bool, page: i64, potential: &str, tag: &str) -> BreakPoint {
        let device = (!tag.is_empty()).then(|| DeviceId::from_i64(tag.bytes().map(i64::from).sum()));
        BreakPoint { id: PlacementId::from_i64(id), onward, page, potential: potential.into(), device, tag: tag.into() }
    }

    fn links(l: &[BreakLinks], id: i64) -> (Option<i64>, Option<i64>) {
        let x = l.iter().find(|x| x.id.as_i64() == id).unwrap();
        (x.across.map(|p| p.as_i64()), x.here.map(|p| p.as_i64()))
    }

    #[test]
    fn a_point_to_the_right_pairs_with_the_nearest_later_one_of_its_potential_and_tag() {
        let p = [pt(1, true, 10, "L1", "a"), pt(2, false, 12, "L1", "a"), pt(3, false, 11, "L1", "a"), pt(4, false, 11, "L1", "b"), pt(5, false, 9, "L1", "a"), pt(6, true, 11, "L1", "a")];
        let l = pair(&p);
        assert_eq!(links(&l, 1), (Some(3), None), "the nearest later sheet, not an earlier one, not another tag");
        // 6 on sheet 11 goes on to 12 and has the `<` of its own sheet next to it
        assert_eq!(links(&l, 6), (Some(2), Some(3)));
        assert_eq!(links(&l, 3), (Some(1), Some(6)));
        assert_eq!(links(&l, 4), (None, None));
        assert_eq!(links(&l, 5), (None, None));
    }

    #[test]
    fn a_new_point_takes_the_tag_of_its_counterpart() {
        let p = [pt(1, true, 10, "L1", "a"), pt(2, false, 14, "L1", "b"), pt(3, false, 12, "L1", "c"), pt(4, true, 20, "N", "d")];
        assert_eq!(tag_source(&p, 11, "L1", true).map(|p| p.tag.as_str()), Some("c"), "the `<` on the nearest later sheet");
        assert_eq!(tag_source(&p, 11, "L1", false).map(|p| p.tag.as_str()), Some("a"), "the `>` before");
        assert_eq!(tag_source(&p, 30, "L1", true).map(|p| p.tag.as_str()), Some("b"), "else the nearest of the potential");
        assert_eq!(tag_source(&p, 20, "PE", true).map(|p| p.tag.as_str()), Some("d"), "else any on the sheet");
        assert_eq!(tag_source(&p, 21, "PE", true), None);
        // a point without a device lends no tag
        assert_eq!(tag_source(&[pt(9, false, 12, "L1", "")], 11, "L1", true), None);
        assert_eq!(pages(&p, "L1"), [(10, true), (12, false), (14, false)]);
    }

    #[test]
    fn only_linked_symbols_of_the_break_families_are_break_points() {
        assert_eq!(direction(&Family::new("Abb_nxt"), Role::LinkedPart), Some(true));
        assert_eq!(direction(&Family::new("Abb_prv"), Role::Linked), Some(false));
        assert_eq!(direction(&Family::new("Abb_inp"), Role::Linked), None);
        assert_eq!(direction(&Family::new("Abb_nxt"), Role::Main), None);
    }
}
