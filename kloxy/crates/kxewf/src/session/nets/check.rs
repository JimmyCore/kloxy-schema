//! The connection check: open ends, branches without a junction, short circuits and open pins.

use super::potentials::{is_break, switch_pair};
use super::*;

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

impl Session {
    /// Connection check over all pages ("Verbindungen prüfen").
    pub fn check_connections(&mut self) -> std::io::Result<Vec<Finding>> {
        let pot = self.potentials()?;
        let mut out: Vec<Finding> = Vec::new();
        let kinds = &pot.kinds;
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            // a principle diagram has pipes, no wires: nothing to check
            if self.is_principle_sheet(*n) {
                continue;
            }
            let g = &pot.graphs[n];
            let known = self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.get(n).filter(|(og, _)| Arc::ptr_eq(og, g)).map(|(_, c)| c.clone());
            let check = match known {
                Some(c) => c,
                None => {
                    let c = Arc::new(page_check(*n, g, &self.pages[n].doc));
                    self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.insert(*n, (g.clone(), c.clone()));
                    c
                }
            };
            out.extend(check.fixed.iter().cloned());
            // short circuit and open pins depend on the device kind (project file): filtered here
            let kind = |s: kxmodel::PlacementId| kinds.get(&s).map(|k| k.as_str()).unwrap_or("");
            let mut tags: HashMap<kxmodel::PlacementId, String> = HashMap::new();
            for c in &check.shorts {
                let k = kind(c.sym);
                if k.contains("Kle") || k.contains("Kab") || is_break(k) {
                    continue;
                }
                let tag = tags.entry(c.sym).or_insert_with(|| self.tag_of(c.sym, *n));
                out.push(Finding {
                    severity: Severity::Error,
                    page: *n,
                    objs: c.objs.clone(),
                    at: Some(c.at),
                    text: format!("Kurzschluss: {tag} {}–{} ist überbrückt (beide Anschlüsse auf derselben Leitung)", c.names.0, c.names.1),
                });
            }
            for c in &check.loose {
                if is_break(kind(c.sym)) {
                    continue;
                }
                let tag = tags.entry(c.sym).or_insert_with(|| self.tag_of(c.sym, *n));
                out.push(Finding { severity: Severity::Info, page: *n, objs: c.objs.clone(), at: Some(c.at), text: format!("Anschluss {} von {tag} ist nicht angeschlossen", c.names.0) });
            }
        }
        // checks of deleted pages drop out
        self.nets_cache.lock().unwrap_or_else(|e| e.into_inner()).checks.retain(|n, _| pot.graphs.contains_key(n));
        // different source potentials in one net (L1 with N, L1 with L2 …)
        let mut seen: HashSet<usize> = HashSet::new();
        for n in &nums {
            for k in 0..pot.graphs[n].nets.len() {
                let Some(&id) = pot.of_net.get(&(*n, k)) else { continue };
                if !seen.insert(id) {
                    continue;
                }
                let names: Vec<&String> =
                    pot.names.get(&id).map(|s| s.iter().filter(|x| crate::session::sim::source_side(x).is_some() || x.trim().to_ascii_uppercase().starts_with("PE")).collect()).unwrap_or_default();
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
        // project: interruption points without counterpart
        if let Some(p) = self.project() {
            let has_back: HashSet<i64> = p.symbols().filter_map(master_of).collect();
            // (a missing counterpart would make `p.sym` search linearly: all numbers once)
            let ids: HashSet<i64> = p.symbols().map(rec_index).collect();
            let mut list = Vec::new();
            for s in p.symbols() {
                let kind = s.get_str("kind").unwrap_or_default();
                let id = rec_index(s);
                if is_break(kind.trim()) && !master_of(s).is_some_and(|m| ids.contains(&m)) && !has_back.contains(&id) {
                    if let Some(page) = s.get_str("pge").and_then(|x| x.trim().parse().ok()).and_then(|i| p.page_by_index(i)).map(|pg| pg.num) {
                        list.push((page, id, s.get_str("ans").unwrap_or_default()));
                    }
                }
            }
            for (page, id, ans) in list {
                let objs = self.locate(crate::devices::placement_id(id)).map(|(_, o)| o).unwrap_or_default();
                out.push(Finding { severity: Severity::Warning, page, objs, at: None, text: format!("Unterbrechungsstelle {} ohne Gegenstück", ans.trim()) });
            }
        }
        out.sort_by(|a, b| (a.severity, a.page).cmp(&(b.severity, b.page)));
        Ok(out)
    }

    /// Tag of the placement `p` for messages ("-K1", or "Sym 12" when it has none).
    pub fn tag_of(&self, p: kxmodel::PlacementId, page: i64) -> String {
        self.tag_of_sym(p.as_i64(), page)
    }

    /// Tag of the device `d` as it stands on page `page`, in one line (`=plant` and `+place` only where they differ
    /// from the page); empty when the device does not exist.
    pub fn device_tag(&self, d: kxmodel::DeviceId, page: i64) -> String {
        self.project().and_then(|p| p.ken(d.as_i64())).map(|k| self.display_tag(k, page).replace('\n', "")).unwrap_or_default()
    }

    /// "-K1" (or "Sym 12") for messages.
    pub(crate) fn tag_of_sym(&self, sym: i64, page: i64) -> String {
        let p = match self.project() {
            Some(p) => p,
            None => return format!("Sym {sym}"),
        };
        let t = p
            .sym(sym)
            .and_then(|r| r.get_str("ken"))
            .and_then(|k| k.trim().parse::<i64>().ok())
            .and_then(|k| p.ken(k).cloned())
            .map(|k| self.display_tag(&k, page).replace('\n', ""))
            .unwrap_or_default();
        if t.is_empty() {
            format!("Sym {sym}")
        } else {
            t
        }
    }
}

/// A pin finding before the device kind is known: short circuit (two pins) or open pin.
#[derive(Clone, Debug)]
pub(super) struct PinCheck {
    sym: kxmodel::PlacementId,
    objs: Vec<ElementId>,
    at: [f64; 2],
    names: (String, String),
}

/// The connection check of a page, once per page net (so per page state).
#[derive(Clone, Debug, Default)]
pub(crate) struct PageCheck {
    /// findings that depend only on the page
    fixed: Vec<Finding>,
    shorts: Vec<PinCheck>,
    loose: Vec<PinCheck>,
}

/// Checks a page: open ends, branches without a junction, junctions, overlapping wires, plus the candidates for
/// short circuit and open pins.
pub(super) fn page_check(page: i64, g: &PageGraph, doc: &Doc) -> PageCheck {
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
    let marks: Vec<(Pt, Pt)> = doc
        .objects
        .iter()
        .filter(|o| o.raw_kind() == "Line")
        .filter_map(|o| o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| (key([v[0], v[1]]), key([v[2], v[3]]))))
        .filter(|(a, b)| a.0 != b.0 && a.1 != b.1)
        .collect();
    let on_mark = |p: Pt| marks.iter().any(|(a, b)| near_segment(p, *a, *b, 10.0));
    // rail that stops here: a horizontal wire that starts at an interruption point "from the page before"
    // may end free at the other end (last schematic page, `insert.net` sets no continuation there)
    let from_prev: HashSet<i64> =
        doc.objects.iter().filter(|o| o.raw_kind() == "Symb" && o.raw_get("kind").is_some_and(|k| k.trim().eq_ignore_ascii_case("lAbb_prv"))).filter_map(|o| o.raw_int("sym")).collect();
    let rail_end = |p: Pt, w: ElementId| {
        g.segs.iter().find(|s| s.id == w).is_some_and(|s| {
            let other = if s.a == p { s.b } else { s.a };
            s.a.1 == s.b.1 && g.pins.get(&other).is_some_and(|v| v.iter().any(|r| from_prev.contains(&r.sym.as_i64())))
        })
    };
    let mut reported: HashSet<Pt> = HashSet::new();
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
            reported.insert(*p);
        } else if wires.len() == 1 && !rail_end(*p, wires[0]) && g.net_of_obj.get(&wires[0]).map(|k| !g.nets[*k].pins.is_empty()).unwrap_or(false) {
            f(Severity::Warning, wires.clone(), Some(unkey(*p)), "Offenes Leitungsende".into());
        }
    }
    // dots that join nothing
    for (p, &i) in &g.dots {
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
    let mut per_sym: HashMap<kxmodel::PlacementId, Vec<(usize, &PinRef)>> = HashMap::new();
    for (k, net) in g.nets.iter().enumerate() {
        for p in &net.pins {
            per_sym.entry(p.sym).or_default().push((k, p));
        }
    }
    let mut syms: Vec<&kxmodel::PlacementId> = per_sym.keys().collect();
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
    let _ = reported;
    pc
}
