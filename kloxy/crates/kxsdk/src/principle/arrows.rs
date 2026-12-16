//! Flow arrows and short texts on media lines (principle diagrams). Plain sheet objects, nothing is
//! stored besides them: the arrow is a filled triangle (`Poly`) in the colour of the medium, the text
//! is a free text with the short code (`HV`, `ZUL`). The direction of a line is read back from the
//! arrow by whoever needs it (`direction_of`).

use crate::principle::media::Medium;
use kxmodel::edit::{Edit, Figure, Fill, Rgb, Schematic, Stroke};

pub type P = [f64; 2];

/// Foot of `p` on the segment `a`–`b` and the unit direction a→b. `None` for a zero-length segment.
pub fn project(a: P, b: P, p: P) -> Option<(P, P)> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return None;
    }
    let l = l2.sqrt();
    let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2).clamp(0.0, 1.0);
    Some(([a[0] + t * dx, a[1] + t * dy], [dx / l, dy / l]))
}

/// The triangle (closed: first point repeated) with its tip `length / 2` ahead of `at` along `dir`.
pub fn arrow_points(at: P, dir: P, length: f64, width: f64) -> Vec<P> {
    let n = [-dir[1], dir[0]];
    let tip = [at[0] + dir[0] * length / 2.0, at[1] + dir[1] * length / 2.0];
    let base = [at[0] - dir[0] * length / 2.0, at[1] - dir[1] * length / 2.0];
    let l = [base[0] + n[0] * width / 2.0, base[1] + n[1] * width / 2.0];
    let r = [base[0] - n[0] * width / 2.0, base[1] - n[1] * width / 2.0];
    vec![tip, l, r, tip]
}

/// Colour of the medium.
fn rgb(m: &Medium) -> Rgb {
    Rgb((m.rgb >> 16) as u8, (m.rgb >> 8) as u8, m.rgb as u8)
}

/// Size of the arrow for a line of this thickness.
pub fn arrow_size(m: &Medium) -> (f64, f64) {
    (9.0 + 2.0 * m.size, 6.0 + 1.5 * m.size)
}

/// Puts a flow arrow on the line segment `a`–`b` at the point nearest to `p`, pointing along `dir`
/// (`+1` = a→b, `-1` = b→a). Returns the new object.
pub fn place_arrow<S: Schematic + ?Sized>(s: &mut S, page: i64, m: &Medium, a: P, b: P, p: P, along: bool) -> Option<kxmodel::ElementId> {
    let (foot, d) = project(a, b, p)?;
    let dir = if along { d } else { [-d[0], -d[1]] };
    let (l, w) = arrow_size(m);
    let figure = Figure::Polygon(arrow_points(foot, dir, l, w));
    let stroke = Stroke { width: 1.0, color: rgb(m), dash: Vec::new() };
    crate::ops::apply(s, page, |sheet| Edit::AddShape { sheet, figure, stroke, fill: Fill::Color(rgb(m)) }).ok()?.new.first().copied()
}

/// Puts the short code of the medium beside the line at the point nearest to `p` (above a
/// horizontal line, right of a vertical one).
pub fn place_label<S: Schematic + ?Sized>(s: &mut S, page: i64, m: &Medium, a: P, b: P, p: P) -> Option<kxmodel::ElementId> {
    let (foot, d) = project(a, b, p)?;
    let size = 9.0;
    let text = m.short.to_string();
    let w = text.chars().count() as f64 * size * 0.62 + 2.0;
    let at = if d[0].abs() >= d[1].abs() { [foot[0] - w / 2.0, foot[1] + 3.0 + m.size / 2.0] } else { [foot[0] + 4.0 + m.size / 2.0, foot[1] - size / 2.0] };
    crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text, size }).ok()?.new.first().copied()
}

/// Draws a pipe from one point to another (two ports, or a port and a free point) the way the wire
/// tool does: a path by line mode (`Ortho` = right angles), one `Line` per leg, junction dots where a
/// leg ends on another line. Returns the new objects.
#[allow(clippy::too_many_arguments)]
pub fn route_pipe<S: Schematic + ?Sized>(s: &mut S, page: i64, from: P, to: P, style: &Stroke, mode: crate::wiring::linemode::LineMode, obstacles: &[[f64; 4]], grid: f64) -> Vec<kxmodel::ElementId> {
    let path = crate::wiring::linemode::route(mode, false, from, to, obstacles, grid);
    let pieces: Vec<(P, P)> = path.windows(2).filter(|w| w[0] != w[1]).map(|w| (w[0], w[1])).collect();
    crate::ops::add_wires(s, page, &pieces, Some(style), true)
}

