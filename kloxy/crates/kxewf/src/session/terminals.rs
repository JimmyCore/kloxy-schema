//! "Klemmenplan neu aufbauen": computes `kab`/`ext`/`int` of every
//! KLEMMEN entry by following the wires on the terminal's page.
//!
//! Entry format: `kle <Sym> <c>`, `kab <Sym> <c>`, `ext <Sym> <c>`,
//! `int <Sym> <c>` (`c` = index of the connection among the symbol's `ans`).
//! Rule (checked against EWF's own entries, see tests/it/listen/klemmen.rs):
//! * `int` = first device connection reached from the terminal going up,
//!   `ext` = going down (cabinet above, field below);
//! * cable cores (`…Kab_…`) on the way are passed through; the one below
//!   the terminal is `kab`;
//! * wires are `Obj Line`; wire ends meeting each other or a device
//!   connection connect; an end on the middle of a wire connects only at a
//!   junction dot (`Obj Point`);
//! * the field side (`ext`) is the side with the cable (default: below).
//!
//! 26 of the 31 entries of the sample are reproduced; the other 5 are
//! inconsistent in EWF's own data (two terminals on the same core and
//! connection, a PE terminal pointing to a fuse pin) or ambiguous on rails.

use super::Session;
use crate::doc::Doc;
use crate::project::rec_index;
use std::collections::{HashMap, HashSet, VecDeque};

type Pt = (i64, i64);

/// The key of a point, held to a range in which key differences cannot overflow (`kxmodel::graph::key`).
fn key(p: [f64; 2]) -> Pt {
    kxmodel::graph::key(p)
}

/// A device connection on a page: (Sym id, connection index, kind).
#[derive(Clone, Debug)]
struct Pin {
    sym: i64,
    idx: usize,
    kind: String,
}

struct Graph {
    adj: HashMap<Pt, Vec<Pt>>,
    pins: HashMap<Pt, Vec<Pin>>,
}

fn on_segment(p: Pt, a: Pt, b: Pt) -> bool {
    if a.0 == b.0 && p.0 == a.0 {
        return p.1 > a.1.min(b.1) && p.1 < a.1.max(b.1);
    }
    if a.1 == b.1 && p.1 == a.1 {
        return p.0 > a.0.min(b.0) && p.0 < a.0.max(b.0);
    }
    false
}

fn build(doc: &Doc, kinds: &HashMap<i64, String>) -> Graph {
    // connections of every placed symbol, in object order per Sym
    let mut pins: HashMap<Pt, Vec<Pin>> = HashMap::new();
    let mut count: HashMap<i64, usize> = HashMap::new();
    for o in &doc.objects {
        if o.raw_kind() != "sAns" {
            continue;
        }
        let (Some(s), Some(p)) = (o.raw_int("sym").filter(|s| *s > 0), o.raw_nums("pt").filter(|v| v.len() >= 2)) else { continue };
        let i = count.entry(s).or_default();
        pins.entry(key([p[0], p[1]])).or_default().push(Pin { sym: s, idx: *i, kind: kinds.get(&s).cloned().unwrap_or_default() });
        *i += 1;
    }
    let segs: Vec<(Pt, Pt)> = doc
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| (key([v[0], v[1]]), key([v[2], v[3]]))))
        .filter(|(a, b)| a != b)
        .collect();
    // A wire end on the middle of another wire connects only where a
    // junction dot (`Point`) is drawn; device connections always split.
    let dots: HashSet<Pt> = doc.objects.iter().filter(|o| o.raw_kind() == "Point").filter_map(|o| o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| key([v[0], v[1]]))).collect();
    let mut cut_set: HashSet<Pt> = pins.keys().copied().collect();
    cut_set.extend(dots.iter().copied());
    let mut adj: HashMap<Pt, Vec<Pt>> = HashMap::new();
    for (a, b) in segs {
        let mut pts: Vec<Pt> = cut_set.iter().copied().filter(|p| on_segment(*p, a, b)).collect();
        pts.push(a);
        pts.push(b);
        pts.sort_by_key(|p| (p.0 - a.0).abs() + (p.1 - a.1).abs());
        pts.dedup();
        for w in pts.windows(2) {
            adj.entry(w[0]).or_default().push(w[1]);
            adj.entry(w[1]).or_default().push(w[0]);
        }
    }
    Graph { adj, pins }
}

fn is_cable(kind: &str) -> bool {
    kind.contains("Kab")
}

