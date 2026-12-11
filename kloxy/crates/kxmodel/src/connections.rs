//! The connection check: open ends, branches without a junction, bridged contacts, open pins, different source
//! potentials in one net and interruption points without a counterpart. The same for every store: a store gives the
//! page graphs, the potentials and what only it can read (continuation marks, tags).

use crate::graph::{key, near_segment, on_segment, unkey, PageGraph, PinRef, Pt, Seg};
use crate::potentials::Potentials;
use crate::sim::source_side;
use crate::{ElementId, PlacementId};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// How serious a finding is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Severity {
    Error,
    Warning,
    Info,
}

/// One result of the connection check.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub severity: Severity,
    pub page: i64,
    /// objects concerned (to select)
    pub objs: Vec<ElementId>,
    /// place on the page (marker)
    pub at: Option<[f64; 2]>,
    pub text: String,
}

/// Connection names that belong to one switching path or coil:
/// 1–2, 3–4, 13–14, 21–22, 95–96, A1–A2 …
pub fn switch_pair(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_ascii_uppercase(), b.trim().to_ascii_uppercase());
    if (a == "A1" && b == "A2") || (a == "A2" && b == "A1") {
        return true;
    }
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(x), Ok(y)) => {
            let (lo, hi) = (x.min(y), x.max(y));
            hi == lo + 1 && lo % 2 == 1 && lo / 10 == hi / 10
        }
        _ => false,
    }
}

/// A pin finding before the device kind is known: short circuit (two pins) or open pin.
#[derive(Clone, Debug)]
pub struct PinCheck {
    sym: PlacementId,
    objs: Vec<ElementId>,
    at: [f64; 2],
    names: (String, String),
}

/// The connection check of a page, once per page net (so per page state).
#[derive(Clone, Debug, Default)]
pub struct PageCheck {
    /// findings that depend only on the page
    fixed: Vec<Finding>,
    shorts: Vec<PinCheck>,
    loose: Vec<PinCheck>,
}

/// What a page shows besides its nets that the check reads.
#[derive(Clone, Debug, Default)]
pub struct PageMarks {
    /// the slanted strokes of the continuation mark "//" (any slanted line): an end on one is open on purpose
    pub slashes: Vec<(Pt, Pt)>,
    /// symbols that point to the sheet before: a horizontal wire that starts there may end free at the other end
    pub from_before: HashSet<PlacementId>,
}

impl PageMarks {
    /// The slanted strokes among the wire pieces and the lines `lines` drawn besides.
    pub fn new(g: &PageGraph, lines: impl IntoIterator<Item = (Pt, Pt)>, from_before: HashSet<PlacementId>) -> PageMarks {
        let slashes = g.segs.iter().map(|s| (s.a, s.b)).chain(lines).filter(|(a, b)| a.0 != b.0 && a.1 != b.1).collect();
        PageMarks { slashes, from_before }
    }
}

