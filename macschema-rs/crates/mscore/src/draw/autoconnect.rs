//! Autoconnect: nach Verschieben oder Setzen eines Geräts gerade Leitungen von seinen freien Anschlüssen zu freien
//! Punkten in gerader Flucht vorschlagen. Enter (`auto.accept`) zieht sie als ein Rückgängig-Schritt, Esc oder jede
//! andere Änderung verwirft. Plan: `msproject::autoconnect`; Vorbild: `msedit::sheet::autoconnect`.

use crate::commands::CommandOut;
use crate::out::{no, out};
use crate::workspace::Workspace;
use msformat::draw::Prim;
use msformat::session::default_line_style;
use msformat::session::nets::{is_wire, page_graph};
use msproject::autoconnect::propose_links_with;
use msproject::geom::{dist, foot, prim_bbox, same};
use std::collections::HashSet;

type P = [f64; 2];

/// Längster Vorschlag in Punkten (etwa ein Drittel eines A3-Blatts).
const MAX_LEN: f64 = 400.0;
/// Längster Stich auf eine vorbeilaufende Leitung (Abzweig auf eine Schiene).
const FOOT_LEN: f64 = 160.0;
/// Ein Anschluss liegt auf einer Kante seines Rahmens, wenn er so nah daran ist.
const EDGE: f64 = 0.6;
/// Kennung des Geräts, das gerade gesetzt wird (es steht noch nicht auf dem Blatt).
const VIRTUAL: usize = usize::MAX;

/// Fusspunkte auf waagrechten und senkrechten Leitungen gerade vor den `sources` (ein Abzweig dorthin), höchstens `FOOT_LEN` weg.
fn rail_feet(sources: &[P], segs: &[[f64; 4]]) -> Vec<P> {
    let mut out = Vec::new();
    for s in sources {
        for w in segs {
            let (lo_x, hi_x, lo_y, hi_y) = (w[0].min(w[2]), w[0].max(w[2]), w[1].min(w[3]), w[1].max(w[3]));
            let foot = if (w[1] - w[3]).abs() < 0.01 && s[0] > lo_x + 0.01 && s[0] < hi_x - 0.01 {
                [s[0], w[1]]
            } else if (w[0] - w[2]).abs() < 0.01 && s[1] > lo_y + 0.01 && s[1] < hi_y - 0.01 {
                [w[0], s[1]]
            } else {
                continue;
            };
            let d = dist(foot, *s);
            if d > 0.01 && d <= FOOT_LEN {
                out.push(foot);
            }
        }
    }
    out
}

/// Ziele ausserhalb von `exclude`: freie Anschlüsse und offene Leitungsenden (ein Ende, an dem nichts sonst liegt).
fn free_targets(pins: &[(P, bool)], segs: &[[f64; 4]], exclude: &dyn Fn(P) -> bool) -> Vec<P> {
    let mut targets: Vec<P> = pins.iter().filter(|m| !m.1).map(|m| m.0).filter(|p| !exclude(*p)).collect();
    for s in segs {
        for p in [[s[0], s[1]], [s[2], s[3]]] {
            if exclude(p) {
                continue;
            }
            let ends = segs.iter().filter(|t| same([t[0], t[1]], p) || same([t[2], t[3]], p)).count();
            let through = segs.iter().any(|t| dist(foot(p, t), p) < 0.01 && !same([t[0], t[1]], p) && !same([t[2], t[3]], p));
            if ends != 1 || through || pins.iter().any(|m| same(m.0, p)) {
                continue;
            }
            targets.push(p);
        }
    }
    targets
}

/// Was die Regeln über das Blatt wissen müssen: zu welchem Gerät ein Anschluss gehört, der Rahmen jedes Geräts (nur Striche und
/// Flächen) und welche Geräte schon an einer Leitung hängen (über ihr Netz).
struct Rules {
    /// Anschluss → Gerät (Gruppe; `VIRTUAL` = das Gerät, das gerade gesetzt wird)
    pin_dev: Vec<(P, usize)>,
    /// Rahmen je Gerät
    frames: std::collections::HashMap<usize, [f64; 4]>,
    /// Leitungsstücke mit den Geräten, die an ihrem Netz hängen
    segs: Vec<([f64; 4], HashSet<usize>)>,
}

