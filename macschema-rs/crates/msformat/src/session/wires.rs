//! Loop 4: wires follow moved devices ("Verbindungen nachziehen") and are
//! split / joined when devices are inserted / deleted
//! ("Unterbrechen/Schliessen"). Wires are plain `Obj Line` objects; a wire
//! is connected to a device when an end lies on a terminal (`sAns pt`).

use super::Session;
use crate::doc::Doc;
use crate::num::key_nums;
use crate::raw::Line;

const EPS: f64 = 0.01;

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

/// Terminal points of the device objects `idx`.
pub fn pins(doc: &Doc, idx: &[usize]) -> Vec<[f64; 2]> {
    idx.iter()
        .filter_map(|i| doc.objects.get(*i))
        .filter(|o| o.kind() == "sAns")
        .filter_map(|o| o.nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]))
        .collect()
}

fn line_of(doc: &Doc, i: usize) -> Option<[f64; 4]> {
    let o = doc.objects.get(i)?;
    if o.kind() != "Line" {
        return None;
    }
    let v = o.nums("line")?;
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

fn set_line(doc: &mut Doc, i: usize, v: [f64; 4]) {
    let o = &mut doc.objects[i];
    o.rec.set("line", &crate::num::fmt_nums(&v));
}

/// p strictly inside segment a-b (axis parallel segments only).
fn inside(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> bool {
    if (a[0] - b[0]).abs() < EPS && (p[0] - a[0]).abs() < EPS {
        let (lo, hi) = (a[1].min(b[1]), a[1].max(b[1]));
        return p[1] > lo + EPS && p[1] < hi - EPS;
    }
    if (a[1] - b[1]).abs() < EPS && (p[1] - a[1]).abs() < EPS {
        let (lo, hi) = (a[0].min(b[0]), a[0].max(b[0]));
        return p[0] > lo + EPS && p[0] < hi - EPS;
    }
    false
}

/// A wire that a device cuts: the wire `idx` as it is now (`whole`) and the two parts that remain when the piece between
/// the outermost terminals on it is removed.
#[derive(Clone, Debug, PartialEq)]
pub struct WireSplit {
    pub idx: usize,
    pub whole: [f64; 4],
    pub first: [f64; 4],
    pub second: [f64; 4],
}

/// Which of `wires` (object index and line) a device with terminals `pins` cuts: a wire is cut when at least two terminals
/// lie strictly inside it on its axis; the piece between the terminals nearest to its ends goes. The one rule behind
/// [`Session::break_wires`] (placing a device) and the preview of placing, so the preview is exactly what the click does.
pub fn plan_break_wires(wires: impl IntoIterator<Item = (usize, [f64; 4])>, pins: &[[f64; 2]]) -> Vec<WireSplit> {
    let mut out = Vec::new();
    if pins.len() < 2 {
        return out;
    }
    for (i, v) in wires {
        let (a, b) = ([v[0], v[1]], [v[2], v[3]]);
        // two terminals inside this wire, on its axis
        let on: Vec<[f64; 2]> = pins.iter().copied().filter(|p| inside(*p, a, b)).collect();
        if on.len() < 2 {
            continue;
        }
        // nearest terminal to a and to b
        let d = |p: [f64; 2], q: [f64; 2]| (p[0] - q[0]).abs() + (p[1] - q[1]).abs();
        let pa = *on.iter().min_by(|x, y| d(**x, a).total_cmp(&d(**y, a))).expect("on ist nicht leer");
        let pb = *on.iter().min_by(|x, y| d(**x, b).total_cmp(&d(**y, b))).expect("on ist nicht leer");
        if same(pa, pb) {
            continue;
        }
        out.push(WireSplit { idx: i, whole: v, first: [a[0], a[1], pa[0], pa[1]], second: [pb[0], pb[1], b[0], b[1]] });
    }
    out
}

impl Session {
    /// Moves the ends of wires that touch `pins_before` by (dx, dy).
    /// Wires inside `moved` (moved anyway) are skipped.
    pub(super) fn follow_wires(&mut self, num: i64, pins_before: &[[f64; 2]], moved: &[usize], dx: f64, dy: f64) {
        if pins_before.is_empty() || (dx == 0.0 && dy == 0.0) {
            return;
        }
        let Some(doc) = self.doc(num) else { return };
        let mut upd = Vec::new();
        for i in 0..doc.objects.len() {
            if moved.contains(&i) {
                continue;
            }
            let Some(v) = line_of(doc, i) else { continue };
            let (mut a, mut b) = ([v[0], v[1]], [v[2], v[3]]);
            let mut hit = false;
            if pins_before.iter().any(|p| same(*p, a)) {
                a = [a[0] + dx, a[1] + dy];
                hit = true;
            }
            if pins_before.iter().any(|p| same(*p, b)) {
                b = [b[0] + dx, b[1] + dy];
                hit = true;
            }
            if hit {
                upd.push((i, [a[0], a[1], b[0], b[1]]));
            }
        }
        if upd.is_empty() {
            return;
        }
        let doc = self.doc_mut(num).unwrap();
        for (i, v) in upd {
            set_line(doc, i, v);
        }
    }

    /// Splits wires that run through two terminals of a new device:
    /// the part between the terminals is removed.
    pub(super) fn break_wires(&mut self, num: i64, device: &[usize]) {
        self.break_wires_except(num, device, &std::collections::HashSet::new());
    }

    /// Like [`Session::break_wires`], but the wires in `skip` (object indices, e.g. wires the user has locked) stay whole.
    pub(super) fn break_wires_except(&mut self, num: i64, device: &[usize], skip: &std::collections::HashSet<usize>) {
        let Some(doc) = self.doc(num) else { return };
        let ps = pins(doc, device);
        let wires = (0..doc.objects.len()).filter(|i| !device.contains(i) && !skip.contains(i)).filter_map(|i| line_of(doc, i).map(|v| (i, v)));
        let splits = plan_break_wires(wires, &ps);
        if splits.is_empty() {
            return;
        }
        let doc = self.doc_mut(num).expect("Blatt ist geladen: eben gelesen");
        for WireSplit { idx: i, first, second, .. } in splits {
            set_line(doc, i, first);
            // second part at the end: object indices of the device stay valid
            let mut o = doc.objects[i].clone();
            o.rec.lines.retain(|l| l.key() != b"line");
            o.rec.lines.push(Line::new(key_nums("line", &second)));
            doc.objects.push(o);
        }
    }

    /// Joins collinear wires that ended on terminals of a removed device.
    pub(super) fn close_wires(&mut self, num: i64, pins_removed: &[[f64; 2]]) {
        if pins_removed.len() < 2 {
            return;
        }
        let Some(doc) = self.doc(num) else { return };
        // wires ending on a removed pin: (index, far end, pin)
        let mut ends: Vec<(usize, [f64; 2], [f64; 2])> = Vec::new();
        for i in 0..doc.objects.len() {
            let Some(v) = line_of(doc, i) else { continue };
            let (a, b) = ([v[0], v[1]], [v[2], v[3]]);
            if let Some(p) = pins_removed.iter().find(|p| same(**p, a)) {
                ends.push((i, b, *p));
            } else if let Some(p) = pins_removed.iter().find(|p| same(**p, b)) {
                ends.push((i, a, *p));
            }
        }
        let mut joins: Vec<(usize, usize, [f64; 4])> = Vec::new();
        let mut used = std::collections::HashSet::new();
        for (x, (i, fi, pi)) in ends.iter().enumerate() {
            for (j, fj, pj) in ends.iter().skip(x + 1) {
                if used.contains(i) || used.contains(j) || same(*pi, *pj) {
                    continue;
                }
                // all four points on one axis, wires on opposite sides
                let vertical = [fi, pi, pj, fj].iter().all(|p| (p[0] - fi[0]).abs() < EPS);
                let horizontal = [fi, pi, pj, fj].iter().all(|p| (p[1] - fi[1]).abs() < EPS);
                if (vertical || horizontal) && inside(*pi, *fi, *fj) && inside(*pj, *fi, *fj) {
                    joins.push((*i, *j, [fi[0], fi[1], fj[0], fj[1]]));
                    used.insert(*i);
                    used.insert(*j);
                }
            }
        }
        if joins.is_empty() {
            return;
        }
        let doc = self.doc_mut(num).unwrap();
        let mut remove = Vec::new();
        for (i, j, v) in joins {
            set_line(doc, i, v);
            remove.push(j);
        }
        remove.sort();
        for j in remove.into_iter().rev() {
            doc.objects.remove(j);
        }
    }
}