/// Follows the wires from `start` into direction `up` (first step only)
/// and returns (cables passed, first device connection).
fn trace(g: &Graph, start: Pt, up: bool, own: i64) -> (Vec<Pin>, Option<Pin>) {
    let mut seen: HashSet<Pt> = HashSet::new();
    seen.insert(start);
    let mut q: VecDeque<(Pt, Vec<Pin>)> = VecDeque::new();
    for n in g.adj.get(&start).into_iter().flatten() {
        let goes_up = n.1 > start.1;
        let goes_down = n.1 < start.1;
        if (up && goes_up) || (!up && goes_down) {
            q.push_back((*n, Vec::new()));
        }
    }
    while let Some((p, cables)) = q.pop_front() {
        if !seen.insert(p) {
            continue;
        }
        let mut cables = cables;
        if let Some(ps) = g.pins.get(&p) {
            let mut device = None;
            for pin in ps.iter().filter(|pin| pin.sym != own) {
                if is_cable(&pin.kind) {
                    cables.push(pin.clone());
                } else if device.is_none() {
                    device = Some(pin.clone());
                }
            }
            if device.is_some() {
                return (cables, device);
            }
        }
        for n in g.adj.get(&p).into_iter().flatten() {
            if !seen.contains(n) {
                q.push_back((*n, cables.clone()));
            }
        }
    }
    (Vec::new(), None)
}

/// Result for one terminal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TerminalLinks {
    /// cable core on the field side
    pub kab: Option<(i64, usize)>,
    pub ext: Option<(i64, usize)>,
    pub int: Option<(i64, usize)>,
}

impl Session {
    /// Computes the links of all terminals (by terminal Sym id), loading the pages with terminals first.
    pub fn compute_terminal_links(&mut self) -> std::io::Result<HashMap<i64, TerminalLinks>> {
        self.load_terminal_pages()?;
        Ok(self.terminal_links())
    }

    /// Loads the pages with terminals, so `terminal_links` sees all of them.
    pub fn load_terminal_pages(&mut self) -> std::io::Result<()> {
        for (_, num) in self.terminal_syms() {
            self.ensure_loaded(num)?;
        }
        Ok(())
    }

    /// Terminal symbols of the project with the page they are on (Sym id, page number).
    fn terminal_syms(&self) -> Vec<(i64, i64)> {
        let Some(p) = self.project() else { return Vec::new() };
        let page_of: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        p.symbols()
            .filter(|r| r.get_str("kind").map(|k| k.contains("Kle_X")).unwrap_or(false))
            .filter_map(|r| Some((rec_index(r), *page_of.get(&r.get_str("pge")?.trim().parse::<i64>().ok()?)?)))
            .collect()
    }

    /// The links of the terminals on the loaded pages, traced along the wiring as it is drawn now: the inner and outer
    /// target and the cable core on the field side.
    pub fn terminal_links(&self) -> HashMap<i64, TerminalLinks> {
        let Some(p) = self.project() else { return HashMap::new() };
        let kinds: HashMap<i64, String> = p.symbols().map(|r| (rec_index(r), r.get_str("kind").unwrap_or_default().trim().to_string())).collect();
        let mut out = HashMap::new();
        let mut graphs: HashMap<i64, Graph> = HashMap::new();
        for (sym, num) in self.terminal_syms() {
            let Some(page) = self.pages.get(&num) else { continue };
            let g = graphs.entry(num).or_insert_with(|| build(&page.doc, &kinds));
            let Some(pt) = page.doc.objects.iter().find(|o| o.raw_kind() == "sAns" && o.raw_int("sym") == Some(sym)).and_then(|o| o.raw_nums("pt")) else { continue };
            let start = key([pt[0], pt[1]]);
            let up = trace(g, start, true, sym);
            let down = trace(g, start, false, sym);
            // the field side is the one with the cable (default: below)
            let (ext, int) = if up.0.is_empty() || !down.0.is_empty() { (down, up) } else { (up, down) };
            out.insert(sym, TerminalLinks { kab: ext.0.first().map(|c| (c.sym, c.idx)), ext: ext.1.map(|d| (d.sym, d.idx)), int: int.1.map(|d| (d.sym, d.idx)) });
        }
        out
    }

    /// Rewrites `kab`/`ext`/`int` of all KLEMMEN entries. Entries without a
    /// result keep their values. Returns the number of changed entries.
    pub fn rebuild_terminal_plan(&mut self) -> std::io::Result<usize> {
        let links = self.compute_terminal_links()?;
        let Some(p) = self.project_mut() else { return Ok(0) };
        let Some(sec) = p.main_mut().section_mut("KLEMMEN") else { return Ok(0) };
        let mut changed = 0;
        for r in sec.records_mut() {
            let Some(t) = r.get("kle").map(|l| crate::num::parse_nums(l.value())).and_then(|v| v.first().map(|x| *x as i64)) else { continue };
            let Some(l) = links.get(&t) else { continue };
            let before = r.clone();
            for (k, v) in [("kab", l.kab), ("ext", l.ext), ("int", l.int)] {
                match v {
                    Some((s, c)) => r.set_ordered(k, &format!("{s} {c}"), &["kle", "kab", "ext", "int"]),
                    None => r.remove(k),
                }
            }
            if *r != before {
                changed += 1;
            }
        }
        if changed > 0 {
            p.mark_modified();
        }
        Ok(changed)
    }
}
