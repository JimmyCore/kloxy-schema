//! Supply rails of a sheet: reading them from the page, where new ones go, which ones are missing, and what
//! they cross. Also the terminal strip context at a point of the sheet.

use crate::geom::{same, P};
use kxewf::doc::Doc;
use kxmodel::breaks;
use kxmodel::edit::{Book, Edit, Schematic, SheetEdit, Splice, Store, Symbol};
use kxmodel::{Field, SheetId};

/// A set of rails: its name and the potentials from top to bottom.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RailSet {
    pub name: String,
    pub potentials: Vec<String>,
}

/// The rail sets of a company that sets none of its own.
pub fn default_rail_sets() -> Vec<RailSet> {
    let set = |name: &str, p: &[&str]| RailSet { name: name.into(), potentials: p.iter().map(|p| p.to_string()).collect() };
    vec![set("3L + N + PE", &["L1", "L2", "L3", "N", "PE"]), set("3L + PE", &["L1", "L2", "L3", "PE"]), set("L + N + PE", &["L", "N", "PE"]), set("24 V DC (L+ / M)", &["L+", "M"])]
}

/// Is `potential` a rail of one of the sets?
pub fn is_rail_potential(sets: &[RailSet], potential: &str) -> bool {
    sets.iter().any(|s| s.potentials.iter().any(|p| p == potential.trim()))
}

pub const RAIL_STEP: f64 = 20.0;

/// A rail on a sheet: potential, height, left and right end.
#[derive(Clone, Debug)]
pub struct Rail {
    pub name: String,
    pub y: f64,
    pub x0: f64,
    pub x1: f64,
}

/// Horizontal lines of a page (wires and thin lines) as x0, y0, x1, y1.
fn horizontal_lines(m: &kxmodel::Sheet) -> Vec<[f64; 4]> {
    let wires = m.wires.iter().map(|w| (w.a, w.b));
    let thin = m.shapes.iter().filter(|s| s.kind == kxmodel::ShapeKind::Line).filter_map(|s| s.ends);
    wires.chain(thin).filter(|(a, b)| (a[1] - b[1]).abs() < 0.01).map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect()
}

