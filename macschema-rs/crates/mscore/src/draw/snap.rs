//! Fang des Zeigers. Der Kern entscheidet und meldet auch die **Art** des Fangpunkts (`SnapKind`), die Oberfläche
//! beschriftet sie nur. Die Fangordnung (stärkster zuerst):
//!
//! - 1. Anschluss, 2. Leitungsende oder Punkt, 3. Schnittpunkt zweier Leitungen (diese drei hält der Magnet fest),
//! - 4. auf einer Leitung (halber Fangradius, entlang der Leitung auf dem Raster: Abzweig),
//! - 5. Spur (nur von Startpunkt und erworbenen Punkten), 6. Raster.
//!
//! Alt gehalten: nichts davon, der Zeiger bleibt frei.
//!
//! Der Fangradius steht in Bildschirmpixeln (Einstellung `snap_radius_px`, Vorgabe 10); `InputEv::tol` ist fünf Pixel in
//! Blatteinheiten, daraus folgt die Reichweite (`snap_reach`).
//!
//! Die Kandidaten (Anschlüsse, Punkte, Leitungsenden, Leitungsstücke) stehen je Blatt und Stand einmal im `SnapIndex`
//! (gleicher Schlüssel wie die Zeichenliste: Änderungszähler des Blatts). Eine Zeigerbewegung zerlegt dann keinen Text
//! mehr und sucht in Eimern statt in allen Objekten. Die Ergebnisse sind dieselben wie bei der früheren Suche über alle
//! Objekte, auch bei gleich weit entfernten Kandidaten (Reihenfolge der Objekte entscheidet).

use crate::base::geometry::snap_grid;
use crate::workspace::Workspace;
use msformat::draw::P;

use serde::Serialize;
use std::collections::HashMap;
use std::rc::Rc;

/// Art des Fangpunkts, wie der Kern sie meldet (`InputOut::snap_kind`).
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
#[serde(rename_all = "lowercase")]
pub enum SnapKind {
    /// Anschluss eines Geräts
    Pin,
    /// Leitungsende oder Punkt
    End,
    /// liegt auf einer Leitung (ein Klick dort trifft sie)
    OnLine,
    /// liegt auf mindestens zwei Leitungen
    Cross,
    /// auf die waagrechte oder senkrechte Spur eines Punkts gezogen
    Track,
    /// Rasterpunkt
    Grid,
    /// Einfügepunkt eines Symbols, das gesetzt wird (siehe `place`)
    Insert,
    /// nichts gefangen (Raster aus)
    #[default]
    Free,
}

/// Genauigkeit in Blatteinheiten, mit der ein Punkt „auf einer Leitung“ liegt.
const ON_EPS: f64 = 0.06;
/// Der Magnet hält einen gepackten Punkt, bis der Zeiger den 1,5-fachen Radius verlässt.
const HOLD: f64 = 1.5;
/// Ein anderer Punkt löst den gehaltenen erst ab, wenn er um diesen Anteil des Radius näher ist (kein Flackern).
const SWITCH: f64 = 0.25;
/// „Auf Leitung“ fängt mit dem halben Radius: parallele Leitungen im Rasterabstand bleiben zeichenbar.
const ON_LINE_REACH: f64 = 0.5;
/// So viele Leitungen prüft der Schnittpunktfang höchstens paarweise.
const MAX_CROSS_SEGS: usize = 24;
/// Höchstens so viele erworbene Spurpunkte (der älteste fällt heraus).
pub(crate) const MAX_ACQUIRED: usize = 8;
/// Kantenlänge eines Eimers in Blatteinheiten
const CELL: f64 = 40.0;
/// Mehr Eimer als das: lieber alle Kandidaten der Reihe nach prüfen
const MAX_CELLS: i64 = 400;

/// Ein Fangkandidat in der Reihenfolge der Objekte.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SnapPt {
    pub p: P,
    /// Anschluss (`sAns`), schaltbar über die Einstellung „an Anschlüssen fangen“
    pub pin: bool,
}

type Cells = HashMap<(i64, i64), Vec<u32>>;

fn cell_of(v: f64) -> i64 {
    (v / CELL).floor() as i64
}

/// Zahl der Eimer von `a` bis `b` (ohne Überlauf, auch bei absurden Koordinaten).
fn span(a: i64, b: i64) -> i64 {
    b.saturating_sub(a).saturating_add(1)
}

/// Alle Fangkandidaten und Leitungsstücke eines Blatts.
#[derive(Default, Debug)]
pub(crate) struct SnapIndex {
    pub pts: Vec<SnapPt>,
    /// Objektnummer zu jedem Kandidaten in `pts`
    pub pt_obj: Vec<kxmodel::ElementId>,
    cells: Cells,
    pub segs: Vec<[f64; 4]>,
    /// Objektnummer zu jedem Leitungsstück in `segs`
    pub seg_obj: Vec<kxmodel::ElementId>,
    seg_cells: Cells,
    /// Anschlüsse und offene Leitungsenden nach Höhe geordnet (y, x) und nach Lage geordnet (x, y): Ziele der Hilfslinien
    /// „gleiche Höhe, gleiche Flucht“
    pub pins_by_y: Vec<P>,
    pub pins_by_x: Vec<P>,
}

impl SnapIndex {
    /// Baut den Index aus den Objekten des Blatts (dieselben Arten und Werte wie die frühere Suche).
    pub fn build(doc: &msformat::doc::Doc) -> SnapIndex {
        SnapIndex::build_from(&msformat::model::sheet(doc))
    }

