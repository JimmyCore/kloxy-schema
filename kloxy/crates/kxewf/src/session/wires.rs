//! Loop 4: wires follow moved devices ("Verbindungen nachziehen") and are
//! split / joined when devices are inserted / deleted
//! ("Unterbrechen/Schliessen"). Wires are plain `Obj Line` objects; a wire
//! is connected to a device when an end lies on a terminal (`sAns pt`).

use super::Session;
use crate::doc::Doc;
use crate::num::key_nums;
use crate::raw::Line;
use kxmodel::graph::{plan_break_wires, WireSplit};

const EPS: f64 = 0.01;

fn same(a: [f64; 2], b: [f64; 2]) -> bool {
    (a[0] - b[0]).abs() < EPS && (a[1] - b[1]).abs() < EPS
}

/// Terminal points of the device objects `idx`.
pub fn pins(doc: &Doc, idx: &[usize]) -> Vec<[f64; 2]> {
    idx.iter().filter_map(|i| doc.objects.get(*i)).filter(|o| o.raw_kind() == "sAns").filter_map(|o| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])).collect()
}

fn line_of(doc: &Doc, i: usize) -> Option<[f64; 4]> {
    let o = doc.objects.get(i)?;
    if o.raw_kind() != "Line" {
        return None;
    }
    let v = o.raw_nums("line")?;
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

fn set_line(doc: &mut Doc, i: usize, v: [f64; 4]) {
    let o = &mut doc.objects[i];
    o.rec.set("line", &crate::num::fmt_nums(&v));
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
        let (slots, lines): (Vec<usize>, Vec<(kxmodel::P, kxmodel::P)>) = (0..doc.objects.len()).filter_map(|i| line_of(doc, i).map(|v| (i, ([v[0], v[1]], [v[2], v[3]])))).unzip();
        let joins = kxmodel::graph::gap_joins(&lines, pins_removed);
        if joins.is_empty() {
            return;
        }
        let doc = self.doc_mut(num).unwrap();
        let mut remove = Vec::new();
        for (i, j, (a, b)) in joins {
            set_line(doc, slots[i], [a[0], a[1], b[0], b[1]]);
            remove.push(slots[j]);
        }
        remove.sort();
        for j in remove.into_iter().rev() {
            doc.objects.remove(j);
        }
    }
}
