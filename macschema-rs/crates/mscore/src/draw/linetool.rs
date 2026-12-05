//! Leitungswerkzeug und Hover, Etappe 4 (docs/zeichnen-komfort-plan.md):
//!
//! - die Marken der Leitungsvorschau (Verbindungspunkt, Ende am Anschluss, Start, Kreuzung): sie kommen aus derselben Regel
//!   wie das Zeichnen (`msformat::session::nets::plan_wires_on`, die Regel hinter `add_wire`), die Vorschau ist also genau der Klick;
//! - Rückschritt (Backspace) nimmt das letzte Stück der laufenden Leitung zurück, Doppelklick beendet sie;
//! - Fortsetzen am Ende einer Leitung übernimmt deren Stil;
//! - Hover im Auswahl-Werkzeug: Enden der Leitung, Anschlüsse des Geräts (offen oder belegt) und eine Zeile Auskunft.
//!
//! Die Oberfläche zeichnet nur, was hier herauskommt.

use crate::draw::snap::SnapKind;
use crate::draw::tools::InputOut;
use crate::workspace::Workspace;
use msformat::draw::P;
use msformat::model::{Slot, Sym};
use msformat::session::nets::{plan_wires_on, wire_geometry, PageGraph};
use msformat::style::Style;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

/// Eine Marke im Bild: Ort und Art. Arten der Leitungsvorschau: `dot` (Verbindungspunkt wird gesetzt), `end` (die Leitung
/// endet hier am Anschluss), `start` (Anfang der laufenden Leitung), `cross` (kreuzt eine andere ohne Verbindung). Arten des
/// Hovers: `end_open`, `end_joined` (Leitungsende), `pin_open`, `pin_joined` (Geräteanschluss).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct LineMark {
    pub p: P,
    pub kind: &'static str,
}

/// Zuletzt berechnete Hover-Auskunft: Blatt, Stand, Objekte, Marken, Text.
pub(crate) type HoverCache = RefCell<Option<(i64, u64, Vec<usize>, Vec<LineMark>, Option<String>)>>;

/// Zwischenspeicher der Leitungsgeometrie: Blatt → (Änderungszähler, Zahl der Objekte, Geometrie ohne Netze).
pub(crate) type GeomCache = RefCell<HashMap<i64, (u64, usize, Rc<PageGraph>)>>;