/// Pipe path between two connections that know which way they face (`da` at `a`, `dc` at `c`: unit
/// vectors along an axis, pointing out of their symbol): the pipe leaves and arrives straight, 10 pt
/// at least, and turns at right angles in between. Facing connections on one line give a straight
/// pipe; on two lines a Z with the middle leg on the grid.
pub fn route_ports(a: P, da: P, c: P, dc: P, grid: f64) -> Vec<P> {
    let stub = 10.0;
    let step = |p: P, d: P| [p[0] + d[0] * stub, p[1] + d[1] * stub];
    let (a1, c1) = (step(a, da), step(c, dc));
    let snap = |v: f64| if grid > 0.0 { (v / grid).round() * grid } else { v };
    let horiz = |d: P| d[0].abs() > 0.5;
    let facing = (c[0] - a[0]) * da[0] + (c[1] - a[1]) * da[1] > 0.0 && (a[0] - c[0]) * dc[0] + (a[1] - c[1]) * dc[1] > 0.0;
    let mut pts = vec![a, a1];
    match (horiz(da), horiz(dc)) {
        (true, true) => {
            if (a[1] - c[1]).abs() < 1e-6 && facing {
                return vec![a, c];
            }
            let mx = snap((a1[0] + c1[0]) / 2.0);
            pts.push([mx, a1[1]]);
            pts.push([mx, c1[1]]);
        }
        (false, false) => {
            if (a[0] - c[0]).abs() < 1e-6 && facing {
                return vec![a, c];
            }
            let my = snap((a1[1] + c1[1]) / 2.0);
            pts.push([a1[0], my]);
            pts.push([c1[0], my]);
        }
        (true, false) => pts.push([c1[0], a1[1]]),
        (false, true) => pts.push([a1[0], c1[1]]),
    }
    pts.push(c1);
    pts.push(c);
    simplify(pts)
}

/// Drops repeated points and the middle point of three on one line.
fn simplify(pts: Vec<P>) -> Vec<P> {
    let same = |p: P, q: P| (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6;
    let mut out: Vec<P> = Vec::new();
    for p in pts {
        if out.last().map(|q| same(*q, p)).unwrap_or(false) {
            continue;
        }
        while out.len() >= 2 {
            let (a, b) = (out[out.len() - 2], out[out.len() - 1]);
            let cross = (b[0] - a[0]) * (p[1] - b[1]) - (b[1] - a[1]) * (p[0] - b[0]);
            if cross.abs() < 1e-6 {
                out.pop();
            } else {
                break;
            }
        }
        out.push(p);
    }
    out
}

/// Direction a connection at `pt` faces, from the frame `b` (x0, y0, x1, y1) of its symbol: out of the
/// nearest edge. `None` when the point is not within `reach` of an edge (it sits inside the body).
pub fn facing_of(b: [f64; 4], pt: P, reach: f64) -> Option<P> {
    let edges = [(pt[0] - b[0], [-1.0, 0.0]), (b[2] - pt[0], [1.0, 0.0]), (pt[1] - b[1], [0.0, -1.0]), (b[3] - pt[1], [0.0, 1.0])];
    edges.into_iter().filter(|(d, _)| *d >= -reach).min_by(|x, y| x.0.abs().total_cmp(&y.0.abs())).filter(|(d, _)| d.abs() <= reach).map(|(_, v)| v)
}

/// Direction `a→b` of a line segment as words for a menu: the two ways along it.
pub fn way_names(a: P, b: P) -> (&'static str, &'static str) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    if dx.abs() >= dy.abs() {
        if dx >= 0.0 {
            ("nach rechts", "nach links")
        } else {
            ("nach links", "nach rechts")
        }
    } else if dy >= 0.0 {
        // page coordinates run upwards
        ("nach oben", "nach unten")
    } else {
        ("nach unten", "nach oben")
    }
}

