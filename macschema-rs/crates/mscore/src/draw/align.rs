//! Hilfslinien beim Setzen und Verschieben von Geräten: ein Anschluss liegt auf **gleicher Höhe** oder in **gleicher Flucht**
//! wie ein Anschluss eines anderen Geräts, oder das Gerät steht in der **Mitte eines Pfads** (Spalte des Formulars).
//!
//! Der Kern entscheidet und meldet die Linien (`InputOut::guides`), die Oberfläche zeichnet sie nur. Die Hilfslinien rasten
//! kräftig ein (drei Viertel einer Rasterweite um den Zeiger, Rückmeldung des Nutzers 2026-11-27: „zu fein“); Alt setzt frei. Vorschau
//! und Klick rechnen mit derselben Funktion.

use crate::draw::snap::SnapIndex;
use crate::workspace::Workspace;
use msformat::draw::P;
use std::collections::HashSet;

/// Genauigkeit, mit der zwei Anschlüsse auf gleicher Höhe liegen.
const EPS: f64 = 0.01;
/// So viele Anschlüsse des bewegten Geräts prüft die Suche höchstens.
const MAX_PINS: usize = 32;
/// So viele Kandidaten je Anschluss und Richtung (dicht besetzte Reihen).
const MAX_CANDS: usize = 400;
/// So weit längs (pt) darf der andere Anschluss höchstens weg sein (etwa ein A3-Blatt: vom Motor unten zur Sicherung oben).
const ALONG: f64 = 2000.0;
/// Beim Ziehen einer Auswahl mit mehr Anschlüssen als das (ein Block aus mehreren Geräten) ziehen die Hilfslinien nicht.
pub(crate) const PULL_MAX_PINS: usize = 12;
/// Fangbereich der Hilfslinien mit Raster, in Rasterweiten: so nah am Zeiger rastet eine Flucht, Höhe oder Pfadmitte ein.
/// Unter einer Rasterweite: die Rasterstelle neben einer Flucht bleibt erreichbar (der Zeiger muss nur näher an ihr sein).
const CATCH: f64 = 0.75;
/// Überstand der Pfad-Mittellinie über den Rahmen des Geräts hinaus.
const PATH_OVER: f64 = 30.0;

/// Ergebnis: Verschiebung, die die Ausrichtung herstellt (null, wenn schon ausgerichtet oder nichts in Reichweite), und die Linien.
#[derive(Default, Debug, Clone, PartialEq)]
pub(crate) struct Align {
    pub shift: P,
    pub guides: Vec<[f64; 4]>,
}

/// Bester Kandidat einer Richtung: Abstand quer (das, was die Verschiebung ausgleicht), Kandidat und bewegter Anschluss.
#[derive(Clone, Copy)]
struct Best {
    d: f64,
    along: f64,
    cand: P,
    pin: P,
}

fn better(b: &Option<Best>, d: f64, along: f64) -> bool {
    match b {
        None => true,
        Some(b) => d.abs() + 1e-9 < b.d.abs() || ((d.abs() - b.d.abs()).abs() <= 1e-9 && along < b.along),
    }
}

/// Schlüssel einer Lage auf 0,01 genau (für die Menge der eigenen Anschlüsse).
fn key(p: P) -> (i64, i64) {
    ((p[0] / EPS).round() as i64, (p[1] / EPS).round() as i64)
}

/// Eigene Anschlüsse (die bewegten Geräte an ihrer alten Stelle) als Menge: je Kandidat ein Nachschlagen statt einer Suche.
pub(crate) fn own_set(own: &[P]) -> HashSet<(i64, i64)> {
    own.iter().map(|p| key(*p)).collect()
}

/// Der nächste fremde Anschluss quer zur Richtung `axis` (1: gleiche Höhe, 0: gleiche Flucht) in `reach` um einen der `pins`,
/// längs höchstens `ALONG` entfernt. Die Kandidaten werden von der Querlage des Anschlusses nach aussen geprüft (die genau
/// passende Reihe fällt auch bei dicht besetzten Blättern nicht aus der Begrenzung).
fn nearest_row(ix: &SnapIndex, pins: &[P], own: &HashSet<(i64, i64)>, axis: usize, reach: f64) -> Option<Best> {
    // pins_by_y hält (y, x), pins_by_x hält (x, y): der erste Wert ist die Querlage
    let list = if axis == 1 { &ix.pins_by_y } else { &ix.pins_by_x };
    let other = 1 - axis;
    let mut best: Option<Best> = None;
    for p in pins.iter().take(MAX_PINS) {
        let q = p[axis];
        let mid = list.partition_point(|c| c[0] < q);
        let (mut lo, mut hi) = (mid, mid);
        for _ in 0..MAX_CANDS {
            // der nähere der beiden Nachbarn zuerst
            let dl = if lo > 0 { q - list[lo - 1][0] } else { f64::INFINITY };
            let dh = if hi < list.len() { list[hi][0] - q } else { f64::INFINITY };
            let c = if dl <= dh {
                if dl > reach {
                    break;
                }
                lo -= 1;
                list[lo]
            } else {
                if dh > reach {
                    break;
                }
                hi += 1;
                list[hi - 1]
            };
            let cand = if axis == 1 { [c[1], c[0]] } else { [c[0], c[1]] };
            // derselbe Punkt ist eine Verbindung, kein Ausrichten; eigene Anschlüsse (vor dem Verschieben) zählen nicht
            if (cand[0] - p[0]).abs() < EPS && (cand[1] - p[1]).abs() < EPS || own.contains(&key(cand)) {
                continue;
            }
            let along = (cand[other] - p[other]).abs();
            if along > ALONG {
                continue;
            }
            let d = c[0] - q;
            if better(&best, d, along) {
                best = Some(Best { d, along, cand, pin: *p });
            }
        }
    }
    best
}