/// Gleiche Stelle (auf eine Millionstel Blatteinheit).
fn same(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

impl Workspace {
    /// Leitungen, Verbindungspunkte und Anschlüsse des Blatts ohne Netze (einmal je Stand gebaut wie der Fangindex).
    pub(crate) fn wire_geom(&self, page: i64) -> Option<Rc<PageGraph>> {
        let doc = self.session.as_ref().and_then(|s| s.doc(page))?;
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((g, n, geom)) = self.geom_cache.borrow().get(&page) {
            if *g == gen && *n == doc.objects.len() {
                return Some(geom.clone());
            }
        }
        let geom = Rc::new(wire_geometry(doc));
        let mut cache = self.geom_cache.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(page, (gen, doc.objects.len(), geom.clone()));
        Some(geom)
    }

    /// Marken der Leitungsvorschau für die Stücke `segs` auf Blatt `page`: Start der laufenden Leitung, Verbindungspunkte, die
    /// das Zeichnen setzt, Kreuzungen ohne Verbindung und das Ende am Anschluss (`on_pin`).
    pub(crate) fn line_marks(&self, page: i64, segs: &[[f64; 4]], on_pin: bool) -> Vec<LineMark> {
        let mut v = Vec::new();
        if let Some((bp, p)) = self.tool.line_begin {
            if bp == page {
                v.push(LineMark { p, kind: "start" });
            }
        }
        if segs.is_empty() {
            return v;
        }
        if let (Some(g), Some(n)) = (self.wire_geom(page), self.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.objects.len())) {
            let plan = plan_wires_on(&g, n, segs, crate::base::settings::auto_dots());
            v.extend(plan.dots.into_iter().map(|p| LineMark { p, kind: "dot" }));
            v.extend(plan.crossings.into_iter().map(|p| LineMark { p, kind: "cross" }));
        }
        if on_pin {
            if let Some(last) = segs.last() {
                v.push(LineMark { p: [last[2], last[3]], kind: "end" });
            }
        }
        v
    }

    /// Stil für die Fortsetzung einer Leitung, die an `p` beginnt: der Stil der Leitung, die dort endet (`End`) oder auf der
    /// der Punkt liegt (`OnLine`, Abzweig). `None` für alles andere (Anschluss, Raster): dann gilt der Standardstil.
    pub(crate) fn wire_style_at(&self, page: i64, p: P, kind: SnapKind) -> Option<Style> {
        if !matches!(kind, SnapKind::End | SnapKind::OnLine) {
            return None;
        }
        let s = self.session.as_ref()?;
        let (doc, m) = (s.doc(page)?, s.model(page)?);
        for w in &m.wires {
            let (a, b) = (w.a, w.b);
            let hit = match kind {
                SnapKind::End => same(a, p) || same(b, p),
                _ => on_inside(a, b, p),
            };
            if hit {
                return Some(doc.objects[w.id.slot_in(&m)].style.clone());
            }
        }
        None
    }

    /// Das letzte gesetzte Stück der laufenden Leitung zurücknehmen (Backspace bei leerer Längeneingabe). Die Leitung läuft vom
    /// vorherigen Punkt weiter; ist nichts mehr zurückzunehmen, fällt der Startpunkt weg. Ein Rückgängig-Schritt je Stück.
    pub(crate) fn line_back(&mut self, out: &mut InputOut) {
        let Some((page, _)) = self.tool.line_from else { return };
        out.page = page;
        let top = self.step_mark();
        let had_pieces = !self.tool.line_trail.is_empty();
        match self.tool.line_trail.last().copied() {
            // der oberste Rückgängig-Schritt ist noch unser Stück (nichts anderes hat sich dazwischen geändert)
            Some((tp, prev, id)) if tp == page && id == top => {
                self.tool.line_trail.pop();
                if self.undo() {
                    self.tool.line_from = Some((page, prev));
                    out.snap = Some(prev);
                    out.committed = Some(self.gen);
                    self.set_message("Letztes Stück zurückgenommen");
                    return;
                }
            }
            _ => {}
        }
        self.end_line();
        self.set_message(if had_pieces { "Leitung beendet: seitdem hat sich etwas anderes geändert" } else { "Startpunkt entfernt" });
    }

    /// Ein Klick der laufenden Leitung merken (roher Zeigerort, Nummer des angelegten Rückgängig-Schritts oder 0); nur die letzten zwei zählen.
    pub(crate) fn note_down(&mut self, raw: P, step: u64) {
        self.tool.line_downs.push((raw, step));
        if self.tool.line_downs.len() > 2 {
            self.tool.line_downs.remove(0);
        }
    }

    /// Doppelklick: die Oberfläche meldet ihn nach dem zweiten Klick. Hat dieser Klick, ein paar Pixel neben dem ersten, einen eigenen
    /// Punkt gesetzt (der Fang sprang auf einen anderen Rasterpunkt), wird dieses Stück wieder zurückgenommen, ohne Eintrag in der
    /// Wiederholen-Liste: die Leitung endet am Punkt des ersten Klicks. Nur wenn beide Klicks Stücke gesetzt haben und seitdem
    /// nichts anderes geschah (der oberste Rückgängig-Schritt ist der des zweiten Klicks).
    pub(crate) fn drop_double_piece(&mut self, tol: f64, out: &mut InputOut) {
        let &[(r0, s0), (r1, s1)] = self.tool.line_downs.as_slice() else { return };
        if s0 == 0 || s1 == 0 || (r1[0] - r0[0]).hypot(r1[1] - r0[1]) > tol {
            return;
        }
        let Some((page, _)) = self.tool.line_from else { return };
        match self.tool.line_trail.last().copied() {
            Some((tp, _, id)) if tp == page && id == s1 && self.step_mark() == s1 => {
                self.tool.line_trail.pop();
                if self.undo_discard() {
                    out.committed = Some(self.gen);
                }
            }
            _ => {}
        }
    }

    /// Die laufende Leitung ist zu Ende (ohne etwas zu verwerfen): Start, Spur und Stil gehen.
    pub(crate) fn end_line(&mut self) {
        self.tool.line_from = None;
        self.tool.line_begin = None;
        self.tool.line_style = None;
        self.tool.line_trail.clear();
        self.tool.line_downs.clear();
        self.tool.acquired.clear();
    }

    /// Auskunft zum Hover im Auswahl-Werkzeug: Marken (Enden der Leitung, Anschlüsse des Geräts) und eine Zeile Text.
    /// Die Antwort bleibt, solange Blatt, Stand und Objekte gleich sind (der Zeiger wandert über dasselbe Objekt).
    pub(crate) fn hover_info(&self, page: i64, ids: &[usize]) -> (Vec<LineMark>, Option<String>) {
        // eine Gruppe von mehr als ein paar Hundert Objekten ist kein Gerät und keine Leitung
        if ids.is_empty() || ids.len() > 400 {
            return (vec![], None);
        }
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((p, g, i, marks, text)) = self.hover_cache.borrow().as_ref() {
            if *p == page && *g == gen && i.as_slice() == ids {
                return (marks.clone(), text.clone());
            }
        }
        let (marks, text) = self.hover_compute(page, ids);
        *self.hover_cache.borrow_mut() = Some((page, gen, ids.to_vec(), marks.clone(), text.clone()));
        (marks, text)
    }

    fn hover_compute(&self, page: i64, ids: &[usize]) -> (Vec<LineMark>, Option<String>) {
        let (Some(m), Some(g)) = (self.session.as_ref().and_then(|s| s.model(page)), self.wire_geom(page)) else { return (vec![], None) };
        let mut marks = Vec::new();
        // eine Leitung oder ein Leitungszug: die Enden des Zugs (Punkte, die nur ein Stück des Zugs berühren), offen oder verbunden
        // (ein weiteres Leitungsende, ein Punkt oder ein Anschluss darauf), und die Länge
        let segs: Vec<[f64; 4]> = ids
            .iter()
            .filter_map(|i| match m.what(i.eid(&m)) {
                kxmodel::What::Wire(k) => m.wires.get(*k).map(|w| [w.a[0], w.a[1], w.b[0], w.b[1]]),
                _ => None,
            })
            .collect();
        if !segs.is_empty() && segs.len() == ids.len() {
            let mut open = 0;
            let mut len = 0.0;
            for s in &segs {
                len += ((s[2] - s[0]).powi(2) + (s[3] - s[1]).powi(2)).sqrt();
                for p in [[s[0], s[1]], [s[2], s[3]]] {
                    let in_chain = segs.iter().filter(|t| same([t[0], t[1]], p) || same([t[2], t[3]], p)).count();
                    if in_chain > 1 {
                        continue;
                    }
                    // auch ein T ohne Punkt (das Ende liegt mitten auf einer anderen Leitung) ist verbunden
                    let joined = g.wire_ends_at(p) > 1 || g.has_dot(p) || g.pins_at(p) > 0 || g.wires_through(p) > 0;
                    open += !joined as usize;
                    marks.push(LineMark { p, kind: if joined { "end_joined" } else { "end_open" } });
                }
            }
            let text = format!("Leitung, {} pt{}", msformat::num::fmt_num((len * 10.0).round() / 10.0), if open > 0 { ", offenes Ende" } else { "" });
            return (marks, Some(text));
        }
        // ein Gerät: Anschlüsse (belegt, wenn eine Leitung sie berührt oder ein zweiter Anschluss darauf liegt) und Kennzeichen
        let (mut pins, mut joined, mut tag) = (0usize, 0usize, String::new());
        let mut syms: std::collections::BTreeSet<i64> = Default::default();
        for id in ids {
            let Some(d) = m.device_of(id.eid(&m)) else { continue };
            match m.what(id.eid(&m)) {
                kxmodel::What::Device { part: kxmodel::DevPart::Text(kxmodel::Field::Pin), .. } => {
                    let Some(pin) = d.pins.iter().find(|p| p.id == id.eid(&m)) else { continue };
                    let p = pin.at;
                    // der Anschluss selbst steht im Graphen, wenn er zu einem Symbol gehört (er trägt den Verweis seines Geräts)
                    let sym = d.device.map(|x| x.sym()).filter(|s| *s > 0);
                    let own = sym.is_some() as usize;
                    syms.extend(sym);
                    let conn = g.wire_ends_at(p) + g.wires_through(p) > 0 || g.pins_at(p) > own;
                    pins += 1;
                    joined += conn as usize;
                    marks.push(LineMark { p, kind: if conn { "pin_joined" } else { "pin_open" } });
                }
                kxmodel::What::Device { part: kxmodel::DevPart::Text(kxmodel::Field::Tag), .. } if tag.is_empty() => tag = d.tag(),
                _ => {}
            }
        }
        if pins == 0 {
            return (vec![], None);
        }
        // eine Gruppe mehrerer Geräte trägt kein einzelnes Kennzeichen
        let name = if syms.len() > 1 {
            format!("{} Geräte", syms.len())
        } else if tag.is_empty() {
            "Gerät".to_string()
        } else {
            tag
        };
        (marks, Some(format!("{name}, {joined} von {pins} Anschlüssen belegt")))
    }

    /// Das nächste wählbare Objekt, das keine Leitung ist, höchstens `reach` weg: Objekt und Abstand. `texts`: auch Texte zählen
    /// (Kennzeichen, Anschlussnamen; für Klick und Hover), sonst nur Striche und Flächen (Anschlüsse eines Geräts im
    /// Leitungswerkzeug). Erst der Abstand, dann die Art: die teure Prüfung nur für Kandidaten in Reichweite.
    pub(crate) fn device_near(&mut self, page: i64, p: P, reach: f64, texts: bool) -> Option<(usize, f64)> {
        let items = self.page_items(page);
        let m = self.session.as_ref().and_then(|s| s.model(page))?;
        let ok = self.selectable(page);
        let mut best: Option<(usize, f64)> = None;
        for it in items.iter() {
            let Some(o) = it.obj else { continue };
            if !texts && !matches!(it.prim, msformat::draw::Prim::Path { .. }) {
                continue;
            }
            let d = crate::base::geometry::prim_dist(&it.prim, p);
            if d > reach || best.is_some_and(|b| d >= b.1) {
                continue;
            }
            // Leitungen und Verbindungspunkte zählen nicht: auf einem Abzweig gilt die Leitung (ein Punkt allein liesse sich
            // sonst von ihr wegziehen)
            if ok(o) && m.has(o.eid(&m)) && !m.is_line(o.eid(&m)) && !matches!(m.what(o.eid(&m)), kxmodel::What::Junction(_)) {
                best = Some((o, d));
            }
        }
        best
    }

    /// Leitungswerkzeug: die Anschlüsse des Geräts nahe dem Zeiger (offen oder belegt), schon bevor der Fang einen davon packt.
    /// So sieht man beim Annähern, wo die Klemmen eines Motors liegen. Leitungen zählen nicht (sie lägen oft näher).
    pub(crate) fn device_pins_near(&mut self, page: i64, raw: P, tol: f64) -> Vec<LineMark> {
        let reach = self.snap_reach(tol) * 1.5;
        let Some((o, _)) = self.device_near(page, raw, reach, false) else { return vec![] };
        let ids = self.session.as_ref().map(|s| s.expand_groups(page, &[o])).unwrap_or_default();
        let (marks, _) = self.hover_info(page, &ids);
        marks.into_iter().filter(|m| m.kind.starts_with("pin_")).collect()
    }
}

/// `p` liegt im Inneren der Strecke a–b (nicht an den Enden) auf 0,06 genau.
fn on_inside(a: P, b: P, p: P) -> bool {
    if same(a, p) || same(b, p) {
        return false;
    }
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return false;
    }
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    if !(0.0..=1.0).contains(&t) {
        return false;
    }
    ((a[0] + t * dx - p[0]).powi(2) + (a[1] + t * dy - p[1]).powi(2)).sqrt() < 0.06
}