/// Checks a page: open ends, branches without a junction, junctions, overlapping wires, plus the candidates for
/// short circuit and open pins.
pub fn page_check(page: i64, g: &PageGraph, marks: &PageMarks) -> PageCheck {
    let mut pc = PageCheck::default();
    let mut f = |sev: Severity, objs: Vec<ElementId>, at: Option<[f64; 2]>, text: String| pc.fixed.push(Finding { severity: sev, page, objs, at, text });
    // how many wire ends meet at each point
    let mut ends: HashMap<Pt, Vec<ElementId>> = HashMap::new();
    for &Seg { id: i, a, b, .. } in &g.segs {
        if a == b {
            f(Severity::Warning, vec![i], Some(unkey(a)), "Leitung ohne Länge".into());
            continue;
        }
        ends.entry(a).or_default().push(i);
        ends.entry(b).or_default().push(i);
    }
    // continuation mark "//": slanted strokes over the wire ends (the wire continues in the field). An end on it
    // is open on purpose and not a branch.
    let on_mark = |p: Pt| marks.slashes.iter().any(|(a, b)| near_segment(p, *a, *b, 10.0));
    // rail that stops here: a horizontal wire that starts at an interruption point "from the page before"
    // may end free at the other end (last schematic page, `insert.net` sets no continuation there)
    let rail_end = |p: Pt, w: ElementId| {
        g.segs.iter().find(|s| s.id == w).is_some_and(|s| {
            let other = if s.a == p { s.b } else { s.a };
            s.a.1 == s.b.1 && g.pins.get(&other).is_some_and(|v| v.iter().any(|r| marks.from_before.contains(&r.sym)))
        })
    };
    let mut end_keys: Vec<&Pt> = ends.keys().collect();
    end_keys.sort();
    for p in end_keys {
        let wires = &ends[p];
        if g.pins.contains_key(p) || g.dots.contains_key(p) || g.ports.contains_key(p) || on_mark(*p) {
            continue;
        }
        let through: Vec<&Seg> = g.segs.iter().filter(|s| on_segment(*p, s.a, s.b)).collect();
        // bundle view: single wires run into a thick collecting wire (lsize ≥ 2), without a branch
        if !through.is_empty() && through.iter().all(|s| s.width >= 1.9) {
            continue;
        }
        let middle: Vec<ElementId> = through.iter().map(|s| s.id).collect();
        let has_pins = |w: &ElementId| g.net_of_obj.get(w).map(|k| !g.nets[*k].pins.is_empty()).unwrap_or(false);
        if !middle.is_empty() && (wires.iter().any(has_pins) || middle.iter().any(has_pins)) {
            let mut objs = wires.clone();
            objs.extend(middle);
            f(Severity::Error, objs, Some(unkey(*p)), "Abzweig ohne Verbindungspunkt: die Leitung endet auf einer anderen, ist aber nicht verbunden".into());
        } else if wires.len() == 1 && !rail_end(*p, wires[0]) && g.net_of_obj.get(&wires[0]).map(|k| !g.nets[*k].pins.is_empty()).unwrap_or(false) {
            f(Severity::Warning, wires.clone(), Some(unkey(*p)), "Offenes Leitungsende".into());
        }
    }
    // dots that join nothing (in the order of their places)
    let mut dots: Vec<(&Pt, &ElementId)> = g.dots.iter().collect();
    dots.sort();
    for (p, &i) in dots {
        let branches = ends.get(p).map(|v| v.len()).unwrap_or(0) + g.segs.iter().filter(|s| on_segment(*p, s.a, s.b)).count() * 2;
        if branches == 0 {
            f(Severity::Warning, vec![i], Some(unkey(*p)), "Verbindungspunkt liegt auf keiner Leitung".into());
        } else if branches < 3 && !g.pins.contains_key(p) {
            f(Severity::Info, vec![i], Some(unkey(*p)), "Verbindungspunkt ohne Abzweig (überflüssig)".into());
        }
    }
    // overlapping wires on the same axis
    for (x, &Seg { id: i, a, b, .. }) in g.segs.iter().enumerate() {
        for &Seg { id: j, a: c, b: d, .. } in &g.segs[x + 1..] {
            let horiz = a.1 == b.1 && c.1 == d.1 && a.1 == c.1 && a.0 != b.0 && c.0 != d.0;
            let vert = a.0 == b.0 && c.0 == d.0 && a.0 == c.0 && a.1 != b.1 && c.1 != d.1;
            let ov = if horiz {
                a.0.max(b.0).min(c.0.max(d.0)) - a.0.min(b.0).max(c.0.min(d.0))
            } else if vert {
                a.1.max(b.1).min(c.1.max(d.1)) - a.1.min(b.1).max(c.1.min(d.1))
            } else {
                0
            };
            if ov > 0 {
                f(Severity::Warning, vec![i, j], Some(unkey(c)), "Leitungen liegen übereinander".into());
            }
        }
    }
    // device with two connections on the same net (bridged / short circuit)
    let mut per_sym: HashMap<PlacementId, Vec<(usize, &PinRef)>> = HashMap::new();
    for (k, net) in g.nets.iter().enumerate() {
        for p in &net.pins {
            per_sym.entry(p.sym).or_default().push((k, p));
        }
    }
    let mut syms: Vec<&PlacementId> = per_sym.keys().collect();
    syms.sort();
    for s in syms {
        let pins = &per_sym[s];
        for (x, (k1, p1)) in pins.iter().enumerate() {
            for (k2, p2) in &pins[x + 1..] {
                if k1 == k2 && key(p1.pt) != key(p2.pt) && !g.nets[*k1].wires.is_empty() && switch_pair(&p1.name, &p2.name) {
                    pc.shorts.push(PinCheck { sym: *s, objs: vec![p1.obj, p2.obj], at: p1.pt, names: (p1.name.clone(), p2.name.clone()) });
                }
            }
        }
    }
    // connections without wire (only devices that are wired elsewhere)
    for (k, net) in g.nets.iter().enumerate() {
        if !net.wires.is_empty() || net.pins.len() != 1 {
            continue;
        }
        let p = &net.pins[0];
        // the second side of a terminal (`sPnt`) may stay free
        if p.side {
            continue;
        }
        let wired = per_sym.get(&p.sym).map(|v| v.iter().any(|(k2, _)| *k2 != k && !g.nets[*k2].wires.is_empty())).unwrap_or(false);
        if wired {
            pc.loose.push(PinCheck { sym: p.sym, objs: vec![p.obj], at: p.pt, names: (p.name.clone(), String::new()) });
        }
    }
    pc
}

