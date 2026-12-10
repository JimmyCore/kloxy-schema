//! Kopf eines Blatts: Papier, Zeichenrahmen, Pfade, Nullpunkt, Raster.

/// Werte aus dem Kopf eines Blatts, die fürs Zeichnen zählen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageHeader {
    pub number: String,
    pub format: String,
    pub paper: [f64; 4],
    pub frame: [f64; 4],
    /// x0, y0 (top of first path row), dx, dy of the column grid
    pub paths: [f64; 4],
    pub zero: [f64; 2],
    pub grid: f64,
}

impl PageHeader {
    /// The path columns of the sheet: left edge at the zero point, width, count up to the right edge of the frame.
    pub fn columns(&self) -> (f64, f64, i64) {
        let dx = self.path_width();
        let x0 = self.zero[0];
        let right = self.frame[0] + self.frame[2];
        (x0, dx, (((right - x0) / dx).round() as i64).max(1))
    }

    /// Breite eines Pfads (Spalte); ohne Angabe 200.
    pub fn path_width(&self) -> f64 {
        if self.paths[2] > 0.0 {
            self.paths[2]
        } else {
            200.0
        }
    }

    /// Nummer des ersten Pfads (am Nullpunkt `zero`): `paths` beginnt beim Pfad 0, also ist sie 1, wenn `paths` eine
    /// Breite vor dem Nullpunkt anfängt („paths -160 … 200“, Pfade 1–8), und 0, wenn beide gleich sind („paths 40 …
    /// 160“, Pfade 0–9). Ohne `paths` 1.
    pub fn first_path(&self) -> i64 {
        if self.paths[2] <= 0.0 {
            return 1;
        }
        ((self.zero[0] - self.paths[0]) / self.paths[2]).round() as i64
    }

    /// Pfadnummer an der Stelle `x`.
    pub fn path_at(&self, x: f64) -> i64 {
        let first = self.first_path();
        (((x - self.zero[0]) / self.path_width()).floor() as i64 + first).max(first)
    }

    /// x der Mitte des Pfads `col`.
    pub fn path_mid(&self, col: i64) -> f64 {
        let first = self.first_path();
        self.zero[0] + ((col.max(first) - first) as f64 + 0.5) * self.path_width()
    }

    /// Letzter Pfad im Zeichenrahmen.
    pub fn last_path(&self) -> i64 {
        let f = self.frame;
        self.first_path() + (((f[0] + f[2] - self.zero[0]) / self.path_width()).floor() as i64 - 1).max(0)
    }

    /// Hat das Blatt einen Zeichenrahmen (nicht ein leeres Formular)?
    pub fn has_frame(&self) -> bool {
        self.frame[2] > 200.0 && self.frame[3] > 200.0
    }

    /// Die Seite (Papier) als x0, y0, x1, y1: das Blatt, daneben gibt es keinen Platz (Regel `OffSheet`). `None` ohne
    /// Papier im Kopf.
    pub fn page_area(&self) -> Option<crate::Rect> {
        let p = self.paper;
        (p[2] > 0.0 && p[3] > 0.0).then(|| [p[0], p[1], p[0] + p[2], p[1] + p[3]])
    }
}

/// Liegt das Rechteck `r` (x0, y0, x1, y1, in beliebiger Ordnung) ganz in `area`, bis auf 0,5 pt? Dieselbe Grenze für
/// die Regel nach einem Schritt und die Vorschau davor.
pub fn fits(area: crate::Rect, r: crate::Rect) -> bool {
    const SLACK: f64 = 0.5;
    r[0].min(r[2]) >= area[0] - SLACK && r[1].min(r[3]) >= area[1] - SLACK && r[0].max(r[2]) <= area[2] + SLACK && r[1].max(r[3]) <= area[3] + SLACK
}
