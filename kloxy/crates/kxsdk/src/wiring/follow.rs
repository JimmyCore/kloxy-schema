//! Wires that follow a moved device: the path from the fixed end to the new pin position, laid with knowledge of the
//! sheet. It never runs along a wire of another net, never touches a foreign pin, junction or wire end, and never
//! bends on a foreign wire: that would join two nets. Crossing a wire is fine.
//!
//! The obstacle data is built once per move ([`FollowRouter::new`]); every following wire of the move is then routed
//! against it, and the paths laid so far count as obstacles for the next ones.

use crate::geom::{same, P};
use crate::wiring::linemode::{route, route_clear, Keep, LineMode};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Wires};
use kxmodel::{ElementId, Sheet};
use std::cell::RefCell;
use std::collections::HashSet;

/// Net of an obstacle; `None` when the model knows none (it belongs to no other element's net).
type Net = Option<usize>;

/// What earlier paths of the same move laid: pieces and their ends.
#[derive(Default)]
struct Laid {
    pieces: Vec<(P, P, Net)>,
    ends: Vec<(P, Net)>,
}

/// A wire piece as it lies after the move.
struct Piece {
    new: [P; 2],
    net: Net,
}

/// Router for the wires that follow a move of `moved` by `d`.
pub struct FollowRouter {
    /// pins, junctions and wire ends where they are now, best match first: pin 0, junction 1, wire end 2
    anchors: Vec<(P, u8, Net)>,
    wires: Vec<Piece>,
    /// pins, junctions and wire ends after the move
    points: Vec<(P, Net)>,
    /// device frames after the move, with the nets of the device's pins
    frames: Vec<([f64; 4], Vec<Net>)>,
    bounds: Option<[f64; 4]>,
    grid: f64,
    /// pieces and ends of the paths laid so far
    laid: RefCell<Laid>,
}

fn key(p: P) -> (i64, i64) {
    ((p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64)
}

fn on_segment(p: P, a: P, b: P) -> bool {
    p[0] >= a[0].min(b[0]) - 0.01
        && p[0] <= a[0].max(b[0]) + 0.01
        && p[1] >= a[1].min(b[1]) - 0.01
        && p[1] <= a[1].max(b[1]) + 0.01
        && ((b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0])).abs() < 0.05 * (1.0 + (b[0] - a[0]).abs() + (b[1] - a[1]).abs())
}

/// Do two axis-parallel pieces lie on top of each other along a stretch?
fn runs_along(p: P, q: P, u: P, v: P) -> bool {
    let (ph, uh) = ((p[1] - q[1]).abs() < 0.01, (u[1] - v[1]).abs() < 0.01);
    let (pv, uv) = ((p[0] - q[0]).abs() < 0.01, (u[0] - v[0]).abs() < 0.01);
    let span = |a: f64, b: f64, c: f64, d: f64| a.max(b).min(c.max(d)) - a.min(b).max(c.min(d));
    if ph && uh && (p[1] - u[1]).abs() < 0.01 {
        return span(p[0], q[0], u[0], v[0]) > 0.01;
    }
    pv && uv && (p[0] - u[0]).abs() < 0.01 && span(p[1], q[1], u[1], v[1]) > 0.01
}

fn norm(r: [f64; 4]) -> [f64; 4] {
    [r[0].min(r[2]), r[1].min(r[3]), r[0].max(r[2]), r[1].max(r[3])]
}

fn touches(f: &[f64; 4], p: P) -> bool {
    p[0] >= f[0] - 0.6 && p[0] <= f[2] + 0.6 && p[1] >= f[1] - 0.6 && p[1] <= f[3] + 0.6
}

/// Does the box overlap the window (x0, y0, x1, y1)?
fn in_window(w: &[f64; 4], x0: f64, y0: f64, x1: f64, y1: f64) -> bool {
    x1 >= w[0] && x0 <= w[2] && y1 >= w[1] && y0 <= w[3]
}

