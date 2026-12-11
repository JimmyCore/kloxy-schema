//! Splitting terminal strips whose terminals stand in other paths.

use crate::project::rec_index;
use crate::session::xref::master_of;
use crate::session::Session;
use kxmodel::pathtags::PlaceKey;
use std::collections::{HashMap, HashSet};

/// Distance (pt) to the previous terminal from which terminals of a strip in another path are a block of their own. Below it
/// they belong to the block before: a terminal just across the path border does not make a strip of its own yet.
const STRIP_GAP: f64 = 50.0;

impl Session {
    /// Splits strips whose terminals without tag stand apart in other paths: per block the first terminal
    /// becomes the main terminal (see module description). The tag stays the same for now; the rule then gives each
    /// block its name and its numbers. Returns the number of new main terminals.
    pub(super) fn split_strips_by_path(&mut self, fixed: &HashSet<i64>, principle: &HashSet<i64>) -> usize {
        let Some(p) = self.project() else { return 0 };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        let place = |s: &crate::raw::Record| -> PlaceKey {
            let pge: i64 = s.get_str("pge").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            let col: i64 = s.get_str("lage").and_then(|l| l.split('.').nth(1).and_then(|c| c.trim().parse().ok())).unwrap_or(0);
            let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
            (page_num.get(&pge).copied().unwrap_or(0), col, pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0))
        };
        let mut members: HashMap<i64, Vec<(i64, PlaceKey)>> = HashMap::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            let kind = kind.trim();
            if !kind.ends_with("Kle_X") {
                continue;
            }
            let m = if kind.starts_with('M') { Some(rec_index(s)) } else { master_of(s) };
            if let Some(m) = m {
                members.entry(m).or_default().push((rec_index(s), place(s)));
            }
        }
        // per strip: blocks in reading order; (model, new main terminal, its other terminals)
        let mut plans: Vec<(i64, i64, Vec<i64>)> = Vec::new();
        let mut masters: Vec<i64> = members.keys().copied().collect();
        masters.sort();
        for m in masters {
            let Some(mr) = p.sym(m) else { continue };
            let is_master = mr.get_str("kind").is_some_and(|k| k.trim().starts_with('M'));
            let is_fixed = mr.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).is_some_and(|k| fixed.contains(&k));
            if !is_master || is_fixed {
                continue;
            }
            let mut v = members.remove(&m).unwrap_or_default();
            if v.len() < 2 || v.iter().any(|x| principle.contains(&x.1 .0) || x.1 .0 == 0) {
                continue;
            }
            v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            let mut blocks: Vec<Vec<i64>> = vec![vec![v[0].0]];
            let mut start = v[0].1;
            for w in v.windows(2) {
                let (a, b) = (w[0].1, w[1].1);
                let gap = ((a.3 - b.3).powi(2) + (a.2 - b.2).powi(2)).sqrt();
                if (b.0, b.1) != (start.0, start.1) && (b.0 != a.0 || gap > STRIP_GAP) {
                    blocks.push(Vec::new());
                    start = b;
                }
                blocks.last_mut().expect("mindestens ein Block").push(w[1].0);
            }
            for b in blocks.into_iter().filter(|b| !b.contains(&m)) {
                plans.push((m, b[0], b[1..].to_vec()));
            }
        }
        let mut n = 0;
        for (m, nm, rest) in plans {
            if !self.promote_terminal(nm, m) {
                continue;
            }
            n += 1;
            if let Some(p) = self.project_mut() {
                for s in rest {
                    if let Some(mut r) = p.sym(s).cloned() {
                        r.set("sym", &nm.to_string());
                        p.put_sym(r);
                    }
                }
            }
        }
        n
    }

    /// Makes the terminal `sub` a main terminal after the model of the main terminal `like`: in the project kind, sign and name,
    /// without a reference to a main terminal; on the sheet the graphic and copies of the texts tag and type, at the
    /// same place relative to the symbol.
    fn promote_terminal(&mut self, sub: i64, like: i64) -> bool {
        let Some((pm, om)) = self.locate_sym_slots(like) else { return false };
        let Some((ps, os)) = self.locate_sym_slots(sub) else { return false };
        let Some(dm) = self.doc(pm) else { return false };
        let Some(sm) = om.iter().copied().find(|i| dm.objects[*i].raw_kind() == "Symb") else { return false };
        let pt_m = dm.objects[sm].raw_nums("pt").unwrap_or_default();
        let kind_m = dm.objects[sm].rec.get_str("kind").unwrap_or_default();
        let ext_m = dm.objects[sm].raw_int("ext").and_then(|e| dm.ext(e)).cloned();
        let texts: Vec<crate::doc::Obj> = om.iter().map(|i| &dm.objects[*i]).filter(|o| o.raw_kind() == "sKen" || o.raw_kind() == "sTyp").cloned().collect();
        let Some(ds) = self.doc(ps) else { return false };
        let Some(ss) = os.iter().copied().find(|i| ds.objects[*i].raw_kind() == "Symb") else { return false };
        let Some(end) = os.iter().copied().filter(|i| ds.objects[*i].raw_kind() == "SEnd").max() else { return false };
        let beg = os.iter().copied().filter(|i| ds.objects[*i].raw_kind() == "SBeg").min();
        let pt_s = ds.objects[ss].raw_nums("pt").unwrap_or_default();
        if pt_m.len() < 2 || pt_s.len() < 2 {
            return false;
        }
        let (dx, dy) = (pt_s[0] - pt_m[0], pt_s[1] - pt_m[1]);
        // in the project
        {
            let Some(p) = self.project_mut() else { return false };
            let (Some(mr), Some(mut sr)) = (p.sym(like).cloned(), p.sym(sub).cloned()) else { return false };
            for key in ["kind", "sign", "name"] {
                if let Some(v) = mr.get_str(key) {
                    sr.set(key, v.trim());
                }
            }
            sr.remove("sym");
            p.put_sym(sr);
        }
        // on the sheet
        let Some(d) = self.doc_mut(ps) else { return false };
        if !kind_m.trim().is_empty() {
            d.objects[ss].rec.set("kind", kind_m.trim());
        }
        if let Some(e) = ext_m {
            let n = d.intern_ext(e);
            d.objects[ss].rec.set("ext", &n.to_string());
        }
        let mut bb: Option<[f64; 4]> = beg.and_then(|b| d.objects[b].raw_nums("bound")).filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]);
        for (k, mut o) in texts.into_iter().enumerate() {
            o.translate(dx, dy);
            o.rec.set("sym", &sub.to_string());
            if let Some(r) = o.raw_nums("rect").filter(|v| v.len() >= 4) {
                let b = bb.get_or_insert([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
                *b = [b[0].min(r[0]), b[1].min(r[1]), b[2].max(r[0] + r[2]), b[3].max(r[1] + r[3])];
            }
            d.objects.insert(end + k, o);
        }
        if let (Some(b), Some(bb)) = (beg, bb) {
            d.objects[b].raw_set_nums("bound", &[bb[0].floor(), bb[1].floor(), (bb[2] - bb[0]).ceil(), (bb[3] - bb[1]).ceil()]);
        }
        true
    }
}