/// Rails of a sheet: interruption points with a named connection and the
/// horizontal wire that ends there.
pub fn rails_of(m: &kxmodel::Sheet) -> Vec<Rail> {
    let mut out: Vec<Rail> = Vec::new();
    let lines = horizontal_lines(m);
    // interruption points (and PLC channels, which are references too) with a named connection
    for d in m.devices.iter().filter(|d| d.class.is_reference()) {
        for p in &d.pins {
            let (name, pt) = (p.name.clone(), p.at);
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

/// Where new rails go on sheet `page`: like on the nearest sheet before that has rails,
/// else below the top edge of the drawing frame. Returns (x0, x1, y of the first rail).
pub fn rail_geometry<B: Book + Store + ?Sized>(b: &mut B, page: i64) -> (f64, f64, f64) {
    let h = b.open_sheet(page).and_then(|id| b.sheet(id)).map(|m| m.header.clone());
    let mut nums: Vec<i64> = b.sheets().iter().map(|p| p.number).filter(|n| *n != page).collect();
    nums.sort_by_key(|n| ((*n - page).abs(), *n > page));
    // only rails across the sheet count (short stubs would give tiny rails)
    let wide = h.as_ref().map(|h| h.frame[2]).filter(|w| *w > 200.0).unwrap_or(1400.0) * 0.4;
    for n in nums.into_iter().take(6) {
        let Some(m) = b.open_sheet(n).and_then(|id| b.sheet(id)) else { continue };
        let rails: Vec<Rail> = rails_of(&m).into_iter().filter(|r| r.x1 - r.x0 >= wide).collect();
        if let Some(r) = rails.first() {
            let x0 = rails.iter().map(|r| r.x0).fold(f64::MAX, f64::min);
            let x1 = rails.iter().map(|r| r.x1).fold(f64::MIN, f64::max);
            return (x0, x1, r.y);
        }
    }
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
pub fn plan_rails(set: &RailSet, geometry: (f64, f64, f64)) -> Vec<Rail> {
    let (x0, x1, y0) = geometry;
    set.potentials.iter().enumerate().map(|(i, n)| Rail { name: n.to_string(), y: y0 - RAIL_STEP * i as f64, x0, x1 }).collect()
}

/// Rails of set `set` that are missing on a sheet that already has `have`.
/// They take the length of the rails there and go next to their neighbours in
/// the set (`L2` below `L1`, `PE` below `N` …), on a height that is free:
/// `busy` are the heights of other horizontal wires across the rails.
/// Without rails on the sheet this is [`plan_rails`].
pub fn plan_missing(set: &RailSet, have: &[Rail], geometry: (f64, f64, f64), busy: &[f64]) -> Vec<Rail> {
    let names: Vec<&str> = set.potentials.iter().map(String::as_str).collect();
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
        for n in &names {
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

/// The rails of set `set` that sheet `page` misses, where they go (see [`plan_missing`]).
pub fn missing_rails<S: Schematic + ?Sized>(s: &mut S, page: i64, set: &RailSet) -> Vec<Rail> {
    let Some(m) = s.open_sheet(page).and_then(|id| s.sheet(id)) else { return Vec::new() };
    let have = rails_of(&m);
    let g = rail_geometry(s, page);
    let (x0, x1) = if have.is_empty() { (g.0, g.1) } else { (have.iter().map(|r| r.x0).fold(f64::MAX, f64::min), have.iter().map(|r| r.x1).fold(f64::MIN, f64::max)) };
    plan_missing(set, &have, g, &busy_heights(&m, x0, x1))
}

/// The break point symbols of rails: `<` where a rail comes from the sheet before, `>` where it goes on.
#[derive(Clone, Debug)]
pub struct BreakSyms {
    pub back: Symbol,
    pub onward: Symbol,
}

/// Does a sheet after `page` carry the rail `name` (has it a break point of this potential)? Only then does a rail of
/// `page` go on to the right; otherwise its break point would have no counterpart.
pub fn goes_on<S: Schematic + ?Sized>(s: &S, page: i64, name: &str) -> bool {
    breaks::pages(&s.break_points(), name).iter().any(|(p, _)| *p > page)
}

/// Draws `missing` rails on sheet `page`: the wire of each between a `<` on the left and, where a later sheet carries
/// the rail, a `>` on the right. The nearest earlier sheet with a rail that ended there free gets its `>`. Every new
/// point takes the tag of its counterpart and the name of its rail, then all points are paired again. The caller makes
/// the undo step.
pub fn put_rails<S: Schematic + ?Sized>(s: &mut S, page: i64, missing: &[Rail], y: &BreakSyms) -> Result<(), String> {
    let sheet = s.open_sheet(page).ok_or("Kein Blatt gewählt.")?;
    // ask first: the new points of this sheet would already count otherwise
    let onward: Vec<bool> = missing.iter().map(|r| goes_on(s, page, &r.name)).collect();
    for r in missing {
        extend_earlier(s, page, &r.name, &y.onward);
    }
    for (r, onward) in missing.iter().zip(onward) {
        let _ = s.apply(&Edit::AddWires { sheet, pieces: vec![([r.x0, r.y], [r.x1, r.y])], stroke: None, junctions: false });
        for (sym, x, next) in [(&y.back, r.x0, false), (&y.onward, r.x1, true)] {
            if next && !onward {
                continue;
            }
            put_break(s, (page, sheet), sym, [x, r.y], &r.name, next);
        }
    }
    // pairing reads the whole project; what it cannot read stays unpaired, as before
    let _ = s.apply_sheet(&SheetEdit::LinkBreaks);
    Ok(())
}

/// Places break point `sym` of rail `name` at `at`, with the tag of its counterpart, and names its connection.
pub fn put_break<S: Schematic + ?Sized>(s: &mut S, (page, sheet): (i64, SheetId), sym: &Symbol, at: P, name: &str, onward: bool) {
    let points = s.break_points();
    let tag = breaks::tag_source(&points, page, name, onward).map(|p| p.tag.clone()).filter(|t| !t.is_empty());
    let Ok(done) = s.apply(&Edit::Place { sheet, symbol: sym.clone(), at, tag, turn: vec![], splice: Splice::default() }) else { return };
    // the name of the break point is in its pin (or a text in the symbol)
    let text = s.sheet(sheet).and_then(|m| m.device_of(*done.new.first()?)?.texts.iter().find(|t| t.field == Field::Pin || t.field == Field::Label).map(|t| t.id));
    if let Some(i) = text {
        let _ = crate::ops::set_text(s, page, i, name);
    }
}

/// The nearest sheet before `page` with the rail `name` that does not go on to the right yet (so far it was the last one
/// with this net) gets its `>` where the rail ends free.
fn extend_earlier<S: Schematic + ?Sized>(s: &mut S, page: i64, name: &str, sym: &Symbol) {
    let pts = breaks::pages(&s.break_points(), name);
    let Some(e) = pts.iter().filter(|(p, _)| *p < page).map(|(p, _)| *p).max() else { return };
    if pts.contains(&(e, true)) {
        return;
    }
    let Some(sheet) = s.open_sheet(e) else { return };
    let Some(m) = s.sheet(sheet) else { return };
    let Some(r) = rails_of(&m).into_iter().find(|r| r.name == name) else { return };
    let end = [r.x1, r.y];
    // free: no device connection at the end of the rail
    if m.devices.iter().any(|d| d.pins.iter().any(|p| same(p.at, end))) {
        return;
    }
    put_break(s, (e, sheet), sym, end, name, true);
}

/// Heights of horizontal wires that run along a stretch of `[x0, x1]` (more than a quarter of it).
pub fn busy_heights(m: &kxmodel::Sheet, x0: f64, x1: f64) -> Vec<f64> {
    let need = (x1 - x0).abs() * 0.25;
    horizontal_lines(m).into_iter().filter(|v| v[0].max(v[2]).min(x1) - v[0].min(v[2]).max(x0) > need).map(|v| v[1]).collect()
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
    let (m, x) = kxewf::model::read(doc);
    let mut n = 0;
    // devices (without the references of the rails themselves): their outline with the group frame
    for d in m.devices.iter().filter(|d| !d.class.is_reference()) {
        let bb = [d.bbox, x.device(d.id).and_then(|e| e.bound)].into_iter().flatten().fold(None, union);
        if bb.map(hits).unwrap_or(false) {
            n += 1;
        }
    }
    // free texts and graphics; wires, lines, junctions and the form do not count
    let texts = m.texts.iter().map(|t| [t.at[0], t.at[1], t.at[0], t.at[1]]);
    let shapes = m.shapes.iter().filter(|s| s.kind != kxmodel::ShapeKind::Line).filter_map(|s| s.bbox);
    n += texts.chain(shapes).filter(|b| hits(*b)).count();
    n
}

/// Terminal strip around a new terminal at `at`: is there a terminal to the left on the
/// same height (then the new one continues it), and the strip tag of the sheet
/// (the first terminal of a new section carries it).
pub fn strip_context(m: &kxmodel::Sheet, at: P) -> (bool, Option<String>) {
    let mut left = false;
    let mut tag = None;
    for t in m.of_class(kxmodel::Class::Terminal) {
        if (t.at[1] - at[1]).abs() < 0.5 && t.at[0] < at[0] {
            left = true;
        }
        if tag.is_none() && t.role == kxmodel::Role::Main {
            tag = Some(t.tag()).filter(|x| !x.is_empty());
        }
    }
    (left, tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn full_set() -> Vec<Rail> {
        plan_rails(&default_rail_sets()[0], (100.0, 900.0, 1000.0))
    }

    #[test]
    fn rail_sets_are_lists_of_potentials_from_top_to_bottom() {
        let r = full_set();
        assert_eq!(r.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["L1", "L2", "L3", "N", "PE"]);
        assert_eq!(r[0].y, 1000.0);
        assert_eq!(r[1].y, 1000.0 - RAIL_STEP);
        assert!(r.iter().all(|r| r.x0 == 100.0 && r.x1 == 900.0));
        for set in default_rail_sets() {
            assert_eq!(plan_rails(&set, (0.0, 1.0, 0.0)).len(), set.potentials.len());
        }
        let sets = default_rail_sets();
        assert!(is_rail_potential(&sets, " PE ") && !is_rail_potential(&sets, "24V"));
    }

    #[test]
    fn sample_sheet_rails_and_strips_are_read_without_trouble() {
        let (_b, s) = crate::testutil::open_a3("kits_sheet");
        let doc = s.doc(11).unwrap();
        let rails = rails_of(&kxewf::model::sheet(doc));
        // sorted from top to bottom
        assert!(rails.windows(2).all(|w| w[0].y >= w[1].y));
        assert!(rails.iter().all(|r| r.x0 <= r.x1 && !r.name.is_empty()));
        // a terminal to the left on the same height continues its strip
        if let Some(t) = kxewf::model::sheet(doc).of_class(kxmodel::Class::Terminal).next() {
            let pt = t.at;
            let (left, _) = strip_context(&kxewf::model::sheet(doc), [pt[0] + 100.0, pt[1]]);
            assert!(left, "terminal at {pt:?} is left of a point 100 pt to its right");
            let (left, _) = strip_context(&kxewf::model::sheet(doc), [pt[0] + 100.0, pt[1] + 200.0]);
            let _ = left; // other heights depend on the sheet
        }
    }

    fn rail(n: &str, y: f64) -> Rail {
        Rail { name: n.into(), y, x0: 120.0, x1: 1560.0 }
    }

    #[test]
    fn missing_rails_go_next_to_their_neighbours() {
        // sheet with L1 at the top and N at the bottom (control sheet)
        let have = vec![rail("L1", 1054.0), rail("N", 334.0)];
        let m = plan_missing(&default_rail_sets()[0], &have, (120.0, 200.0, 1054.0), &[]);
        let got: Vec<(&str, f64)> = m.iter().map(|r| (r.name.as_str(), r.y)).collect();
        assert_eq!(got, [("L2", 1034.0), ("L3", 1014.0), ("PE", 314.0)]);
        // the length comes from the rails of the sheet, not from the geometry
        assert!(m.iter().all(|r| r.x0 == 120.0 && r.x1 == 1560.0));
        // an occupied height is skipped
        let m = plan_missing(&default_rail_sets()[0], &have, (0.0, 0.0, 0.0), &[1034.0]);
        assert_eq!((m[0].name.as_str(), m[0].y), ("L2", 1014.0));
        assert_eq!(m[1].y, 994.0);
        // L1 missing above L2
        let m = plan_missing(&default_rail_sets()[0], &[rail("L2", 1034.0)], (0.0, 0.0, 0.0), &[]);
        assert_eq!((m[0].name.as_str(), m[0].y), ("L1", 1054.0));
        // nothing there: the plain set
        assert_eq!(plan_missing(&default_rail_sets()[0], &[], (100.0, 900.0, 1000.0), &[]).len(), 5);
        // L counts as L1
        assert!(plan_missing(&default_rail_sets()[2], &[rail("L1", 1054.0), rail("N", 1034.0), rail("PE", 1014.0)], (0.0, 0.0, 0.0), &[]).is_empty());
        // another set below the rails that are there
        let m = plan_missing(&default_rail_sets()[3], &[rail("L1", 1054.0)], (0.0, 0.0, 0.0), &[]);
        assert_eq!(m.iter().map(|r| r.y).collect::<Vec<_>>(), [1034.0, 1014.0]);
    }

    #[test]
    fn rails_continue_over_junctions_in_the_sample() {
        let (_b, mut s) = crate::testutil::open_sample("kits_junctions");
        s.ensure_loaded(102).unwrap();
        let rails = rails_of(&s.model(102).unwrap());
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
        let (_b, mut s) = crate::testutil::open_sample("kits_geometry");
        let (x0, x1, y) = rail_geometry(&mut s, 11);
        assert!(x0 < x1 && y > 0.0, "{x0} {x1} {y}");
    }
}