impl FollowRouter {
    /// Router for the sheet `m` as it is before the move.
    pub fn new(m: &Sheet, moved: &[ElementId], d: P, grid: f64) -> FollowRouter {
        let mv: HashSet<ElementId> = moved.iter().copied().collect();
        let shift = |p: P| [p[0] + d[0], p[1] + d[1]];
        let mut r = FollowRouter { anchors: vec![], wires: vec![], points: vec![], frames: vec![], bounds: m.header.page_area().map(norm), grid, laid: RefCell::new(Laid::default()) };

        let mut moved_pins: Vec<P> = vec![];
        let mut fixed_pins: HashSet<(i64, i64)> = HashSet::new();
        for dev in m.devices.iter().chain(m.locked_devices.iter()) {
            let frame_moves = mv.contains(&dev.symbol) || mv.contains(&dev.id);
            if let Some(f) = dev.frame.or(dev.bbox) {
                let f = norm(f);
                let nets = dev.pins.iter().map(|p| m.net_of(p.id)).collect();
                r.frames.push((if frame_moves { [f[0] + d[0], f[1] + d[1], f[2] + d[0], f[3] + d[1]] } else { f }, nets));
            }
            for p in &dev.pins {
                let net = m.net_of(p.id);
                r.anchors.push((p.at, 0, net));
                if mv.contains(&p.id) {
                    moved_pins.push(p.at);
                    r.points.push((shift(p.at), net));
                } else {
                    fixed_pins.insert(key(p.at));
                    r.points.push((p.at, net));
                }
            }
        }
        for j in &m.junctions {
            let net = m.net_of(j.id);
            r.anchors.push((j.at, 1, net));
            r.points.push((if mv.contains(&j.id) { shift(j.at) } else { j.at }, net));
        }
        // wires that are not moved but have both ends on moving things move along
        let moved_wires: Vec<[P; 2]> = m.wires.iter().filter(|w| mv.contains(&w.id)).map(|w| [w.a, w.b]).collect();
        let carry = moved_pins.len() + moved_wires.len() <= 400;
        let moving = |p: P| !fixed_pins.contains(&key(p)) && (moved_pins.iter().any(|q| same(*q, p)) || moved_wires.iter().any(|w| on_segment(p, w[0], w[1])));
        for w in &m.wires {
            let net = m.net_of(w.id);
            let shifted = mv.contains(&w.id) || (carry && (!moved_wires.is_empty() || !moved_pins.is_empty()) && moving(w.a) && moving(w.b));
            let new = if shifted { [shift(w.a), shift(w.b)] } else { [w.a, w.b] };
            r.anchors.push((w.a, 2, net));
            r.anchors.push((w.b, 2, net));
            r.points.push((new[0], net));
            r.points.push((new[1], net));
            r.wires.push(Piece { new, net });
        }
        r
    }

    /// Router for the sheet `page` of the session as it is before the move. Without a model nothing is known and the
    /// wires get the plain L-shape.
    pub fn of_session(s: &Session, page: i64, moved: &[ElementId], d: P, grid: f64) -> FollowRouter {
        match s.model(page) {
            Some(m) => FollowRouter::new(&m, moved, d, grid),
            None => FollowRouter::new(&Sheet::default(), moved, d, grid),
        }
    }

    /// The net a wire that starts at `a` (its fixed end, before the move) belongs to.
    fn net_at(&self, a: P) -> Net {
        // a pin without a net (connected to nothing else in the model) says nothing: then the wire end decides
        self.anchors.iter().filter(|(p, _, n)| n.is_some() && same(*p, a)).min_by_key(|(_, rank, _)| *rank).and_then(|(_, _, n)| *n)
    }