impl Workspace {
    /// Anschlüsse und Rahmen der Objekte `ids` (für das Verschieben; ohne Anschlüsse keine Hilfslinien). Höchstens ein paar
    /// Tausend Objekte, sonst nichts (eine riesige Auswahl richtet man nicht an einem Anschluss aus).
    pub(crate) fn drag_pins(&mut self, page: i64, ids: &[usize]) -> (Vec<P>, Option<[f64; 4]>) {
        if ids.is_empty() || ids.len() > 3000 || !crate::base::settings::align_guides() {
            return (vec![], None);
        }
        let set: std::collections::HashSet<usize> = ids.iter().copied().collect();
        let pins: Vec<P> = {
            let Some(doc) = self.session.as_ref().and_then(|s| s.doc(page)) else { return (vec![], None) };
            ids.iter()
                .filter_map(|i| doc.objects.get(*i))
                .filter(|o| o.raw_kind() == "sAns")
                .filter_map(|o| o.raw_nums("pt").filter(|v| v.len() >= 2 && v[0].is_finite() && v[1].is_finite()).map(|v| [v[0], v[1]]))
                .collect()
        };
        if pins.is_empty() {
            return (vec![], None);
        }
        let items = self.page_items(page);
        let mut f = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for it in items.iter().filter(|it| it.obj.is_some_and(|o| set.contains(&o))) {
            let b = msproject::geom::prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) && b[0] <= b[2] {
                f = [f[0].min(b[0]), f[1].min(b[1]), f[2].max(b[2]), f[3].max(b[3])];
            }
        }
        (pins, (f[0] <= f[2]).then_some(f))
    }

    /// Hilfslinien für ein Gerät, dessen Anschlüsse (absolut, gerastet, vor der Ausrichtung) `pins` sind und dessen Rahmen
    /// `frame` ist. `own`: Anschlusslagen, die kein Ziel sind (die bewegten Geräte an ihrer alten Stelle). `pull`: darf die Lage
    /// verschoben werden (aus bei Alt, wenn schon ein Magnet gezogen oder ein Anschluss verbunden hat, und bei gefangenem
    /// Zielpunkt). `raw_off`: wo der Zeiger gegenüber der gerasterten Lage steht.
    ///
    /// Gezogen wird nach dem Zeiger: liegt ein Anschluss (am Zeiger, ungerastet) höchstens `catch` von der Flucht oder Höhe eines
    /// anderen Anschlusses weg (mit Raster drei Viertel einer Rasterweite), rastet das Gerät dort ein; ebenso
    /// die Mitte seiner Anschlüsse auf die Mitte eines Pfads (Kanal). Weiter weg gilt wieder das Raster.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn align_guides(&self, page: i64, pins: &[P], frame: Option<[f64; 4]>, own: &HashSet<(i64, i64)>, tol: f64, pull: bool, raw_off: P) -> Align {
        let mut out = Align::default();
        if !crate::base::settings::align_guides() || self.tool.snap_free.get() || pins.is_empty() {
            return out;
        }
        let Some(ix) = self.snap_index(page) else { return out };
        let (grid, _) = self.grid_of(page);
        let reach = self.snap_reach(tol);
        let snapping = self.tool.grid_snap;
        // mit Raster unabhängig vom Zoom unter einer Rasterweite (beim Auszoomen wüchse der Fangradius sonst über das Raster)
        let catch = if snapping { grid * CATCH } else { reach };
        // Anschlüsse am Zeiger (ungerastet): nach ihnen richtet sich, was einrastet
        let raw: Vec<P> = pins.iter().map(|p| [p[0] + raw_off[0], p[1] + raw_off[1]]).collect();
        let near = if pull { [nearest_row(&ix, &raw, own, 0, catch), nearest_row(&ix, &raw, own, 1, catch)] } else { [None, None] };
        // schon genau ausgerichtet (ohne Ziehen): nur für die Linien
        let exact = [nearest_row(&ix, pins, own, 0, EPS), nearest_row(&ix, pins, own, 1, EPS)];
        // Mitte eines Pfads: die Mitte der Anschlüsse (bei einem dreipoligen Gerät der mittlere) auf der Mitte einer Spalte
        let (pmin, pmax) = pins.iter().fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(p[0]), hi.max(p[0])));
        let pm = (pmin + pmax) / 2.0;
        let col = (|| {
            let (x0, dx, n) = self.session.as_ref()?.columns(page)?;
            let pw = self.session.as_ref()?.doc(page)?.header().paths[2];
            // ohne Pfadeinteilung (Breite 0 oder keine Zahl) keine Pfadmitte
            if dx <= 0.0 || n <= 0 || pw.is_nan() || pw <= 0.0 {
                return None;
            }
            let at = pm + raw_off[0];
            let k = ((at - x0) / dx).floor().clamp(0.0, (n - 1) as f64);
            Some(x0 + (k + 0.5) * dx)
        })();
        let mut shift = [0.0, 0.0];
        // je Richtung der nächste Kandidat am Zeiger; senkrecht konkurriert die Pfadmitte mit der Flucht eines Anschlusses
        let mut from: [Option<Best>; 2] = [None, None];
        for axis in 0..2 {
            if let Some(b) = near[axis] {
                shift[axis] = b.d + raw_off[axis];
                from[axis] = Some(b);
            }
        }
        let mut centered = false;
        if let Some(cc) = col.filter(|_| pull) {
            let d_raw = cc - (pm + raw_off[0]);
            if d_raw.abs() <= catch && near[0].is_none_or(|b| d_raw.abs() < b.d.abs()) {
                shift[0] = cc - pm;
                from[0] = None;
                centered = true;
            }
        }
        // kleine Rundungsreste weg (eine Verschiebung von 1e-12 ist keine)
        for v in shift.iter_mut() {
            if v.abs() < 1e-9 {
                *v = 0.0;
            }
        }
        out.shift = shift;
        // Linien für die Lage nach der Verschiebung: nur, was dann genau passt
        for axis in 0..2 {
            let line = |cand: P, pin: P| if axis == 1 { [cand[0], cand[1], pin[0], cand[1]] } else { [cand[0], cand[1], cand[0], pin[1]] };
            if let Some(b) = from[axis] {
                let pin = [b.pin[0] - raw_off[0] + shift[0], b.pin[1] - raw_off[1] + shift[1]];
                out.guides.push(line(b.cand, pin));
            } else if shift[axis] == 0.0 {
                if let Some(b) = exact[axis] {
                    out.guides.push(line(b.cand, b.pin));
                }
            }
        }
        if let Some(cc) = col {
            if centered || (pm + shift[0] - cc).abs() < EPS {
                let f = frame.unwrap_or([pmin, pins.iter().map(|p| p[1]).fold(f64::MAX, f64::min), pmax, pins.iter().map(|p| p[1]).fold(f64::MIN, f64::max)]);
                out.guides.push([cc, f[1] + shift[1] - PATH_OVER, cc, f[3] + shift[1] + PATH_OVER]);
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ix_with(pins: &[P]) -> SnapIndex {
        let mut ix = SnapIndex::default();
        for p in pins {
            ix.pins_by_y.push([p[1], p[0]]);
            ix.pins_by_x.push(*p);
        }
        ix.pins_by_y.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix.pins_by_x.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
        ix
    }

    #[test]
    fn same_height_finds_the_nearest_pin_in_the_row() {
        let ix = ix_with(&[[100.0, 200.0], [300.0, 200.0], [500.0, 203.0]]);
        let b = nearest_row(&ix, &[[420.0, 202.0]], &own_set(&[]), 1, 5.0).expect("Reihe in Reichweite");
        assert!((b.d - 1.0).abs() < 1e-9, "die nähere Höhe (203) gewinnt: {}", b.d);
        let b = nearest_row(&ix, &[[420.0, 200.0]], &own_set(&[]), 1, 5.0).unwrap();
        assert_eq!(b.d, 0.0);
        assert_eq!(b.cand, [300.0, 200.0], "bei gleicher Höhe der nächste Anschluss in der Reihe");
    }

    #[test]
    fn own_pins_and_the_same_point_do_not_count() {
        let ix = ix_with(&[[100.0, 200.0], [300.0, 200.0]]);
        assert!(nearest_row(&ix, &[[100.0, 200.0]], &own_set(&[[300.0, 200.0]]), 1, 5.0).is_none());
    }

    #[test]
    fn far_rows_do_not_count_and_dense_rows_find_the_exact_one() {
        let ix = ix_with(&[[3000.0, 200.0]]);
        assert!(nearest_row(&ix, &[[100.0, 202.0]], &own_set(&[]), 1, 5.0).is_none(), "2900 pt längs: zu weit");
        // 1000 Anschlüsse knapp unter der Höhe, die genau passende Reihe darüber
        let mut pins: Vec<P> = (0..1000).map(|i| [100.0 + i as f64 * 0.1, 196.0 + (i % 3) as f64]).collect();
        pins.push([300.0, 200.0]);
        let ix = ix_with(&pins);
        let b = nearest_row(&ix, &[[420.0, 200.0]], &own_set(&[]), 1, 5.0).unwrap();
        assert_eq!(b.d, 0.0);
    }
}
