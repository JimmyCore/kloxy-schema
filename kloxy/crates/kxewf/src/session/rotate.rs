//! Rotating and mirroring placed symbols (devices, principle symbols, plain stamps) around their
//! insertion point. A placed symbol is a group (`SBeg` â€¦ `SEnd`: `Symb`, text fields, pins `sAns`,
//! pipe connections `sPnt`) or a `Pict` stamp, and it draws its picture from an `Ext` record (the
//! drawing stream of the library symbol). Nothing new is stored: the group gets a rotated copy of
//! its `Ext` record (`Doc::intern_ext`, equal copies are shared again), its points and boxes move
//! around the insertion point, texts keep reading direction. EWF reads all of it as before.
//!
//! The insertion point stays where it is, so connection points that lay on a 10 pt grid relative to
//! it stay on the grid. Wires that ended on a pin or port follow it (their end moves with it).

use super::{Session, Transform};
use crate::doc::{Doc, Obj};
use crate::num::{key_nums, parse_nums};
use crate::raw::{Line, Record};
use crate::symdraw::{parse_shapes, shape_lines};

type P = [f64; 2];

use kxmodel::transform::map_about;
pub use kxmodel::transform::{ops_of, transform_point};

/// A rect `[x y w h]` of a symbol box moved by `ops` around the insertion point (0, 0), keeping its size (a text stays readable).
pub fn box_centre_ops(ops: &[Transform], v: &[f64]) -> [f64; 4] {
    let mut r = [v[0], v[1], v[2], v[3]];
    for op in ops {
        let f = map_about(*op, [0.0, 0.0]);
        r = map_box_centre(&f, &r);
    }
    r
}

/// The drawing stream of a library symbol (`graphic` lines) moved by `ops` around (0, 0).
pub fn graphic_ops(lines: &[Line], ops: &[Transform]) -> Vec<Line> {
    let mut g = lines.to_vec();
    for op in ops {
        let f = map_about(*op, [0.0, 0.0]);
        rotate_stream(&mut g, &f, *op);
    }
    g
}

/// How a drawing stands against the drawing `def` of its symbol: the quarter turns (counter-clockwise) and mirror that
/// turn `def` into `placed`, the plain pose first. None when no turn does.
pub fn pose_of(def: &[Line], placed: &[Line]) -> Option<(u8, bool)> {
    let placed = stream_lines(placed);
    [false, true].into_iter().flat_map(|m| (0..4u8).map(move |q| (q, m))).find(|(q, m)| same_stream(&stream_lines(&graphic_ops(def, &ops_of(*q, *m))), &placed))
}

/// The lines of a drawing stream after `stream`, with the style stated the same way for every drawing (style lines
/// that change nothing are dropped): key and numbers, or the whole line where it holds no numbers.
fn stream_lines(lines: &[Line]) -> Vec<(Vec<u8>, Vec<f64>, Vec<u8>)> {
    let stream: Vec<Line> = lines.iter().skip_while(|l| l.key() != b"stream").skip(1).filter(|l| l.key() != b"cnt").cloned().collect();
    shape_lines(&parse_shapes(&stream))
        .iter()
        .map(|l| {
            let v = parse_nums(l.value());
            let text = if v.is_empty() { l.text.clone() } else { Vec::new() };
            (l.key().to_vec(), v, text)
        })
        .collect()
}

/// Equal streams up to the rounding of written numbers.
fn same_stream(a: &[(Vec<u8>, Vec<f64>, Vec<u8>)], b: &[(Vec<u8>, Vec<f64>, Vec<u8>)]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.0 == y.0 && x.2 == y.2 && x.1.len() == y.1.len() && x.1.iter().zip(&y.1).all(|(p, q)| (p - q).abs() < 0.01))
}