    /// Path of a following wire from `a` to `c`. `axis`: the wire was axis-parallel (then it stays so); otherwise
    /// straight.
    pub fn route(&self, a: P, c: P, axis: bool) -> Vec<P> {
        if !axis {
            return vec![a, c];
        }
        let g = self.grid.max(2.5);
        let l = route(LineMode::Ortho, false, a, c, &[], g);
        if l.len() < 2 {
            return l;
        }
        let own = self.net_at(a);
        let foreign = |n: Net| own.is_none() || n != own;
        // everything near enough to matter
        let m = 10.0 * g;
        let (x0, y0, x1, y1) = (a[0].min(c[0]) - m, a[1].min(c[1]) - m, a[0].max(c[0]) + m, a[1].max(c[1]) + m);
        let laid = self.laid.borrow();
        let near = |p: P, q: P| in_window(&[p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1])], x0, y0, x1, y1);
        let wires: Vec<(P, P)> = self
            .wires
            .iter()
            .filter(|w| foreign(w.net) && near(w.new[0], w.new[1]))
            .map(|w| (w.new[0], w.new[1]))
            .chain(laid.pieces.iter().filter(|w| foreign(w.2) && near(w.0, w.1)).map(|w| (w.0, w.1)))
            .collect();
        let points: Vec<P> = self.points.iter().chain(laid.ends.iter()).filter(|(p, n)| foreign(*n) && near(*p, *p) && !same(*p, a) && !same(*p, c)).map(|(p, _)| *p).collect();
        // a wire may pass a device without pins (a marker on the wire) and one that sits in its own net
        let frames: Vec<[f64; 4]> = self.frames.iter().filter(|(f, nets)| !nets.is_empty() && !nets.contains(&own) && near([f[0], f[1]], [f[2], f[3]])).map(|(f, _)| *f).collect();
        drop(laid);

        let keep = Keep { wires: &wires, points: &points, bounds: self.bounds };
        let clear = |path: &[P]| clear_path(path, a, c, &wires, &points, &frames, self.bounds);
        let flipped = route(LineMode::Ortho, true, a, c, &[], g);
        let path = if clear(&l) {
            l
        } else if flipped.len() > 2 && clear(&flipped) {
            flipped
        } else {
            route_clear(a, c, &frames, &keep, g).unwrap_or(l)
        };

        let mut laid = self.laid.borrow_mut();
        laid.pieces.extend(path.windows(2).map(|s| (s[0], s[1], own)));
        laid.ends.extend([(a, own), (c, own)]);
        path
    }
}

/// The router a store gets plugged in ([`kxmodel::edit::Router`]): following wires go around the other nets.
pub struct Routing;

impl kxmodel::edit::Router for Routing {
    fn follow<'a>(&'a self, sheet: &Sheet, moved: &[ElementId], by: P, grid: f64) -> kxmodel::edit::FollowFn<'a> {
        let router = FollowRouter::new(sheet, moved, by, grid);
        Box::new(move |a, c, axis| router.route(a, c, axis))
    }
}

/// Moves `ids` on `page` by `d`; the wires attached to them follow around the other nets. Mouse, menu and AI move
/// this way; `grid` is the grid the user works in, which may differ from the sheet's.
/// Exactly `ids` move (a text of a device alone stays a text); a session without a router of its own gets this one for
/// the move.
pub fn move_following(s: &mut Session, page: i64, ids: &[ElementId], d: P, grid: f64, auto_dots: bool) {
    let here: Vec<ElementId> = match s.doc(page) {
        Some(doc) => ids.iter().copied().filter(|i| doc.obj(*i).is_some()).collect(),
        None => return,
    };
    let plugged = s.router.is_none();
    if plugged {
        s.router = Some(std::sync::Arc::new(Routing));
    }
    let _ = crate::ops::apply(s, page, |sheet| Edit::MoveParts { sheet, ids: here, by: d, wires: Wires::FollowOn { grid, dots: auto_dots } });
    if plugged {
        s.router = None;
    }
}

/// A router for tests that lays following wires straight from the fixed end to the new place.
#[cfg(test)]
pub(crate) struct Straight;

#[cfg(test)]
impl kxmodel::edit::Router for Straight {
    fn follow<'a>(&'a self, _: &Sheet, _: &[ElementId], _: P, _: f64) -> kxmodel::edit::FollowFn<'a> {
        Box::new(|a, c, _| vec![a, c])
    }
}

