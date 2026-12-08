//! Raster je Blatt für Fang und Treffer (Etappe E2.5c, Zielbild «Index» im Tempo-Plan): Rechtecke in Eimern fester
//! Kantenlänge. Eine Abfrage liefert die Nummern der Rechtecke, die das Suchrechteck berühren können (Obermenge, nach
//! Nummer geordnet, ohne Doppelte); den genauen Abstand prüft der Aufrufer.
//!
//! Ein Raster statt eines R-Baums: Schemata sind auf dem Blatt gleichmässig dicht, das Raster baut sich in einem
//! Durchgang und lässt sich ohne Umbau nachführen (`insert`, `remove` je Nummer). Was über zu viele Eimer reicht (eine
//! absurd lange Linie), steht in einer eigenen Liste und ist bei jeder Abfrage dabei.

use crate::Rect;
use std::collections::HashMap;

/// So viele Eimer belegt ein Rechteck höchstens, sonst kommt es in die Liste der breiten.
const MAX_SPAN: i64 = 4096;
/// Berührt eine Abfrage mehr Eimer als das, liefert sie alle Nummern (der Aufrufer prüft ohnehin genau).
const MAX_QUERY: i64 = 400;

/// Rechtecke nach Nummer in Eimern.
#[derive(Clone, Debug)]
pub struct Grid {
    cell: f64,
    cells: HashMap<(i64, i64), Vec<u32>>,
    wide: Vec<u32>,
    /// grösste Nummer + 1
    len: u32,
}

/// Kantenlänge eines Eimers, wenn keine andere genannt ist (Blatteinheiten; ein paar Rasterschritte).
pub const DEFAULT_CELL: f64 = 40.0;

impl Default for Grid {
    fn default() -> Grid {
        Grid::new(DEFAULT_CELL)
    }
}

/// Zahl der Eimer von `a` bis `b` (ohne Überlauf, auch bei absurden Koordinaten).
fn span(a: i64, b: i64) -> i64 {
    b.saturating_sub(a).saturating_add(1)
}

impl Grid {
    /// Ein leeres Raster mit Eimern der Kantenlänge `cell` (Blatteinheiten).
    pub fn new(cell: f64) -> Grid {
        Grid { cell: if cell > 0.0 && cell.is_finite() { cell } else { DEFAULT_CELL }, cells: HashMap::new(), wide: Vec::new(), len: 0 }
    }

    /// Ein Raster aus Rechtecken, die Nummer ist der Platz in der Folge.
    pub fn from_rects(cell: f64, rects: impl IntoIterator<Item = Rect>) -> Grid {
        let mut g = Grid::new(cell);
        for (i, r) in rects.into_iter().enumerate() {
            g.insert(i as u32, r);
        }
        g
    }

    /// Eimer von x0 bis x1 und y0 bis y1; `None` bei nicht endlichen Werten.
    fn range(&self, r: &Rect) -> Option<(i64, i64, i64, i64)> {
        if !r.iter().all(|v| v.is_finite()) {
            return None;
        }
        let key = |v: f64| (v / self.cell).floor() as i64;
        Some((key(r[0].min(r[2])), key(r[0].max(r[2])), key(r[1].min(r[3])), key(r[1].max(r[3]))))
    }

    /// Das Rechteck `r` unter der Nummer `i` aufnehmen. Nicht endliche Rechtecke bleiben draussen.
    pub fn insert(&mut self, i: u32, r: Rect) {
        self.len = self.len.max(i.saturating_add(1));
        let Some((x0, x1, y0, y1)) = self.range(&r) else { return };
        if span(x0, x1).saturating_mul(span(y0, y1)) > MAX_SPAN {
            self.wide.push(i);
            return;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                self.cells.entry((cx, cy)).or_default().push(i);
            }
        }
    }

    /// Die Nummer `i` mit ihrem (beim Einfügen genannten) Rechteck `r` entfernen.
    pub fn remove(&mut self, i: u32, r: Rect) {
        let Some((x0, x1, y0, y1)) = self.range(&r) else { return };
        if span(x0, x1).saturating_mul(span(y0, y1)) > MAX_SPAN {
            self.wide.retain(|j| *j != i);
            return;
        }
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                if let Some(v) = self.cells.get_mut(&(cx, cy)) {
                    v.retain(|j| *j != i);
                    if v.is_empty() {
                        self.cells.remove(&(cx, cy));
                    }
                }
            }
        }
    }

    /// Nummern der Rechtecke, die `r` berühren können: nach Nummer geordnet, ohne Doppelte.
    pub fn query(&self, r: Rect) -> Vec<u32> {
        let Some((x0, x1, y0, y1)) = self.range(&r) else { return vec![] };
        if span(x0, x1).saturating_mul(span(y0, y1)) > MAX_QUERY {
            return (0..self.len).collect();
        }
        let mut out = self.wide.clone();
        for cx in x0..=x1 {
            for cy in y0..=y1 {
                if let Some(v) = self.cells.get(&(cx, cy)) {
                    out.extend_from_slice(v);
                }
            }
        }
        out.sort_unstable();
        out.dedup();
        out
    }

    /// Nummern der Rechtecke, die den Umkreis `reach` um `p` berühren können (Quadrat statt Kreis).
    pub fn near(&self, p: crate::P, reach: f64) -> Vec<u32> {
        self.query([p[0] - reach, p[1] - reach, p[0] + reach, p[1] + reach])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Abfrage findet dasselbe wie das Durchsuchen aller Rechtecke, auch nach Entfernen und für breite Rechtecke.
    #[test]
    fn query_finds_what_a_full_scan_finds() {
        let mut rects: Vec<Rect> = (0..300)
            .map(|i| {
                let (x, y) = ((i * 37 % 900) as f64, (i * 53 % 600) as f64);
                [x, y, x + (i % 7) as f64 * 9.0, y + (i % 5) as f64 * 11.0]
            })
            .collect();
        rects.push([-1e9, 5.0, 1e9, 5.0]);
        rects.push([f64::NAN, 0.0, 1.0, 1.0]);
        let mut g = Grid::from_rects(40.0, rects.iter().copied());
        let touches = |r: &Rect, q: &Rect| r.iter().all(|v| v.is_finite()) && r[0].min(r[2]) <= q[2] && r[0].max(r[2]) >= q[0] && r[1].min(r[3]) <= q[3] && r[1].max(r[3]) >= q[1];
        let check = |g: &Grid, gone: &[u32]| {
            for k in 0..80 {
                let (x, y) = ((k * 71 % 950) as f64 - 20.0, (k * 29 % 640) as f64 - 20.0);
                let q = [x, y, x + 12.0, y + 12.0];
                let got: Vec<u32> = g.query(q).into_iter().filter(|i| touches(&rects[*i as usize], &q)).collect();
                let want: Vec<u32> = (0..rects.len() as u32).filter(|i| !gone.contains(i) && touches(&rects[*i as usize], &q)).collect();
                assert_eq!(got, want, "Abfrage {q:?}");
            }
        };
        check(&g, &[]);
        for i in [3u32, 150, 300] {
            g.remove(i, rects[i as usize]);
        }
        check(&g, &[3, 150, 300]);
        // eine riesige Abfrage liefert alle Nummern
        assert_eq!(g.query([-1e6, -1e6, 1e6, 1e6]).len(), rects.len());
        assert!(g.query([f64::NAN, 0.0, 1.0, 1.0]).is_empty());
    }
}