/// The direction an arrow shows: unit vector from the base to the tip of its triangle (`pts` as written).
pub fn direction_of(pts: &[P]) -> Option<P> {
    let tip = *pts.first()?;
    let (l, r) = (*pts.get(1)?, *pts.get(2)?);
    let base = [(l[0] + r[0]) / 2.0, (l[1] + r[1]) / 2.0];
    let (dx, dy) = (tip[0] - base[0], tip[1] - base[1]);
    let len = (dx * dx + dy * dy).sqrt();
    (len > 1e-9).then(|| [dx / len, dy / len])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arrow_points_along_the_line_and_reads_back() {
        for (a, b) in [([0.0, 0.0], [100.0, 0.0]), ([50.0, 10.0], [50.0, 90.0]), ([0.0, 0.0], [30.0, 40.0])] {
            let (foot, d) = project(a, b, [a[0] + (b[0] - a[0]) * 0.4, a[1] + (b[1] - a[1]) * 0.4]).unwrap();
            for along in [true, false] {
                let dir = if along { d } else { [-d[0], -d[1]] };
                let pts = arrow_points(foot, dir, 11.0, 8.0);
                assert_eq!(pts.first(), pts.last(), "closed");
                let back = direction_of(&pts).unwrap();
                assert!((back[0] - dir[0]).abs() < 1e-9 && (back[1] - dir[1]).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_foot_stays_on_the_segment() {
        let (foot, _) = project([0.0, 0.0], [100.0, 0.0], [250.0, 30.0]).unwrap();
        assert_eq!(foot, [100.0, 0.0]);
        assert!(project([5.0, 5.0], [5.0, 5.0], [0.0, 0.0]).is_none());
    }

    #[test]
    fn ports_that_face_each_other_get_a_straight_pipe_or_a_z() {
        // pump outlet (right) to a valve inlet (left)
        assert_eq!(route_ports([100.0, 100.0], [1.0, 0.0], [200.0, 100.0], [-1.0, 0.0], 10.0), vec![[100.0, 100.0], [200.0, 100.0]]);
        let z = route_ports([100.0, 100.0], [1.0, 0.0], [200.0, 140.0], [-1.0, 0.0], 10.0);
        assert_eq!(z, vec![[100.0, 100.0], [150.0, 100.0], [150.0, 140.0], [200.0, 140.0]]);
    }

    #[test]
    fn a_pipe_leaves_and_arrives_straight_and_turns_at_right_angles() {
        // outlet to the right, inlet from above: an L
        let l = route_ports([100.0, 100.0], [1.0, 0.0], [160.0, 60.0], [0.0, 1.0], 10.0);
        assert_eq!(l, vec![[100.0, 100.0], [160.0, 100.0], [160.0, 60.0]]);
        // two ports facing the same way: the pipe goes round
        let u = route_ports([100.0, 100.0], [1.0, 0.0], [100.0, 140.0], [1.0, 0.0], 10.0);
        assert!(u.len() >= 4 && u.windows(2).all(|w| w[0][0] == w[1][0] || w[0][1] == w[1][1]), "{u:?}");
        assert_eq!(u.first(), Some(&[100.0, 100.0]));
        assert_eq!(u.last(), Some(&[100.0, 140.0]));
    }

    #[test]
    fn the_facing_comes_from_the_nearest_edge() {
        let b = [0.0, 0.0, 40.0, 20.0];
        assert_eq!(facing_of(b, [40.0, 10.0], 1.0), Some([1.0, 0.0]));
        assert_eq!(facing_of(b, [0.0, 10.0], 1.0), Some([-1.0, 0.0]));
        assert_eq!(facing_of(b, [20.0, 0.0], 1.0), Some([0.0, -1.0]));
        assert_eq!(facing_of(b, [20.0, 10.0], 1.0), None, "in the middle of the body");
    }

    #[test]
    fn way_names_follow_the_axis() {
        assert_eq!(way_names([0.0, 0.0], [10.0, 1.0]), ("nach rechts", "nach links"));
        assert_eq!(way_names([0.0, 0.0], [1.0, -10.0]), ("nach unten", "nach oben"));
    }
}