impl Rules {
    /// Geräte an `p`: der Anschluss dort und alle Geräte am Netz einer Leitung, die durch `p` geht oder dort endet.
    fn devs_at(&self, p: P) -> HashSet<usize> {
        let mut v: HashSet<usize> = self.pin_dev.iter().filter(|(q, _)| same(*q, p)).map(|(_, d)| *d).collect();
        for (s, devs) in &self.segs {
            if dist(foot(p, s), p) < 0.01 {
                v.extend(devs.iter().copied());
            }
        }
        v
    }

    /// Ein Anschluss auf einer Kante seines Rahmens verlässt das Gerät nur nach aussen (oben nach oben, links nach links …), nie
    /// längs der Kante (dort lägen die Nachbaranschlüsse: das wäre ein Kurzschluss).
    fn dir_ok(&self, p: P, q: P) -> bool {
        let Some((_, d)) = self.pin_dev.iter().find(|(r, _)| same(*r, p)) else { return true };
        let Some(f) = self.frames.get(d) else { return true };
        let (top, bottom, left, right) = ((p[1] - f[3]).abs() < EDGE, (p[1] - f[1]).abs() < EDGE, (p[0] - f[0]).abs() < EDGE, (p[0] - f[2]).abs() < EDGE);
        if !(top || bottom || left || right) {
            return true;
        }
        (top && q[1] > p[1] + 0.01) || (bottom && q[1] < p[1] - 0.01) || (left && q[0] < p[0] - 0.01) || (right && q[0] > p[0] + 0.01)
    }

    /// Ein Vorschlag von `s` nach `t` ist erlaubt: nach aussen aus beiden Anschlüssen, und er bringt nie zwei Anschlüsse desselben
    /// Geräts ins selbe Netz (kein Überbrücken eines Kontakts).
    fn ok(&self, s: P, t: P) -> bool {
        self.dir_ok(s, t) && self.dir_ok(t, s) && !self.ends_inside(s, t) && self.devs_at(s).is_disjoint(&self.devs_at(t))
    }

    /// Endet eine andere Leitung im Inneren der Strecke s–t? Dort setzte das Ziehen einen Verbindungspunkt (`auto_junctions`) und
    /// verbände eine unbeteiligte Leitung. Kreuzen ohne Ende dort ist erlaubt (kein Punkt).
    fn ends_inside(&self, s: P, t: P) -> bool {
        let seg = [s[0], s[1], t[0], t[1]];
        self.segs.iter().any(|(w, _)| {
            [[w[0], w[1]], [w[2], w[3]]].into_iter().any(|e| !same(e, s) && !same(e, t) && dist(foot(e, &seg), e) < 0.01)
        })
    }
}

/// Vorschläge von Quellen zu Zielen nach den Regeln, jeder Punkt höchstens einmal (Quelle und Ziel können dieselben Punkte sein).
fn links_once(sources: &[P], targets: &[P], obstacles: &[[f64; 4]], segs: &[[f64; 4]], all_pins: &[P], rules: &Rules) -> Vec<(P, P)> {
    let mut used: Vec<P> = Vec::new();
    let mut out = Vec::new();
    for (a, b) in propose_links_with(sources, targets, obstacles, segs, all_pins, MAX_LEN, &|s, t| rules.ok(s, t)) {
        if used.iter().any(|u| same(*u, a) || same(*u, b)) {
            continue;
        }
        used.push(a);
        used.push(b);
        out.push((a, b));
    }
    out
}

/// Offene Vorschläge: Blatt, Stand des Kerns, Leitungen (von, nach).
pub type AutoLinks = (i64, u64, Vec<(P, P)>);

impl Workspace {
    /// Gültige Vorschläge als Linienstücke (für die Anzeige); verfallen mit der nächsten Änderung.
    pub fn auto_links(&self) -> Option<(i64, Vec<[f64; 4]>)> {
        let (page, gen, links) = self.tool.auto.as_ref()?;
        if *gen != self.gen {
            return None;
        }
        Some((*page, links.iter().map(|(a, b)| [a[0], a[1], b[0], b[1]]).collect()))
    }

