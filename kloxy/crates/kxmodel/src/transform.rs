//! Turning and mirroring around a point: the steps a placed symbol is moved by.

use crate::P;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transform {
    Rot90,
    Rot180,
    Rot270,
    FlipH,
    FlipV,
}

pub fn map_about(op: Transform, o: P) -> impl Fn(P) -> P {
    move |p: P| {
        let (x, y) = (p[0] - o[0], p[1] - o[1]);
        match op {
            Transform::Rot90 => [o[0] - y, o[1] + x],
            Transform::Rot180 => [o[0] - x, o[1] - y],
            Transform::Rot270 => [o[0] + y, o[1] - x],
            Transform::FlipH => [o[0] - x, o[1] + y],
            Transform::FlipV => [o[0] + x, o[1] - y],
        }
    }
}

/// `p` moved by `op` around `o` (the same mapping that [`Session::rotate_symbols`] uses for pins and boxes).
pub fn transform_point(op: Transform, o: P, p: P) -> P {
    map_about(op, o)(p)
}

/// The steps that turn a symbol `quarters` times by 90° (0 to 3) after an optional mirror (left/right).
pub fn ops_of(quarters: u8, mirror: bool) -> Vec<Transform> {
    let mut v = Vec::new();
    if mirror {
        v.push(Transform::FlipH);
    }
    for _ in 0..(quarters % 4) {
        v.push(Transform::Rot90);
    }
    v
}