/// Does the path stay inside `bounds`, off the frames of other devices, and touch nothing in `wires` and `points`?
fn clear_path(path: &[P], a: P, c: P, wires: &[(P, P)], points: &[P], frames: &[[f64; 4]], bounds: Option<[f64; 4]>) -> bool {
    if let Some(b) = bounds {
        if path.iter().any(|p| p[0] < b[0] - 0.5 || p[0] > b[2] + 0.5 || p[1] < b[1] - 0.5 || p[1] > b[3] + 0.5) {
            return false;
        }
    }
    for s in path.windows(2) {
        let (p, q) = (s[0], s[1]);
        if wires.iter().any(|(u, v)| runs_along(p, q, *u, *v)) || points.iter().any(|t| on_segment(*t, p, q)) {
            return false;
        }
        let (sx0, sy0, sx1, sy1) = (p[0].min(q[0]), p[1].min(q[1]), p[0].max(q[0]), p[1].max(q[1]));
        if frames.iter().any(|f| !touches(f, a) && !touches(f, c) && sx1 > f[0] + 0.5 && sx0 < f[2] - 0.5 && sy1 > f[1] + 0.5 && sy0 < f[3] - 0.5) {
            return false;
        }
    }
    // a bend on a foreign wire would touch it
    path.iter().skip(1).take(path.len().saturating_sub(2)).all(|k| !wires.iter().any(|(u, v)| on_segment(*k, *u, *v)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::{Class, Pin, Placement, Role, Wire};

    fn e(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn wire(n: u32, a: P, b: P) -> Wire {
        Wire { id: e(n), a, b, width: 0.5 }
    }

    fn device(n: u32, frame: [f64; 4], pins: &[P]) -> Placement {
        Placement {
            id: e(n),
            members: std::iter::once(e(n)).chain((0..=pins.len() as u32).map(|i| e(n + 1 + i))).collect(),
            symbol: e(n + 1),
            symbol_name: String::new(),
            article: String::new(),
            class: Class::Other,
            role: Role::Main,
            family: Default::default(),
            at: [frame[0], frame[1]],
            bbox: None,
            frame: Some(frame),
            placement: None,
            master: None,
            pins: pins.iter().enumerate().map(|(i, p)| Pin { id: e(n + 2 + i as u32), name: (i + 1).to_string(), at: *p }).collect(),
            texts: vec![],
        }
    }

    /// Net `n` for these elements.
    fn nets(m: &mut Sheet, groups: &[&[u32]]) {
        for (n, ids) in groups.iter().enumerate() {
            for id in *ids {
                m.net_index.insert(e(*id), n);
            }
        }
    }

    fn axis_parallel(r: &[P]) -> bool {
        r.windows(2).all(|w| w[0][0] == w[1][0] || w[0][1] == w[1][1])
    }

    fn crosses_frame(p: P, q: P, f: [f64; 4]) -> bool {
        p[0].max(q[0]) > f[0] + 0.5 && p[0].min(q[0]) < f[2] - 0.5 && p[1].max(q[1]) > f[1] + 0.5 && p[1].min(q[1]) < f[3] - 0.5
    }

    fn along(r: &[P], u: P, v: P) -> bool {
        r.windows(2).any(|w| runs_along(w[0], w[1], u, v))
    }

    /// Device `A` (pin 12 at (100, 100), net 0) moves right by 100; a wire of net 0 leads to it from (0, 100).
    /// Net 1 runs along the straight way, on the line y = 100.
    fn sheet_with_parallel_wire() -> Sheet {
        let mut m = Sheet { devices: vec![device(10, [95.0, 90.0, 105.0, 110.0], &[[100.0, 100.0]])], ..Default::default() };
        m.wires = vec![wire(1, [0.0, 100.0], [100.0, 100.0]), wire(2, [40.0, 100.0], [160.0, 100.0])];
        nets(&mut m, &[&[1, 12], &[2]]);
        m
    }

    #[test]
    fn a_following_wire_avoids_a_parallel_wire_of_another_net() {
        let m = sheet_with_parallel_wire();
        // a = (100, 100) is the pin; the wire from the left end (0, 100) follows the pin to (200, 100)
        let r = FollowRouter::new(&m, &[e(10), e(11), e(12), e(13)], [100.0, 0.0], 10.0);
        let path = r.route([0.0, 100.0], [200.0, 100.0], true);
        assert!(axis_parallel(&path), "{path:?}");
        assert_eq!((path[0], *path.last().unwrap()), ([0.0, 100.0], [200.0, 100.0]));
        assert!(!along(&path, [40.0, 100.0], [160.0, 100.0]), "runs along the wire of the other net {path:?}");
        // without knowledge of the sheet the L-shape would run on it
        assert!(along(&[[0.0, 100.0], [200.0, 100.0]], [40.0, 100.0], [160.0, 100.0]));
    }

    #[test]
    fn a_following_wire_does_not_touch_a_foreign_pin_and_stays_free_of_its_own_net() {
        let mut m = Sheet { devices: vec![device(10, [95.0, 90.0, 105.0, 110.0], &[[100.0, 100.0]]), device(20, [145.0, 90.0, 155.0, 110.0], &[[150.0, 100.0]])], ..Default::default() };
        m.wires = vec![wire(1, [0.0, 100.0], [100.0, 100.0])];
        nets(&mut m, &[&[1, 12], &[22]]);
        // the wire from (0, 100) follows its pin to (300, 100); the foreign pin of the other device lies on the way
        let r = FollowRouter::new(&m, &[e(10), e(11), e(12), e(13)], [200.0, 0.0], 10.0);
        let path = r.route([0.0, 100.0], [300.0, 100.0], true);
        assert!(axis_parallel(&path), "{path:?}");
        assert!(!path.windows(2).any(|w| on_segment([150.0, 100.0], w[0], w[1])), "touches the foreign pin {path:?}");
        assert!(!path.windows(2).any(|w| crosses_frame(w[0], w[1], [145.0, 90.0, 155.0, 110.0])), "runs through the foreign device {path:?}");
        assert_eq!((path[0], *path.last().unwrap()), ([0.0, 100.0], [300.0, 100.0]), "still connects its own net");
    }

    #[test]
    fn the_plain_l_shape_stays_where_nothing_is_in_the_way() {
        let mut m = sheet_with_parallel_wire();
        m.wires.pop();
        let r = FollowRouter::new(&m, &[e(10), e(11), e(12), e(13)], [0.0, 60.0], 10.0);
        // longer leg first, one bend
        let path = r.route([0.0, 100.0], [100.0, 160.0], true);
        assert_eq!(path, vec![[0.0, 100.0], [100.0, 100.0], [100.0, 160.0]]);
    }

    #[test]
    fn the_other_l_is_taken_when_the_first_runs_along_a_wire() {
        let m = sheet_with_parallel_wire();
        let r = FollowRouter::new(&m, &[e(10), e(11), e(12), e(13)], [0.0, 60.0], 10.0);
        let path = r.route([0.0, 100.0], [100.0, 160.0], true);
        assert_eq!(path, vec![[0.0, 100.0], [0.0, 160.0], [100.0, 160.0]]);
    }

    #[test]
    fn the_plugged_in_router_lays_the_same_ways() {
        use kxmodel::edit::Router;
        let m = sheet_with_parallel_wire();
        let ids = [e(10), e(11), e(12), e(13)];
        let direct = FollowRouter::new(&m, &ids, [100.0, 0.0], 10.0).route([0.0, 100.0], [200.0, 100.0], true);
        let plugged = Routing.follow(&m, &ids, [100.0, 0.0], 10.0)([0.0, 100.0], [200.0, 100.0], true);
        assert_eq!(plugged, direct);
        assert!(!along(&plugged, [40.0, 100.0], [160.0, 100.0]));
    }

    #[test]
    fn a_wire_that_is_not_axis_parallel_stays_straight() {
        let m = sheet_with_parallel_wire();
        let r = FollowRouter::new(&m, &[], [0.0, 0.0], 10.0);
        assert_eq!(r.route([0.0, 0.0], [30.0, 40.0], false), vec![[0.0, 0.0], [30.0, 40.0]]);
    }

    #[test]
    fn a_later_following_wire_keeps_off_the_paths_laid_before() {
        let mut m = Sheet { devices: vec![device(10, [95.0, 90.0, 105.0, 110.0], &[[100.0, 100.0]])], ..Default::default() };
        m.wires = vec![wire(1, [0.0, 100.0], [100.0, 100.0]), wire(2, [300.0, 100.0], [400.0, 100.0])];
        nets(&mut m, &[&[1, 12], &[2]]);
        let r = FollowRouter::new(&m, &[e(10), e(11), e(12)], [100.0, 0.0], 10.0);
        let p1 = r.route([0.0, 100.0], [200.0, 100.0], true);
        let p2 = r.route([300.0, 100.0], [150.0, 140.0], true);
        assert!(axis_parallel(&p2), "{p2:?}");
        for w in p1.windows(2) {
            assert!(!along(&p2, w[0], w[1]), "{p1:?} and {p2:?} run along each other");
        }
        assert_eq!((p2[0], *p2.last().unwrap()), ([300.0, 100.0], [150.0, 140.0]));
    }
}