    /// Gerade Verbindungen von `sources` vorschlagen: zu freien Anschlüssen, offenen Leitungsenden und als Abzweig auf vorbeilaufende
    /// Leitungen; Ziele in `exclude` zählen nicht. `virt`: ein Gerät, das gerade gesetzt wird (Anschlüsse, Rahmen), es steht noch
    /// nicht auf dem Blatt. Eine Regel für Vorschau, Setzen, Verschieben und „Alles anschliessen“.
    pub(crate) fn plan_links(&mut self, page: i64, sources: &[P], exclude: &dyn Fn(P) -> bool, virt: Option<(&[P], [f64; 4])>) -> Vec<(P, P)> {
        if sources.is_empty() {
            return vec![];
        }
        let items = self.page_items(page);
        let pins = self.pin_marks(page);
        let Some(doc) = self.session.as_ref().and_then(|s| s.doc(page)) else { return vec![] };
        let groups = doc.groups();
        let group_of = |o: usize| groups.iter().position(|(a, b)| *a <= o && o <= *b);
        // Rahmen je Gerät (Striche und Flächen) und die Hindernisse
        let mut frames: std::collections::HashMap<usize, [f64; 4]> = Default::default();
        for it in items.iter() {
            let (Some(o), false) = (it.obj, matches!(it.prim, Prim::Text { .. })) else { continue };
            let Some(gi) = group_of(o) else { continue };
            let r = prim_bbox(&it.prim);
            if !r.iter().all(|v| v.is_finite()) {
                continue;
            }
            let f = frames.entry(gi).or_insert(r);
            *f = [f[0].min(r[0]), f[1].min(r[1]), f[2].max(r[2]), f[3].max(r[3])];
        }
        let mut obstacles = msproject::geom::device_frames(doc, &items);
        // Anschlüsse mit ihrem Gerät, Leitungen mit den Geräten an ihrem Netz
        let mut pin_dev: Vec<(P, usize)> = Vec::new();
        for (i, o) in doc.objects.iter().enumerate() {
            if o.kind() == "sAns" {
                if let (Some(v), Some(g)) = (o.nums("pt").filter(|v| v.len() >= 2), group_of(i)) {
                    pin_dev.push(([v[0], v[1]], g));
                }
            }
        }
        let graph = self.net_graph(page);
        let net_devs: Vec<HashSet<usize>> = graph.nets.iter().map(|n| n.pins.iter().filter_map(|p| group_of(p.obj)).collect()).collect();
        let mut wire_segs: Vec<([f64; 4], HashSet<usize>)> = Vec::new();
        for (i, o) in doc.objects.iter().enumerate() {
            if !is_wire(o) {
                continue;
            }
            if let Some(v) = o.nums("line").filter(|v| v.len() >= 4) {
                let devs = graph.net_of_obj.get(&i).and_then(|k| net_devs.get(*k)).cloned().unwrap_or_default();
                wire_segs.push(([v[0], v[1], v[2], v[3]], devs));
            }
        }
        let mut all_pins: Vec<P> = pins.iter().map(|m| m.0).collect();
        if let Some((vp, vf)) = virt {
            pin_dev.extend(vp.iter().map(|p| (*p, VIRTUAL)));
            frames.insert(VIRTUAL, vf);
            obstacles.push(vf);
            all_pins.extend_from_slice(vp);
        }
        let rules = Rules { pin_dev, frames, segs: wire_segs };
        let segs = self.session.as_ref().map(|s| s.wire_segments(page)).unwrap_or_default();
        let mut targets = free_targets(&pins, &segs, exclude);
        targets.extend(rail_feet(sources, &segs).into_iter().filter(|p| !exclude(*p)));
        targets.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        targets.dedup_by(|a, b| same(*a, *b));
        links_once(sources, &targets, &obstacles, &segs, &all_pins, &rules)
    }

    /// Netzgraph des Blatts (einmal je Stand gebaut: auf einem grossen Blatt kostet er einige Millisekunden).
    pub(crate) fn net_graph(&self, page: i64) -> std::rc::Rc<msformat::session::nets::PageGraph> {
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((p, g, graph)) = self.net_cache.borrow().as_ref() {
            if *p == page && *g == gen {
                return graph.clone();
            }
        }
        let graph = std::rc::Rc::new(self.session.as_ref().and_then(|s| s.doc(page)).map(page_graph).unwrap_or_default());
        *self.net_cache.borrow_mut() = Some((page, gen, graph.clone()));
        graph
    }