/// Bounding rect `[x y w h]` of a rect whose corners are moved.
fn map_rect(f: &dyn Fn(P) -> P, v: &[f64]) -> [f64; 4] {
    let cs = [f([v[0], v[1]]), f([v[0] + v[2], v[1]]), f([v[0], v[1] + v[3]]), f([v[0] + v[2], v[1] + v[3]])];
    let x0 = cs.iter().map(|p| p[0]).fold(f64::MAX, f64::min);
    let y0 = cs.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let x1 = cs.iter().map(|p| p[0]).fold(f64::MIN, f64::max);
    let y1 = cs.iter().map(|p| p[1]).fold(f64::MIN, f64::max);
    [x0, y0, x1 - x0, y1 - y0]
}

/// A rect of the same size around the moved centre (texts keep their box, so they stay readable).
fn map_box_centre(f: &dyn Fn(P) -> P, v: &[f64]) -> [f64; 4] {
    let c = f([v[0] + v[2] / 2.0, v[1] + v[3] / 2.0]);
    [c[0] - v[2] / 2.0, c[1] - v[3] / 2.0, v[2], v[3]]
}

/// QuickDraw arc angle (clockwise from 12 o'clock) of a rotated or mirrored arc.
fn arc_angle(op: Transform, ang: f64, arc: f64) -> f64 {
    let a = match op {
        Transform::Rot90 => ang - 90.0,
        Transform::Rot180 => ang + 180.0,
        Transform::Rot270 => ang + 90.0,
        Transform::FlipH => -ang - arc,
        Transform::FlipV => 180.0 - ang - arc,
    };
    a.rem_euclid(360.0)
}

/// Moves the drawing commands of an `Ext` stream: `Line`, `Rect`, `RRect`, `Oval`, `Arc`, `Point`,
/// `Poly`/`CPath`/`QPath` with their `pt` lines, `Text` and `Comp` with the `rect` line before them.
pub fn rotate_stream(lines: &mut [Line], f: &dyn Fn(P) -> P, op: Transform) {
    map_stream(lines, f, &|ang, arc| arc_angle(op, ang, arc));
}