/// An interruption point without a counterpart: its page, the first connection name and its elements.
pub struct Unpaired {
    pub page: i64,
    pub name: String,
    pub objs: Vec<ElementId>,
}

/// Interruption points that neither point to a main symbol nor are pointed to, in the order of their ids.
pub fn unpaired_breaks(pot: &Potentials) -> Vec<PlacementId> {
    let has_back: HashSet<PlacementId> = pot.facts.values().filter_map(|f| f.master).collect();
    let mut ids: Vec<PlacementId> = pot.facts.iter().filter(|(id, f)| f.is_break() && !f.master.is_some_and(|m| pot.facts.contains_key(&m)) && !has_back.contains(id)).map(|(id, _)| *id).collect();
    ids.sort();
    ids
}

/// What a store tells the check besides the potentials.
pub struct Sources<'a> {
    /// the check of every page of the project, in page order (a principle diagram has an empty one)
    pub pages: Vec<(i64, Arc<PageCheck>)>,
    /// the tag a message names a placement by on a page ("-K1", "Sym 12")
    pub tag_of: &'a dyn Fn(PlacementId, i64) -> String,
    /// where an interruption point stands: its page, first connection name and elements
    pub place_of: &'a dyn Fn(PlacementId) -> Option<Unpaired>,
}

/// The findings over all pages, most serious first, then by page.
pub fn check(pot: &Potentials, src: &Sources) -> Vec<Finding> {
    let mut out: Vec<Finding> = Vec::new();
    let fact = |s: PlacementId| pot.fact(s).cloned().unwrap_or_default();
    for (n, check) in &src.pages {
        out.extend(check.fixed.iter().cloned());
        // short circuit and open pins depend on what the device is: filtered here
        let mut tags: HashMap<PlacementId, String> = HashMap::new();
        for c in &check.shorts {
            let f = fact(c.sym);
            if f.is_terminal() || f.is_core() || f.is_break() {
                continue;
            }
            let tag = tags.entry(c.sym).or_insert_with(|| (src.tag_of)(c.sym, *n));
            out.push(Finding {
                severity: Severity::Error,
                page: *n,
                objs: c.objs.clone(),
                at: Some(c.at),
                text: format!("Kurzschluss: {tag} {}–{} ist überbrückt (beide Anschlüsse auf derselben Leitung)", c.names.0, c.names.1),
            });
        }
        for c in &check.loose {
            if fact(c.sym).is_break() {
                continue;
            }
            let tag = tags.entry(c.sym).or_insert_with(|| (src.tag_of)(c.sym, *n));
            out.push(Finding { severity: Severity::Info, page: *n, objs: c.objs.clone(), at: Some(c.at), text: format!("Anschluss {} von {tag} ist nicht angeschlossen", c.names.0) });
        }
    }
    // different source potentials in one net (L1 with N, L1 with L2 …)
    let mut seen: HashSet<usize> = HashSet::new();
    for (n, _) in &src.pages {
        for k in 0..pot.graphs[n].nets.len() {
            let Some(&id) = pot.of_net.get(&(*n, k)) else { continue };
            if !seen.insert(id) {
                continue;
            }
            let names: Vec<&String> = pot.names.get(&id).map(|s| s.iter().filter(|x| source_side(x).is_some() || x.trim().to_ascii_uppercase().starts_with("PE")).collect()).unwrap_or_default();
            if names.len() >= 2 {
                let page = pot.pages_of(id).iter().next().copied().unwrap_or(*n);
                let objs = pot.objects_on(id, page);
                out.push(Finding {
                    severity: Severity::Error,
                    page,
                    objs,
                    at: None,
                    text: format!("Verschiedene Potentiale verbunden: {}", names.iter().map(|x| x.as_str()).collect::<Vec<_>>().join(" und ")),
                });
            }
        }
    }
    // interruption points without counterpart
    for id in unpaired_breaks(pot) {
        let Some(at) = (src.place_of)(id) else { continue };
        out.push(Finding { severity: Severity::Warning, page: at.page, objs: at.objs, at: None, text: format!("Unterbrechungsstelle {} ohne Gegenstück", at.name.trim()) });
    }
    out.sort_by(|a, b| (a.severity, a.page).cmp(&(b.severity, b.page)));
    out
}