    /// Sucht Vorschläge für die freien Anschlüsse der Auswahl (nach einer Änderung auf `page` aufrufen).
    pub fn propose_autoconnect(&mut self, page: i64) {
        self.tool.auto = None;
        if self.selection.is_empty() || self.sel_page != page || self.proposal_open() {
            return;
        }
        let pins = self.pin_marks(page);
        let Some(doc) = self.session.as_ref().and_then(|s| s.doc(page)) else { return };
        // freie Anschlüsse der gewählten Objekte; Ziele nicht an der Auswahl selbst
        let sel: HashSet<usize> = self.selection.iter().copied().collect();
        let own: Vec<P> = doc.objects.iter().enumerate().filter(|(i, o)| sel.contains(i) && o.kind() == "sAns").filter_map(|(_, o)| o.nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])).collect();
        let sources: Vec<P> = pins.iter().filter(|m| !m.1 && own.iter().any(|q| same(*q, m.0))).map(|m| m.0).collect();
        let exclude = |p: P| own.iter().any(|q| same(*q, p));
        let links = self.plan_links(page, &sources, &exclude, None);
        if !links.is_empty() {
            self.set_message(format!("{} Verbindung(en) vorgeschlagen – Enter zieht sie, Esc verwirft.", links.len()));
            self.tool.auto = Some((page, self.gen, links));
        }
    }

    /// Alles anschliessen: gerade Verbindungen für alle freien Anschlüsse des Blatts vorschlagen. Enter zieht sie (`auto.accept`),
    /// Esc verwirft. Liefert die Zahl.
    pub fn propose_page(&mut self, page: i64) -> usize {
        self.tool.auto = None;
        if self.proposal_open() {
            return 0;
        }
        let sources: Vec<P> = self.pin_marks(page).into_iter().filter(|m| !m.1).map(|m| m.0).collect();
        let links = self.plan_links(page, &sources, &|_| false, None);
        let n = links.len();
        if n > 0 {
            self.tool.auto = Some((page, self.gen, links));
        }
        n
    }
}

/// Befehl `auto.page` (Strg+Umschalt+W, „Alles anschliessen“): Vorschläge für das ganze Blatt.
pub fn propose_page_cmd(w: &mut Workspace) -> CommandOut {
    if !w.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    // das gezeigte Blatt (die Oberfläche meldet es vor jedem Befehl), sonst das der Auswahl
    let page = if w.session.as_ref().and_then(|s| s.doc(w.view_page)).is_some() { w.view_page } else { w.sel_page };
    match w.propose_page(page) {
        0 => no(w, "Alles anschliessen: keine geraden Verbindungen gefunden (freie Anschlüsse ohne Gegenstück in Flucht)."),
        n => out(w, true, format!("Alles anschliessen: {n} Verbindung(en) vorgeschlagen – Enter zieht sie, Esc verwirft."), vec![]),
    }
}

/// Befehl `auto.accept` (Enter): die vorgeschlagenen Leitungen ziehen.
pub fn accept(w: &mut Workspace) -> CommandOut {
    let fail = |w: &Workspace, m: &str| no(w, m);
    let Some((page, gen, links)) = w.tool.auto.take() else { return fail(w, "Keine Verbindungen vorgeschlagen.") };
    if gen != w.gen {
        return fail(w, "Das Blatt hat sich geändert, die Vorschläge sind verfallen.");
    }
    w.checkpoint();
    let s = w.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
    let mut new = Vec::new();
    for (a, b) in &links {
        new.extend(s.add_line(page, *a, *b, &default_line_style()));
    }
    if new.is_empty() {
        w.drop_checkpoint();
        return fail(w, "Es konnte keine Verbindung gezogen werden.");
    }
    s.auto_junctions(page, &new);
    w.touch(page);
    out(w, true, format!("{} Verbindung(en) gezogen.", links.len()), vec![page])
}