/// [`rotate_stream`] for any mapping of points; `arc` gives the start angle of an arc after the mapping.
fn map_stream(lines: &mut [Line], f: &dyn Fn(P) -> P, arc: &dyn Fn(f64, f64) -> f64) {
    let mut started = false;
    let mut rect_at: Option<usize> = None;
    for i in 0..lines.len() {
        let key = lines[i].key().to_vec();
        if key == b"stream" {
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let v = parse_nums(lines[i].value());
        let name = String::from_utf8_lossy(&key).to_string();
        match key.as_slice() {
            b"rect" => rect_at = Some(i),
            b"Line" if v.len() >= 4 => {
                let (a, b) = (f([v[0], v[1]]), f([v[2], v[3]]));
                lines[i].text = key_nums(&name, &[a[0], a[1], b[0], b[1]]).into_bytes();
            }
            b"Rect" | b"RRect" | b"Oval" if v.len() >= 4 => {
                let r = map_rect(f, &v);
                lines[i].text = key_nums(&name, &r).into_bytes();
            }
            b"Arc" if v.len() >= 6 => {
                let r = map_rect(f, &v);
                lines[i].text = key_nums(&name, &[r[0], r[1], r[2], r[3], arc(v[4], v[5]), v[5]]).into_bytes();
            }
            b"Point" if v.len() >= 2 => {
                let p = f([v[0], v[1]]);
                lines[i].text = key_nums(&name, &[p[0], p[1]]).into_bytes();
            }
            b"pt" if v.len() >= 2 => {
                let p = f([v[0], v[1]]);
                lines[i].text = key_nums("pt", &[p[0], p[1]]).into_bytes();
            }
            b"Text" => {
                if let Some(r) = rect_at {
                    let rv = parse_nums(lines[r].value());
                    if rv.len() >= 4 {
                        lines[r].text = key_nums("rect", &map_box_centre(f, &rv)).into_bytes();
                    }
                }
            }
            b"Comp" => {
                if let Some(r) = rect_at {
                    let rv = parse_nums(lines[r].value());
                    if rv.len() >= 4 {
                        lines[r].text = key_nums("rect", &map_rect(f, &rv)).into_bytes();
                    }
                }
            }
            _ => {}
        }
    }
}

/// The copy of an `Ext` record with stream and `frame` moved by `f`.
fn mapped_ext(ext: &Record, f: &dyn Fn(P) -> P, arc: &dyn Fn(f64, f64) -> f64) -> Record {
    let mut r = ext.clone();
    map_stream(&mut r.lines, f, arc);
    if let Some(l) = r.lines.iter_mut().find(|l| l.key() == b"frame") {
        let v = parse_nums(l.value());
        if v.len() >= 4 {
            l.text = key_nums("frame", &map_rect(f, &v)).into_bytes();
        }
    }
    r
}

/// How placed symbols move about their insertion point.
#[derive(Clone, Copy)]
pub(super) enum Motion {
    Turn(Transform),
    /// every distance to the insertion point times the factor
    Scale(f64),
}

impl Motion {
    /// The mapping about the point `o`.
    fn about(self, o: P) -> Box<dyn Fn(P) -> P> {
        match self {
            Motion::Turn(op) => Box::new(map_about(op, o)),
            Motion::Scale(k) => Box::new(move |p: P| [o[0] + (p[0] - o[0]) * k, o[1] + (p[1] - o[1]) * k]),
        }
    }

    /// The start angle of an arc after the motion.
    fn arc(self, ang: f64, arc: f64) -> f64 {
        match self {
            Motion::Turn(op) => arc_angle(op, ang, arc),
            Motion::Scale(_) => ang,
        }
    }
}

/// One placed symbol: the objects that belong to it and its insertion point.
struct Unit {
    objs: Vec<usize>,
    origin: P,
    ext: i64,
    /// first and last index of a device group
    group: Option<(usize, usize)>,
}

fn units_of(doc: &Doc, idx: &[usize]) -> Vec<Unit> {
    let groups = doc.groups();
    let mut out: Vec<Unit> = Vec::new();
    for &i in idx {
        if out.iter().any(|u| u.objs.contains(&i)) {
            continue;
        }
        if let Some(&(s, e)) = groups.iter().find(|(s, e)| *s <= i && i <= *e) {
            let Some(symb) = doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb") else { continue };
            let (Some(pt), Some(ext)) = (symb.raw_nums("pt").filter(|v| v.len() >= 2), symb.raw_int("ext")) else { continue };
            out.push(Unit { objs: (s..=e).collect(), origin: [pt[0], pt[1]], ext, group: Some((s, e)) });
        } else if let Some(o) = doc.objects.get(i).filter(|o| o.raw_kind() == "Pict" && o.raw_get("type").map(|t| t.trim() == "stm").unwrap_or(false)) {
            let (Some(pt), Some(ext)) = (o.raw_nums("pt").filter(|v| v.len() >= 2), o.raw_int("ext")) else { continue };
            out.push(Unit { objs: vec![i], origin: [pt[0], pt[1]], ext, group: None });
        }
    }
    out
}

impl Session {
    /// The objects of the placed symbols that `idx` touches (whole groups, stamps). They are rotated
    /// by [`Session::rotate_symbols`] and must not go through `transform_graphics` as well.
    pub fn symbol_objects(&self, num: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let Some(d) = self.doc(num) else { return vec![] };
        let objs: Vec<usize> = units_of(d, &d.slots_of(ids)).into_iter().flat_map(|u| u.objs).collect();
        d.ids_at(&objs)
    }

    /// Rotates (multiples of 90Â°) or mirrors the placed symbols among `idx` around their insertion
    /// point. Wires that ended on a pin or pipe connection follow it. Returns how many symbols were
    /// changed; objects that are no placed symbol are not touched.
    pub fn rotate_symbols(&mut self, num: i64, ids: &[kxmodel::ElementId], op: Transform) -> usize {
        let Some(idx) = self.doc(num).map(|d| d.slots_of(ids)) else { return 0 };
        self.rotate_units(num, &idx, op, true)
    }

    /// Places a library symbol like [`Session::place_symbol`], then turns and mirrors it by `ops` (see [`ops_of`]) and, when
    /// `bind` is set (and the session binds devices into wires, see [`Session::place_binds`]), cuts the wires its terminals
    /// lie on ([`kxmodel::graph::plan_break_wires`]). The wires that end on the terminals before the turn do not follow it: a new
    /// device is not connected to anything yet. The wires in `skip` (locked wires) are never cut.
    #[allow(clippy::too_many_arguments)]
    pub fn place_symbol_ops(
        &mut self,
        num: i64,
        sym: &crate::library::SymbolFile,
        at: P,
        bmk: Option<&str>,
        ops: &[Transform],
        bind: bool,
        skip: &std::collections::HashSet<kxmodel::ElementId>,
    ) -> Option<Vec<kxmodel::ElementId>> {
        let old = self.auto_break;
        self.auto_break = false;
        let placed = self.place_symbol_range(num, sym, at, bmk);
        self.auto_break = old;
        let range = placed?;
        let idx: Vec<usize> = range.clone().collect();
        for op in ops {
            self.rotate_units(num, &idx, *op, false);
        }
        if bind && old {
            let skip = self.doc(num).map(|d| d.slots_of(&skip.iter().copied().collect::<Vec<_>>()).into_iter().collect()).unwrap_or_default();
            self.break_wires_except(num, &idx, &skip);
        }
        Some(self.ids_in(num, range))
    }

    /// Whether placing `sym` on page `num` cuts the wires under its terminals (devices of a project or of a page with devices).
    pub fn place_binds(&self, num: i64, sym: &crate::library::SymbolFile) -> bool {
        let light = self.project().is_none() && self.doc(num).map(|d| d.objects.iter().all(|o| o.raw_kind() != "Symb")).unwrap_or(true);
        self.auto_break && sym.is_device() && !light
    }

    fn rotate_units(&mut self, num: i64, idx: &[usize], op: Transform, follow: bool) -> usize {
        self.move_units(num, idx, Motion::Turn(op), follow)
    }

    /// Draws the placed symbols among `ids` `factor` times as large about their insertion point; wires that ended on a pin
    /// or pipe connection follow it. Returns how many symbols were changed.
    pub fn scale_symbols(&mut self, num: i64, ids: &[kxmodel::ElementId], factor: f64) -> usize {
        let Some(idx) = self.doc(num).map(|d| d.slots_of(ids)) else { return 0 };
        self.move_units(num, &idx, Motion::Scale(factor), true)
    }

    pub(super) fn move_units(&mut self, num: i64, idx: &[usize], motion: Motion, follow: bool) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let units = units_of(doc, idx);
        if units.is_empty() {
            return 0;
        }
        // old and new places of pins and ports, for the wires that end on them
        let mut moved: Vec<(P, P)> = Vec::new();
        let Some(doc) = self.doc_mut(num) else { return 0 };
        for u in &units {
            let f = motion.about(u.origin);
            // the picture
            // the stream is drawn relative to the insertion point: move it about (0, 0)
            let local = motion.about([0.0, 0.0]);
            if let Some(ext) = doc.exts.get((u.ext - 1) as usize).cloned() {
                let new = doc.intern_ext(mapped_ext(&ext, &local, &|ang, arc| motion.arc(ang, arc)));
                for &i in &u.objs {
                    let k = doc.objects[i].raw_kind();
                    if (k == "Symb" || k == "Pict") && doc.objects[i].raw_int("ext") == Some(u.ext) {
                        doc.objects[i].rec.set("ext", &new.to_string());
                    }
                }
            }
            for &i in &u.objs {
                let o: &mut Obj = &mut doc.objects[i];
                let k = o.raw_kind();
                match k.as_str() {
                    "SBeg" | "SEnd" => continue,
                    "Symb" | "Pict" => o.map_points(&f),
                    _ => {
                        if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                            let (a, b) = ([v[0], v[1]], f([v[0], v[1]]));
                            if k == "sAns" || k == "sPnt" {
                                moved.push((a, b));
                            }
                            o.raw_set_nums("pt", &[b[0], b[1]]);
                        }
                        if let Some(v) = o.raw_nums("rect").filter(|v| v.len() >= 4) {
                            o.raw_set_nums("rect", &map_box_centre(&f, &v));
                        }
                    }
                }
            }
            // the group's bound, like at placing
            if let Some((s, e)) = u.group {
                let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                for o in &doc.objects[s + 1..e] {
                    if let Some(r) = o.raw_nums("rect").filter(|r| r.len() >= 4) {
                        bb = [bb[0].min(r[0].min(r[0] + r[2])), bb[1].min(r[1].min(r[1] + r[3])), bb[2].max(r[0].max(r[0] + r[2])), bb[3].max(r[1].max(r[1] + r[3]))];
                    }
                }
                if bb[0] <= bb[2] {
                    doc.objects[s].raw_set_nums("bound", &[bb[0].floor(), bb[1].floor(), (bb[2] - bb[0]).ceil(), (bb[3] - bb[1]).ceil()]);
                }
            }
        }
        if !follow {
            return units.len();
        }
        // wires that ended on a moved pin or port: the end goes with it
        let inside: Vec<usize> = units.iter().flat_map(|u| u.objs.iter().copied()).collect();
        let near = |a: P, b: P| (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5;
        for (i, o) in doc.objects.iter_mut().enumerate() {
            if o.raw_kind() != "Line" || inside.contains(&i) {
                continue;
            }
            let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) else { continue };
            let (mut a, mut b) = ([v[0], v[1]], [v[2], v[3]]);
            let mut changed = false;
            // each end moves at most once, from where it started
            let (a0, b0) = (a, b);
            if let Some((_, to)) = moved.iter().find(|(from, _)| near(a0, *from)) {
                a = *to;
                changed = true;
            }
            if let Some((_, to)) = moved.iter().find(|(from, _)| near(b0, *from)) {
                b = *to;
                changed = true;
            }
            if changed {
                o.raw_set_nums("line", &[a[0], a[1], b[0], b[1]]);
            }
        }
        units.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::SymbolFile;
    use crate::symwrite::{symbol_bytes, SymbolSpec};

    fn drawing(stream: &[&str]) -> Vec<Line> {
        let spec = SymbolSpec {
            id: "FEX900".into(),
            name: "Probe".into(),
            kind: "MGer_M".into(),
            frame: [-20.0, -20.0, 40.0, 40.0],
            stream: stream.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        SymbolFile::parse(&symbol_bytes(&spec)).unwrap().graphic
    }

    #[test]
    fn the_pose_of_a_drawing_is_the_turn_that_makes_it_from_its_definition() {
        // an L with arms of different length: every pose looks different
        let def = drawing(&["Line 0 0 10 0", "Line 0 0 0 4"]);
        for mirror in [false, true] {
            for q in 0..4u8 {
                assert_eq!(pose_of(&def, &graphic_ops(&def, &ops_of(q, mirror))), Some((q, mirror)));
            }
        }
        assert_eq!(pose_of(&def, &drawing(&["Line 0 0 10 0"])), None, "another drawing is no pose");
        // a drawing the mirror leaves as it is takes the plain pose
        let bar = drawing(&["Line 0-5 0 5"]);
        assert_eq!(pose_of(&bar, &graphic_ops(&bar, &ops_of(0, true))), Some((0, false)));
    }

    #[test]
    fn style_lines_that_change_nothing_do_not_change_the_pose() {
        let plain = drawing(&["Line 0 0 10 0", "Line 0 0 0 4"]);
        let stated = drawing(&["lsize 1", "Line 0 0 10 0", "lsize 1", "Line 0 0 0 4"]);
        assert_eq!(pose_of(&plain, &stated), Some((0, false)));
        assert_eq!(pose_of(&stated, &graphic_ops(&plain, &ops_of(1, false))), Some((1, false)));
    }
}