    /// Der Index aus dem Modell eines Blatts: Anschlüsse der Geräte, Enden und Stücke der Linien, Verbindungspunkte, in
    /// der Reihenfolge der Objekte (bei gleichem Abstand gewinnt wie früher das frühere).
    pub fn build_from(m: &kxmodel::Sheet) -> SnapIndex {
        enum Src {
            Pt(P, bool),
            Seg(P, P),
        }
        let mut src: Vec<(kxmodel::ElementId, Src)> = m.pins().map(|(_, p)| (p.id, Src::Pt(p.at, true))).collect();
        src.extend(m.lines().into_iter().map(|(o, a, b)| (o, Src::Seg(a, b))));
        src.extend(m.junctions.iter().map(|j| (j.id, Src::Pt(j.at, false))));
        src.sort_by_key(|s| (m.pos_of(s.0), s.0));
        let mut ix = SnapIndex::default();
        for (oi, s) in src {
            match s {
                Src::Seg(a, b) => {
                    ix.pts.push(SnapPt { p: a, pin: false });
                    ix.pts.push(SnapPt { p: b, pin: false });
                    ix.pt_obj.extend([oi, oi]);
                    ix.segs.push([a[0], a[1], b[0], b[1]]);
                    ix.seg_obj.push(oi);
                }
                Src::Pt(p, pin) => {
                    ix.pts.push(SnapPt { p, pin });
                    ix.pt_obj.push(oi);
                }
            }
        }
        for (i, c) in ix.pts.iter().enumerate() {
            if c.p[0].is_finite() && c.p[1].is_finite() {
                ix.cells.entry((cell_of(c.p[0]), cell_of(c.p[1]))).or_default().push(i as u32);
            }
        }
        for (i, s) in ix.segs.iter().enumerate() {
            if s.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let (x0, x1) = (cell_of(s[0].min(s[2]) - ON_EPS), cell_of(s[0].max(s[2]) + ON_EPS));
            let (y0, y1) = (cell_of(s[1].min(s[3]) - ON_EPS), cell_of(s[1].max(s[3]) + ON_EPS));
            if span(x0, x1).saturating_mul(span(y0, y1)) > 4096 {
                continue; // absurd lange Leitung: bleibt ohne Eimer, die Prüfung „auf Leitung“ übergeht sie
            }
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    ix.seg_cells.entry((cx, cy)).or_default().push(i as u32);
                }
            }
        }
        // Ziele der Hilfslinien: Anschlüsse und offene Leitungsenden (ein Ende, an dem nichts sonst liegt: dort schliesst man an)
        let mut align: Vec<P> = Vec::new();
        for (i, c) in ix.pts.iter().enumerate() {
            if !(c.p[0].is_finite() && c.p[1].is_finite()) {
                continue;
            }
            let open_end = !c.pin && ix.lines_at(c.p) == 1 && ix.within(c.p, 0.01).iter().all(|j| *j as usize == i || !same_pt(ix.pts[*j as usize].p, c.p));
            if c.pin || open_end {
                align.push(c.p);
            }
        }
        ix.pins_by_y = align.iter().map(|p| [p[1], p[0]]).collect();
        ix.pins_by_x = align;
        ix.pins_by_y.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix.pins_by_x.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix
    }

    /// Kandidaten im Umkreis `reach` um `raw`, nach Objektreihenfolge geordnet.
    pub(crate) fn within(&self, raw: P, reach: f64) -> Vec<u32> {
        let mut out = Vec::new();
        let (x0, x1, y0, y1) = (cell_of(raw[0] - reach), cell_of(raw[0] + reach), cell_of(raw[1] - reach), cell_of(raw[1] + reach));
        // Quadrat statt Kreis: eine Obermenge, den genauen Abstand prüfen die Aufrufer
        let inside = |i: u32| {
            let p = self.pts[i as usize].p;
            (p[0] - raw[0]).abs() <= reach && (p[1] - raw[1]).abs() <= reach
        };
        if !(reach.is_finite() && raw[0].is_finite() && raw[1].is_finite()) {
            return out;
        }
        if span(x0, x1).saturating_mul(span(y0, y1)) > MAX_CELLS {
            out.extend((0..self.pts.len() as u32).filter(|i| inside(*i)));
            return out;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                if let Some(v) = self.cells.get(&(cx, cy)) {
                    out.extend(v.iter().copied().filter(|i| inside(*i)));
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// Nächster Anschluss oder Leitungsende in Reichweite. Bei gleicher Entfernung gewinnt der frühere Kandidat, ein
    /// Anschluss schlägt einen gleich weit entfernten Nicht-Anschluss (wie die frühere Suche über alle Objekte).
    #[cfg(test)]
    pub fn nearest(&self, raw: P, reach: f64, pin_snap: bool) -> Option<(P, bool)> {
        self.nearest_skip(raw, reach, pin_snap, None, &[])
    }

    /// Wie `nearest`, ohne den Punkt `skip` (der Startpunkt der laufenden Leitung ist kein Ziel) und ohne die Punkte des Objekts
    /// `skip_obj` (die Leitung, deren Ende gerade gezogen wird).
    pub fn nearest_skip(&self, raw: P, reach: f64, pin_snap: bool, skip: Option<P>, skip_obj: &[kxmodel::ElementId]) -> Option<(P, bool)> {
        let mut best: Option<(f64, P, bool)> = None;
        for i in self.within(raw, reach) {
            let c = self.pts[i as usize];
            if (c.pin && !pin_snap) || skip.is_some_and(|s| same_pt(s, c.p)) || self.pt_obj.get(i as usize).is_some_and(|o| skip_obj.contains(o)) {
                continue;
            }
            let d = ((c.p[0] - raw[0]).powi(2) + (c.p[1] - raw[1]).powi(2)).sqrt();
            if d <= reach && best.map(|b| d < b.0 || (c.pin && !b.2 && d <= b.0 + 1e-9)).unwrap_or(true) {
                best = Some((d, c.p, c.pin));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Liegt irgendein Kandidat (auch ein abgeschalteter Anschluss) in Reichweite?
    pub fn any_within(&self, raw: P, reach: f64) -> bool {
        self.within(raw, reach).into_iter().any(|i| {
            let p = self.pts[i as usize].p;
            ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt() <= reach
        })
    }

    /// Leitungsstücke, die in Eimern nahe `raw` liegen (Obermenge, nach Nummer geordnet, ohne Doppelte).
    pub(crate) fn segs_near(&self, raw: P, reach: f64) -> Vec<u32> {
        let mut out: Vec<u32> = Vec::new();
        if !(reach.is_finite() && raw[0].is_finite() && raw[1].is_finite()) {
            return out;
        }
        let (x0, x1, y0, y1) = (cell_of(raw[0] - reach), cell_of(raw[0] + reach), cell_of(raw[1] - reach), cell_of(raw[1] + reach));
        if span(x0, x1).saturating_mul(span(y0, y1)) > MAX_CELLS {
            out.extend(0..self.segs.len() as u32);
        } else {
            for cx in x0..=x1 {
                for cy in y0..=y1 {
                    if let Some(v) = self.seg_cells.get(&(cx, cy)) {
                        out.extend(v.iter().copied());
                    }
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out.retain(|i| self.segs[*i as usize].iter().all(|v| v.is_finite()));
        out
    }

    /// Fang auf eine Leitung: der Punkt der nächsten Leitung in `reach`, bei achsenparallelen Leitungen mit der Lage entlang
    /// der Leitung auf dem Raster (`grid` = Weite und Nullpunkt; `None`: frei entlang der Leitung). Bei gleichem Abstand
    /// gewinnt die frühere Leitung.
    pub fn on_line(&self, raw: P, reach: f64, grid: Option<(f64, [f64; 2])>, skip_obj: &[kxmodel::ElementId]) -> Option<P> {
        let mut best: Option<(f64, usize, P)> = None;
        for i in self.segs_near(raw, reach) {
            if skip_obj.contains(&self.seg_obj[i as usize]) {
                continue;
            }
            let q = closest_on(self.segs[i as usize], raw);
            let d = ((q[0] - raw[0]).powi(2) + (q[1] - raw[1]).powi(2)).sqrt();
            if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, i as usize, q));
            }
        }
        best.map(|(_, i, q)| snap_along(self.segs[i], q, grid))
    }

    /// Schnittpunkt zweier Leitungen in `reach` um `raw` (der nächste; bei Gleichstand der mit den früheren Leitungen).
    pub fn cross_near(&self, raw: P, reach: f64, skip_obj: &[kxmodel::ElementId]) -> Option<P> {
        let ids: Vec<u32> = self
            .segs_near(raw, reach)
            .into_iter()
            .filter(|i| !skip_obj.contains(&self.seg_obj[*i as usize]))
            .filter(|i| ((closest_on(self.segs[*i as usize], raw)[0] - raw[0]).powi(2) + (closest_on(self.segs[*i as usize], raw)[1] - raw[1]).powi(2)).sqrt() <= reach)
            .take(MAX_CROSS_SEGS)
            .collect();
        let mut best: Option<(f64, P)> = None;
        for (k, &i) in ids.iter().enumerate() {
            for &j in &ids[k + 1..] {
                let Some(x) = intersect(self.segs[i as usize], self.segs[j as usize]) else { continue };
                let d = ((x[0] - raw[0]).powi(2) + (x[1] - raw[1]).powi(2)).sqrt();
                if d <= reach && best.map(|b| d < b.0).unwrap_or(true) {
                    best = Some((d, x));
                }
            }
        }
        best.map(|b| b.1)
    }

    /// Anzahl der Leitungen, auf denen `p` liegt (nur im Inneren oder an den Enden, Abstand höchstens `ON_EPS`).
    pub fn lines_at(&self, p: P) -> usize {
        let Some(v) = self.seg_cells.get(&(cell_of(p[0]), cell_of(p[1]))) else { return 0 };
        v.iter().filter(|i| on_segment(self.segs[**i as usize], p)).count()
    }
}

/// Dieselbe Stelle (auf eine Millionstel Blatteinheit).
fn same_pt(a: P, b: P) -> bool {
    (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
}

fn on_segment(s: [f64; 4], p: P) -> bool {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-9 {
        return false;
    }
    let t = (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / l2).clamp(0.0, 1.0);
    ((s[0] + t * dx - p[0]).powi(2) + (s[1] + t * dy - p[1]).powi(2)).sqrt() < ON_EPS
}

/// Nächster Punkt der Strecke `s` zu `p`.
fn closest_on(s: [f64; 4], p: P) -> P {
    let (dx, dy) = (s[2] - s[0], s[3] - s[1]);
    let l2 = dx * dx + dy * dy;
    if l2 < 1e-12 {
        return [s[0], s[1]];
    }
    let t = (((p[0] - s[0]) * dx + (p[1] - s[1]) * dy) / l2).clamp(0.0, 1.0);
    [s[0] + t * dx, s[1] + t * dy]
}

/// Punkt auf der Leitung `s` nahe `q`: bei waagrechten und senkrechten Leitungen entlang der Leitung aufs Raster (innerhalb
/// der Leitung), die andere Koordinate bleibt die der Leitung; schräge Leitungen behalten `q`.
fn snap_along(s: [f64; 4], q: P, grid: Option<(f64, [f64; 2])>) -> P {
    let on = |v: f64, lo: f64, hi: f64, g: f64, zero: f64| (zero + ((v - zero) / g).round() * g).clamp(lo.min(hi), lo.max(hi));
    match grid {
        Some((g, zero)) if g > 0.0 => {
            if (s[1] - s[3]).abs() < 1e-6 {
                [on(q[0], s[0], s[2], g, zero[0]), s[1]]
            } else if (s[0] - s[2]).abs() < 1e-6 {
                [s[0], on(q[1], s[1], s[3], g, zero[1])]
            } else {
                q
            }
        }
        _ => q,
    }
}

/// Schnittpunkt zweier Strecken (nur wenn sie sich kreuzen; parallele und sich nicht berührende ergeben `None`).
fn intersect(a: [f64; 4], b: [f64; 4]) -> Option<P> {
    let (r, s) = ([a[2] - a[0], a[3] - a[1]], [b[2] - b[0], b[3] - b[1]]);
    let den = r[0] * s[1] - r[1] * s[0];
    if den.abs() < 1e-9 {
        return None;
    }
    let (qp0, qp1) = (b[0] - a[0], b[1] - a[1]);
    let t = (qp0 * s[1] - qp1 * s[0]) / den;
    let u = (qp0 * r[1] - qp1 * r[0]) / den;
    let (et, eu) = (ON_EPS / r[0].hypot(r[1]).max(1e-9), ON_EPS / s[0].hypot(s[1]).max(1e-9));
    if !(-et..=1.0 + et).contains(&t) || !(-eu..=1.0 + eu).contains(&u) {
        return None;
    }
    let t = t.clamp(0.0, 1.0);
    Some([a[0] + t * r[0], a[1] + t * r[1]])
}

/// Magnet: der zuletzt gepackte Punkt.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hold {
    pub page: i64,
    /// Stand des Blatts (ein geänderter Stand verwirft den Halt)
    pub gen: u64,
    /// Fangtoleranz beim Packen (ein anderer Zoom verwirft den Halt)
    pub tol: f64,
    pub p: P,
    pub pin: bool,
    pub kind: SnapKind,
}

/// Fangkandidat: Punkt, liegt auf einem Anschluss, Art.
type Cand = (P, bool, SnapKind);

/// Zwischenspeicher der Indizes: Blatt → (Änderungszähler, Zahl der Objekte, Index).
pub(crate) type SnapCache = std::cell::RefCell<HashMap<i64, (u64, usize, Rc<SnapIndex>)>>;

impl Workspace {
    /// Rasterweite und Nullpunkt des Blatts.
    pub(crate) fn grid_of(&self, page: i64) -> (f64, [f64; 2]) {
        let h = self.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).unwrap_or_default();
        // die Rasterweite der Einstellungen gilt vor der des Blatts
        (crate::base::settings::grid_override().unwrap_or(if h.grid > 0.0 { h.grid } else { 10.0 }), h.zero)
    }

    /// Fangindex des Blatts (einmal je Stand gebaut; die Zahl der Objekte sichert gegen Änderungen ohne neuen Stand).
    pub(crate) fn snap_index(&self, page: i64) -> Option<Rc<SnapIndex>> {
        let doc = self.session.as_ref().and_then(|s| s.doc(page))?;
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        if let Some((g, n, ix)) = self.snap_cache.borrow().get(&page) {
            if *g == gen && *n == doc.objects.len() {
                return Some(ix.clone());
            }
        }
        let ix = Rc::new(SnapIndex::build(doc));
        let mut cache = self.snap_cache.borrow_mut();
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(page, (gen, doc.objects.len(), ix.clone()));
        Some(ix)
    }

    /// Rastet der Zeiger gerade aufs Raster (Fangen an und Alt nicht gehalten)?
    pub(crate) fn snapping(&self) -> bool {
        self.tool.grid_snap && !self.tool.snap_free.get()
    }

    /// Reichweite des Fangs in Blatteinheiten: der Fangradius in Pixeln (Einstellung) mal Blatteinheiten je Pixel
    /// (`tol` sind fünf Pixel).
    pub(crate) fn snap_reach(&self, tol: f64) -> f64 {
        crate::base::settings::snap_radius_px() * tol / 5.0
    }

    /// Fang: Anschluss, Leitungsende, Schnittpunkt, Leitung, Raster (siehe Kopf der Datei). Zweiter Wert: liegt auf einem Anschluss.
    pub(crate) fn snap_point(&self, page: i64, raw: P, tol: f64) -> (P, bool) {
        let (p, pin, _) = self.snap_point_kind(page, raw, tol);
        (p, pin)
    }

    /// Wie `snap_point`, mit der Art des Fangpunkts.
    fn snap_point_kind(&self, page: i64, raw: P, tol: f64) -> (P, bool, SnapKind) {
        let (p, pin, kind, _) = self.snap_full(page, raw, tol);
        (p, pin, kind)
    }

    /// Der Fang selbst. Vierter Wert: etwas Stärkeres als Raster gefangen (Punkt, Schnittpunkt, Leitung): dann gibt es keine Spur.
    fn snap_full(&self, page: i64, raw: P, tol: f64) -> (P, bool, SnapKind, bool) {
        self.snap_full_from(page, raw, tol, None)
    }

    /// Wie `snap_full`; `from` ist der Startpunkt der laufenden Leitung oder Form: er ist kein Fangziel und wird nicht gehalten
    /// (sonst klebte der Zeiger bis zum 1,5-fachen Radius am Start und die ersten Rasterschritte wären nicht zeichenbar).
    fn snap_full_from(&self, page: i64, raw: P, tol: f64, from: Option<P>) -> (P, bool, SnapKind, bool) {
        let done = |p: P, pin: bool, kind: SnapKind, strong: bool| {
            self.tool.snap_kind.set(kind);
            (p, pin, kind, strong)
        };
        // Alt gehalten: frei, kein Magnet
        if self.tool.snap_free.get() {
            self.tool.snap_hold.set(None);
            return done(raw, false, SnapKind::Free, false);
        }
        let (grid, zero) = self.grid_of(page);
        let ix = self.snap_index(page);
        let reach = self.snap_reach(tol);
        // die Leitung, deren Ende gerade gezogen wird, ist kein Fangziel (sonst klebte das Ende an ihr)
        let skip_obj = self.tool.snap_skip_obj.borrow().clone();
        let gen = self.page_gen.get(&page).copied().unwrap_or(0);
        let mut cand: Option<Cand> = None;
        if let Some(ix) = ix.as_deref() {
            cand = ix.nearest_skip(raw, reach, crate::base::settings::pin_snap(), from, &skip_obj).map(|(p, pin)| (p, pin, if pin { SnapKind::Pin } else { SnapKind::End }));
            if cand.is_none() {
                cand = ix.cross_near(raw, reach, &skip_obj).filter(|p| !from.is_some_and(|f| same_pt(f, *p))).map(|p| (p, false, SnapKind::Cross));
            }
        }
        if let Some((p, pin, kind)) = self.magnet(page, gen, tol, raw, reach, cand, from) {
            return done(p, pin, kind, true);
        }
        let snapping = self.tool.grid_snap;
        // „auf Leitung“ fängt höchstens knapp bis zur halben Rasterweite: auch bei kleinem Zoom bleibt jede Rasterzeile neben
        // einer Leitung erreichbar (parallele Leitungen im Rasterabstand)
        let line_reach = if snapping { (reach * ON_LINE_REACH).min(grid * 0.45) } else { reach * ON_LINE_REACH };
        if let Some(p) = ix.as_deref().and_then(|ix| ix.on_line(raw, line_reach, snapping.then_some((grid, zero)), &skip_obj)) {
            return done(p, false, SnapKind::OnLine, true);
        }
        let (p, kind) = if snapping { (snap_grid(raw, zero, grid), SnapKind::Grid) } else { (raw, SnapKind::Free) };
        let kind = self.refine_kind(ix.as_deref(), p, kind);
        done(p, false, kind, false)
    }

    /// Magnet: ein gepackter Punkt bleibt, bis der Zeiger den 1,5-fachen Radius verlässt; ein anderer löst ihn erst ab, wenn er
    /// ein Viertel des Radius näher ist (oder ein Anschluss gegen einen Nicht-Anschluss). Blatt, Stand und Zoom müssen
    /// gleich geblieben sein, sonst gilt der Halt nicht (ebenso, wenn der Fang an Anschlüssen aus ist).
    #[allow(clippy::too_many_arguments)]
    fn magnet(&self, page: i64, gen: u64, tol: f64, raw: P, reach: f64, best: Option<Cand>, skip: Option<P>) -> Option<Cand> {
        let d = |p: P| ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt();
        // ein gehaltener Anschluss gilt nicht mehr, wenn der Fang an Anschlüssen ausgeschaltet wurde
        let pins_on = crate::base::settings::pin_snap();
        let held =
            self.tool.snap_hold.get().filter(|h| {
                h.page == page && h.gen == gen && (h.tol - tol).abs() <= 1e-9 * tol.abs().max(1.0) && d(h.p) <= HOLD * reach && (pins_on || !h.pin) && !skip.is_some_and(|s| same_pt(s, h.p))
            });
        let out = match (held, best) {
            (Some(h), Some(b)) if b.0 != h.p && ((b.1 && !h.pin) || d(b.0) + SWITCH * reach < d(h.p)) => Some(b),
            (Some(h), _) => Some((h.p, h.pin, h.kind)),
            (None, b) => b,
        };
        self.tool.snap_hold.set(out.map(|c| Hold { page, gen, tol, p: c.0, pin: c.1, kind: c.2 }));
        out
    }

    /// Raster und freie Punkte: liegt der Punkt auf Leitungen, ist das die wichtigere Auskunft.
    fn refine_kind(&self, ix: Option<&SnapIndex>, p: P, kind: SnapKind) -> SnapKind {
        match ix.map(|ix| ix.lines_at(p)).unwrap_or(0) {
            0 => kind,
            1 => SnapKind::OnLine,
            _ => SnapKind::Cross,
        }
    }

    /// Fang mit Spur: hat der Zeiger nichts Stärkeres gefangen (Punkt, Schnittpunkt, Leitung), so zieht ihn die waagrechte oder
    /// senkrechte Spur des Startpunkts (`from`) oder eines **erworbenen** Punkts auf dieselbe Linie (siehe `acquire_point`).
    /// Dritter Wert: die Spurlinien zum Zeichnen (vom Bezugspunkt bis zum Zeiger).
    pub(crate) fn snap_track(&self, page: i64, raw: P, tol: f64, from: Option<P>) -> (P, bool, Vec<[f64; 4]>) {
        let (c, pin, _, strong) = self.snap_full_from(page, raw, tol, from);
        if !self.tool.track || strong || self.tool.snap_free.get() {
            return (c, pin, vec![]);
        }
        let d2 = |a: P, b: P| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let reach = self.snap_reach(tol);
        let Some(ix) = self.snap_index(page) else { return (c, pin, vec![]) };
        // auf einem Fangpunkt: keine Spur
        if from.map(|f| d2(f, raw) <= reach).unwrap_or(false) || ix.any_within(raw, reach) {
            return (c, pin, vec![]);
        }
        // Quellen: der Startpunkt zuerst (er gewinnt bei Gleichstand), dann die erworbenen Punkte dieses Blatts
        let cands: Vec<P> = from.into_iter().chain(self.tool.acquired.iter().filter(|a| a.0 == page).map(|a| a.1)).collect();
        let near = |axis: usize| -> Option<P> {
            cands.iter().copied().filter(|p| (p[axis] - raw[axis]).abs() <= tol).min_by(|a, b| {
                let (da, db) = ((a[axis] - raw[axis]).abs(), (b[axis] - raw[axis]).abs());
                da.total_cmp(&db).then(d2(*a, raw).total_cmp(&d2(*b, raw)))
            })
        };
        let (tx, ty) = (near(0), near(1));
        if tx.is_none() && ty.is_none() {
            return (c, pin, vec![]);
        }
        let r = [tx.map(|p| p[0]).unwrap_or(c[0]), ty.map(|p| p[1]).unwrap_or(c[1])];
        let mut lines = Vec::new();
        if let Some(p) = tx {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        if let Some(p) = ty {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        self.tool.snap_kind.set(SnapKind::Track);
        (r, false, lines)
    }

    /// Erworbene Spurpunkte, die es nicht mehr gibt (Rückgängig, Löschen), fallen weg: von einem Phantom laufen keine Spuren.
    pub(crate) fn prune_acquired(&mut self) {
        if self.tool.acquired.is_empty() {
            return;
        }
        let mut keep = Vec::with_capacity(self.tool.acquired.len());
        for &(page, p) in &self.tool.acquired {
            let alive = self.snap_index(page).is_some_and(|ix| ix.any_within(p, 0.01) || ix.cross_near(p, 0.01, &[]).is_some());
            if alive {
                keep.push((page, p));
            }
        }
        self.tool.acquired = keep;
    }

    /// Spurpunkt erwerben: der Zeiger ruht (die Oberfläche meldet es mit `dwell` nach etwa 300 ms) auf einem Anschluss,
    /// Leitungsende oder Schnittpunkt. Von dort laufen ab jetzt Spuren, bis das Werkzeug endet (höchstens `MAX_ACQUIRED`).
    pub(crate) fn acquire_point(&mut self, page: i64, raw: P, tol: f64) {
        if !self.tool.track || self.tool.snap_free.get() {
            return;
        }
        // erworben wird genau der Punkt, den die Marke zeigt (auch ein vom Magnet gehaltener), sonst nichts
        let (p, _, kind, _) = self.snap_full(page, raw, tol);
        if !matches!(kind, SnapKind::Pin | SnapKind::End | SnapKind::Cross) {
            return;
        }
        if self.tool.acquired.iter().any(|a| a.0 == page && (a.1[0] - p[0]).abs() < 0.01 && (a.1[1] - p[1]).abs() < 0.01) {
            return;
        }
        if self.tool.acquired.len() >= MAX_ACQUIRED {
            self.tool.acquired.remove(0);
        }
        self.tool.acquired.push((page, p));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use msformat::doc::Doc;

    /// Die frühere Suche über alle Objekte, zum Vergleich.
    fn old_point(doc: &Doc, raw: P, tol: f64, pin_snap: bool) -> Option<(P, bool)> {
        let reach = tol * 2.0;
        let mut best: Option<(f64, P, bool)> = None;
        for o in &doc.objects {
            let k = o.raw_kind();
            let is_pin = k == "sAns";
            if !(is_pin || k == "Line" || k == "Point") || (is_pin && !pin_snap) {
                continue;
            }
            let pts: Vec<P> = if k == "Line" {
                o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| vec![[v[0], v[1]], [v[2], v[3]]]).unwrap_or_default()
            } else {
                o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| vec![[v[0], v[1]]]).unwrap_or_default()
            };
            for p in pts {
                let d = ((p[0] - raw[0]).powi(2) + (p[1] - raw[1]).powi(2)).sqrt();
                if d <= reach && best.map(|b| d < b.0 || (is_pin && !b.2 && d <= b.0 + 1e-9)).unwrap_or(true) {
                    best = Some((d, p, is_pin));
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Die Spursuche zum Vergleich (nur der Teil nach dem Fang): Quellen sind der Startpunkt und die erworbenen Punkte;
    /// „auf einem Fangpunkt“ gilt für jeden Kandidaten des Blatts. Ergebnis und Spurlinien.
    fn ref_track(doc: &Doc, c: P, raw: P, tol: f64, from: Option<P>, acquired: &[P], reach: f64) -> (P, Vec<[f64; 4]>) {
        let d2 = |a: P, b: P| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
        let mut on_point = from.map(|f| d2(f, raw) <= reach).unwrap_or(false);
        for o in &doc.objects {
            match o.raw_kind().as_str() {
                "sAns" | "Point" => {
                    if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                        on_point |= d2([v[0], v[1]], raw) <= reach;
                    }
                }
                "Line" => {
                    if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) {
                        on_point |= d2([v[0], v[1]], raw) <= reach || d2([v[2], v[3]], raw) <= reach;
                    }
                }
                _ => {}
            }
        }
        if on_point {
            return (c, vec![]);
        }
        let cands: Vec<P> = from.into_iter().chain(acquired.iter().copied()).collect();
        let near = |axis: usize| -> Option<P> {
            cands.iter().copied().filter(|p| (p[axis] - raw[axis]).abs() <= tol).min_by(|a, b| {
                let (da, db) = ((a[axis] - raw[axis]).abs(), (b[axis] - raw[axis]).abs());
                da.total_cmp(&db).then(d2(*a, raw).total_cmp(&d2(*b, raw)))
            })
        };
        let (tx, ty) = (near(0), near(1));
        if tx.is_none() && ty.is_none() {
            return (c, vec![]);
        }
        let r = [tx.map(|p| p[0]).unwrap_or(c[0]), ty.map(|p| p[1]).unwrap_or(c[1])];
        let mut lines = Vec::new();
        if let Some(p) = tx {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        if let Some(p) = ty {
            lines.push([p[0], p[1], r[0], r[1]]);
        }
        (r, lines)
    }

    struct Rng(u64);
    impl Rng {
        fn next(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
    }

    fn open_sample() -> Workspace {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/Schema_A3.ewf");
        Workspace::open(&p)
    }

    /// Zufallsvergleich: Index und frühere Suche liefern dieselben Punkte, Anschlussmerker, Spuren.
    #[test]
    fn index_matches_the_old_search_on_random_pointers() {
        let mut w = open_sample();
        let pages: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
        let mut r = Rng(0x2545F4914F6CDD1D);
        let mut checked = 0;
        for page in pages {
            let Some(doc) = w.session.as_ref().and_then(|s| s.doc(page)) else { continue };
            let ix = SnapIndex::build(doc);
            let paper = doc.header().paper;
            // Zeiger auch gezielt dicht an Kandidaten (sonst träfe der Zufall selten)
            let near: Vec<P> = ix.pts.iter().map(|c| c.p).step_by(3).take(400).collect();
            for k in 0..1500 {
                let raw = if k % 2 == 0 || near.is_empty() {
                    [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
                } else {
                    let b = near[(r.next() * near.len() as f64) as usize % near.len()];
                    [b[0] + (r.next() - 0.5) * 30.0, b[1] + (r.next() - 0.5) * 30.0]
                };
                let tol = [1.0, 3.0, 5.0, 12.0][(r.next() * 4.0) as usize % 4];
                for pin_snap in [true, false] {
                    assert_eq!(ix.nearest(raw, tol * 2.0, pin_snap), old_point(doc, raw, tol, pin_snap), "Blatt {page} Zeiger {raw:?} tol {tol} pin {pin_snap}");
                    checked += 1;
                }
                assert_eq!(ix.any_within(raw, tol * 2.0), {
                    let reach = tol * 2.0;
                    ix.pts.iter().any(|c| ((c.p[0] - raw[0]).powi(2) + (c.p[1] - raw[1]).powi(2)).sqrt() <= reach)
                });
            }
        }
        assert!(checked > 10_000);
        let _ = &mut w;
    }

    /// Die Spursuche gleicht einer einfachen Vergleichsrechnung: Quellen sind nur der Startpunkt und die erworbenen Punkte;
    /// hat der Fang etwas Stärkeres als Raster gepackt, gibt es keine Spur.
    #[test]
    fn track_matches_the_reference_with_start_and_acquired_points() {
        let mut w = open_sample();
        w.set_grid_snap(false);
        w.set_track(true);
        let pages: Vec<i64> = w.session.as_ref().unwrap().page_list().iter().map(|p| p.0).collect();
        let mut r = Rng(0x9E3779B97F4A7C15);
        let mut with_tracks = 0;
        for page in pages {
            let Some(doc) = w.session.as_ref().and_then(|s| s.doc(page)) else { continue };
            let paper = doc.header().paper;
            let pts: Vec<P> = SnapIndex::build(doc).pts.iter().map(|c| c.p).collect();
            for k in 0..800 {
                let raw = if k % 2 == 0 || pts.is_empty() {
                    [paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]]
                } else {
                    let b = pts[(r.next() * pts.len() as f64) as usize % pts.len()];
                    [b[0] + (r.next() - 0.5) * 80.0, b[1] + (r.next() - 0.5) * 80.0]
                };
                let tol = [2.0, 3.0, 6.0][(r.next() * 3.0) as usize % 3];
                let from = if k % 3 == 0 {
                    Some([paper[0] + r.next() * paper[2], paper[1] + r.next() * paper[3]])
                } else if k % 3 == 1 && !pts.is_empty() {
                    Some(pts[(r.next() * pts.len() as f64) as usize % pts.len()])
                } else {
                    None
                };
                // erworbene Punkte: ein paar Punkte des Blatts, bei jedem Zeiger anders
                let acquired: Vec<P> = if pts.is_empty() { vec![] } else { (0..(k % 4)).map(|_| pts[(r.next() * pts.len() as f64) as usize % pts.len()]).collect() };
                w.tool.acquired = acquired.iter().map(|p| (page, *p)).collect();
                w.tool.snap_hold.set(None);
                let (c, _, _, strong) = w.snap_full_from(page, raw, tol, from);
                w.tool.snap_hold.set(None);
                let (got, _, lines) = w.snap_track(page, raw, tol, from);
                let doc = w.session.as_ref().and_then(|s| s.doc(page)).unwrap();
                if strong {
                    assert_eq!((got, lines), (c, vec![]), "stark gefangen: keine Spur, Blatt {page} Zeiger {raw:?}");
                    continue;
                }
                let reach = w.snap_reach(tol);
                let (want, want_lines) = ref_track(doc, c, raw, tol, from, &acquired, reach);
                assert_eq!(got, want, "Blatt {page} Zeiger {raw:?} tol {tol} from {from:?} erworben {acquired:?}");
                assert_eq!(lines, want_lines);
                if !lines.is_empty() {
                    with_tracks += 1;
                }
            }
        }
        assert!(with_tracks > 30, "zu wenige Fälle mit Spur: {with_tracks}");
    }

    #[test]
    fn kinds_are_reported() {
        let mut w = open_sample();
        w.set_grid_snap(true);
        let page = 12;
        let doc = w.session.as_ref().and_then(|s| s.doc(page)).unwrap();
        let ix = SnapIndex::build(doc);
        // an einem Anschluss
        let pin = ix.pts.iter().find(|c| c.pin).expect("Anschluss").p;
        let (p, on_pin, _) = w.snap_track(page, [pin[0] + 0.5, pin[1] - 0.4], 3.0, None);
        assert_eq!(p, pin);
        assert!(on_pin);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Pin);
        // am Ende einer Leitung (kein Anschluss in Reichweite)
        let end = ix.pts.iter().find(|c| !c.pin && !ix.pts.iter().any(|o| o.pin && ((o.p[0] - c.p[0]).abs() < 12.0 && (o.p[1] - c.p[1]).abs() < 12.0))).expect("Leitungsende").p;
        w.set_track(false);
        let (_, on_pin) = w.snap_point(page, [end[0] + 0.3, end[1] + 0.3], 3.0);
        assert!(!on_pin);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::End);
        // freier Punkt ohne Raster
        w.set_grid_snap(false);
        let free = [-5000.0, -5000.0];
        let (p, _) = w.snap_point(page, free, 3.0);
        assert_eq!(p, free);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Free);
        // Rasterpunkt
        w.set_grid_snap(true);
        w.snap_point(page, [-5001.0, -5003.0], 3.0);
        assert_eq!(w.tool.snap_kind.get(), SnapKind::Grid);
    }

    /// Ein Punkt mitten auf einer Leitung heisst „auf Leitung“, auf zwei Leitungen „Schnittpunkt“.
    #[test]
    fn point_on_line_and_crossing_are_named() {
        let ix = SnapIndex { segs: vec![[0.0, 0.0, 100.0, 0.0], [50.0, -50.0, 50.0, 50.0]], ..Default::default() };
        let mut ix = ix;
        // Eimer von Hand füllen (wie `build`)
        for (i, s) in ix.segs.clone().iter().enumerate() {
            for cx in cell_of(s[0].min(s[2]) - ON_EPS)..=cell_of(s[0].max(s[2]) + ON_EPS) {
                for cy in cell_of(s[1].min(s[3]) - ON_EPS)..=cell_of(s[1].max(s[3]) + ON_EPS) {
                    ix.seg_cells.entry((cx, cy)).or_default().push(i as u32);
                }
            }
        }
        assert_eq!(ix.lines_at([20.0, 0.0]), 1);
        assert_eq!(ix.lines_at([50.0, 0.0]), 2);
        assert_eq!(ix.lines_at([20.0, 5.0]), 0);
        assert_eq!(ix.lines_at([50.0, 30.0]), 1);
    }

    /// Rückgängig und Wiederholen: der Fang sieht sofort den Stand danach (kein veralteter Index).
    #[test]
    fn index_follows_undo_and_redo() {
        let mut w = open_sample();
        let page = 12;
        let at = [3333.0, 3333.0];
        assert_ne!(w.snap_point(page, at, 3.0).0, at);
        w.checkpoint();
        let st = msformat::session::default_line_style();
        w.session.as_mut().unwrap().add_wire(page, at, [3433.0, 3333.0], &st);
        w.touch(page);
        let n = w.session.as_ref().and_then(|s| s.doc(page)).unwrap().objects.len();
        w.set_grid_snap(false);
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, at);
        assert!(w.undo());
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, [at[0] + 0.5, at[1]]);
        assert!(w.redo());
        assert_eq!(w.session.as_ref().and_then(|s| s.doc(page)).unwrap().objects.len(), n);
        assert_eq!(w.snap_point(page, [at[0] + 0.5, at[1]], 3.0).0, at);
    }

    /// Absurde Koordinaten (aus einer beschädigten Datei) dürfen weder überlaufen noch hängen.
    #[test]
    fn absurd_coordinates_do_not_overflow_or_hang() {
        let mut ix = SnapIndex {
            segs: vec![[-1e300, -1e300, 1e300, 1e300], [f64::MAX, 0.0, f64::MIN, 0.0]],
            pts: vec![SnapPt { p: [1e300, -1e300], pin: false }, SnapPt { p: [1.0, 1.0], pin: true }],
            ..Default::default()
        };
        for (i, c) in ix.pts.iter().enumerate() {
            ix.cells.entry((cell_of(c.p[0]), cell_of(c.p[1]))).or_default().push(i as u32);
        }
        assert_eq!(ix.nearest([1.0, 1.0], 1e300, true).map(|h| h.1), Some(true));
        assert!(ix.nearest([0.0, 0.0], f64::MAX, true).is_some());
        assert_eq!(ix.lines_at([0.0, 0.0]), 0);
    }

    #[test]
    fn index_follows_changes() {
        let mut w = open_sample();
        let page = 12;
        let n0 = w.snap_index(page).unwrap().pts.len();
        // gleicher Stand: derselbe Index (kein Neubau)
        assert!(Rc::ptr_eq(&w.snap_index(page).unwrap(), &w.snap_index(page).unwrap()));
        let st = msformat::session::default_line_style();
        w.session.as_mut().unwrap().add_wire(page, [1.0, 1.0], [101.0, 1.0], &st);
        w.touch(page);
        assert!(w.snap_index(page).unwrap().pts.len() >= n0 + 2);
        let (p, _) = w.snap_point(page, [101.2, 1.3], 3.0);
        assert_eq!(p, [101.0, 1.0]);
    }
}
