//! Treffertest und Fang. Dieselben Regeln wie in msedit (`sheet::canvas::hit`), aber ohne Oberfläche.

use kxmodel::draw::{Item, Prim};
use kxmodel::ElementId;
use kxmodel::P;
use kxsdk::api::geom::prim_bbox;

fn seg_dist(p: P, a: P, b: P) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    let t = if l2 <= 1e-12 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0) };
    let (x, y) = (a[0] + t * dx, a[1] + t * dy);
    ((p[0] - x).powi(2) + (p[1] - y).powi(2)).sqrt()
}

/// Grösste Seite einer ungefüllten geschlossenen Form, deren Inneres noch trifft (Blatteinheiten): Spulen, Klemmen- und
/// Gerätekästchen ja, Kästen und SPS-Rahmen um andere Geräte nicht (in ihnen beginnt der Aufziehrahmen).
const SMALL_SHAPE: f64 = 60.0;

/// Abstand eines Punkts zu einem Grundelement (0 in Texten, gefüllten Flächen und kleinen geschlossenen Formen).
pub fn prim_dist(prim: &Prim, p: P) -> f64 {
    match prim {
        Prim::Path { pts, closed, fill, .. } => {
            if pts.len() == 1 {
                return ((p[0] - pts[0][0]).powi(2) + (p[1] - pts[0][1]).powi(2)).sqrt();
            }
            let mut d = f64::MAX;
            for w in pts.windows(2) {
                d = d.min(seg_dist(p, w[0], w[1]));
            }
            let last = pts[pts.len() - 1];
            let ring = *closed || (pts.len() > 3 && (last[0] - pts[0][0]).abs() < 1e-6 && (last[1] - pts[0][1]).abs() < 1e-6);
            if ring && pts.len() > 2 {
                d = d.min(seg_dist(p, last, pts[0]));
                let b = prim_bbox(prim);
                let small = (b[2] - b[0]).max(b[3] - b[1]) <= SMALL_SHAPE;
                if (fill.is_some() || small) && p[0] >= b[0] && p[0] <= b[2] && p[1] >= b[1] && p[1] <= b[3] {
                    return 0.0;
                }
            }
            d
        }
        _ => {
            let b = prim_bbox(prim);
            let dx = (b[0] - p[0]).max(0.0).max(p[0] - b[2]);
            let dy = (b[1] - p[1]).max(0.0).max(p[1] - b[3]);
            (dx * dx + dy * dy).sqrt()
        }
    }
}

/// Rahmen eines Geräts oder einer Gruppe: (Kennung des Geräts, Rahmen `[x1, y1, x2, y2]`).
pub(crate) type GroupBox = (Option<ElementId>, [f64; 4]);

/// Oberstes wählbares Objekt unter `p` innerhalb `tol` (Blatteinheiten).
pub fn hit(items: &[Item], p: P, tol: f64, allowed: impl Fn(ElementId) -> bool) -> Option<ElementId> {
    best_hit(items.iter().rev(), p, tol, allowed)
}

/// Wie [`hit`], prüft aber nur die Grundelemente, die das Raster `grid` (aus [`item_grid`]) nahe `p` nennt: dasselbe
/// Ergebnis, ohne alle Grundelemente des Blatts anzusehen.
pub fn hit_near(items: &[Item], grid: &kxmodel::Grid, p: P, tol: f64, allowed: impl Fn(ElementId) -> bool) -> Option<ElementId> {
    best_hit(near(items, grid, p, tol).rev(), p, tol, allowed)
}

/// Die Grundelemente, die das Raster im Umkreis `reach` um `p` nennt, in Zeichenreihenfolge.
pub fn near<'a>(items: &'a [Item], grid: &kxmodel::Grid, p: P, reach: f64) -> impl DoubleEndedIterator<Item = &'a Item> {
    grid.near(p, reach).into_iter().filter_map(move |i| items.get(i as usize))
}

/// Kantenlänge der Eimer des Trefferrasters (Blatteinheiten).
const HIT_CELL: f64 = 40.0;

/// Raster der Zeichenliste für Treffer und Nähe: je Grundelement mit Objekt sein Umriss, die Nummer ist der Platz in
/// `items` (Zeichenreihenfolge). Grafik ohne Objekt (Formular) bleibt draussen, sie ist nie wählbar.
pub fn item_grid(items: &[Item]) -> kxmodel::Grid {
    kxmodel::Grid::from_rects(
        HIT_CELL,
        items.iter().map(|it| {
            let b = prim_bbox(&it.prim);
            if it.obj.is_some() && b[0] <= b[2] && b[1] <= b[3] {
                b
            } else {
                [f64::NAN; 4]
            }
        }),
    )
}

fn best_hit<'a>(items: impl Iterator<Item = &'a Item>, p: P, tol: f64, allowed: impl Fn(ElementId) -> bool) -> Option<ElementId> {
    let mut best: Option<(f64, ElementId)> = None;
    for it in items {
        let Some(o) = it.obj else { continue };
        if !allowed(o) {
            continue;
        }
        let d = prim_dist(&it.prim, p);
        if d <= tol && best.map(|b| d < b.0 - 1e-9).unwrap_or(true) {
            best = Some((d, o));
            if d == 0.0 {
                break;
            }
        }
    }
    best.map(|b| b.1)
}

/// Objekte, deren Umriss das Rechteck berührt (Aufziehrahmen). Mit `inside` müssen sie ganz darin liegen.
pub fn in_rect(items: &[Item], r: [f64; 4], inside: bool, allowed: impl Fn(ElementId) -> bool) -> Vec<ElementId> {
    let mut hit_box: std::collections::BTreeMap<ElementId, [f64; 4]> = Default::default();
    for it in items {
        let Some(o) = it.obj else { continue };
        if !allowed(o) {
            continue;
        }
        let b = prim_bbox(&it.prim);
        if !(b[0].is_finite() && b[2].is_finite()) || b[0] > b[2] {
            continue;
        }
        let e = hit_box.entry(o).or_insert(b);
        *e = [e[0].min(b[0]), e[1].min(b[1]), e[2].max(b[2]), e[3].max(b[3])];
    }
    let (x0, y0, x1, y1) = (r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3]));
    hit_box.into_iter().filter(|(_, b)| if inside { b[0] >= x0 && b[2] <= x1 && b[1] >= y0 && b[3] <= y1 } else { b[2] >= x0 && b[0] <= x1 && b[3] >= y0 && b[1] <= y1 }).map(|(o, _)| o).collect()
}

/// Punkt aufs Raster (relativ zum Nullpunkt des Blatts, wie EWF).
pub fn snap_grid(p: P, zero: [f64; 2], grid: f64) -> P {
    if grid <= 0.0 {
        return p;
    }
    [zero[0] + ((p[0] - zero[0]) / grid).round() * grid, zero[1] + ((p[1] - zero[1]) / grid).round() * grid]
}
