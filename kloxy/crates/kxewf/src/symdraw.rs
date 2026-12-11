//! The drawing of a symbol as a list of shapes (symbol editor).
//!
//! The `stream` of a symbol is a sequence of drawing commands with *sticky* style lines (`lsize`,
//! `lkind`, `fkind` … stay in effect until set again, see `style`). Shapes make it editable:
//!
//! * [`parse_shapes`] reads the stream and gives every drawing command its resolved style;
//! * [`shape_lines`] writes the shapes back and sets only the style lines that changed, so deleting
//!   or inserting a shape cannot change the look of its neighbours.
//!
//! Lines, rectangles, ovals and texts can be created and changed (geometry, line width, dashes,
//! fill). Everything else (arcs, polygons, curves, rounded rectangles, points) is kept as it is and
//! can be moved and deleted. One limit: `radius` lines are modifiers of the next rounded rectangle
//! and stay with it; a later rounded rectangle that relied on the same `radius` loses it when the
//! first one is deleted.

use crate::draw::text_width;
use crate::num::{fmt_num, key_nums, parse_nums};
use crate::raw::Line;
use crate::style::{Attr, Style, ALL};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Rect,
    Oval,
    /// `rect` + `Text N`
    Text,
    /// Arc, RRect, Poly, CPath, Point (and unknown commands)
    Other(String),
}

#[derive(Clone, Debug)]
pub struct Shape {
    pub kind: ShapeKind,
    /// style that is in effect for this command (resolved)
    pub style: Style,
    /// modifier lines directly before the command (`radius`)
    pub pre: Vec<Line>,
    /// the command: one line, `rect` + `Text`, or `Poly N` + `pt` lines + `end`
    pub lines: Vec<Line>,
}

/// Pen of new shapes and what the editor changes on a selected one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pen {
    pub width: f64,
    pub dashed: bool,
    pub filled: bool,
}

impl Default for Pen {
    fn default() -> Self {
        Pen { width: 1.0, dashed: false, filled: false }
    }
}

/// Dash pattern for "gestrichelt" (as in EWF's own switches).
const DASH: &str = "5_3";

impl Pen {
    fn style(self) -> Style {
        let mut s = Style::initial();
        s.set(Attr::Lcaps, "1");
        s.set(Attr::Ljoin, "1");
        s.set(Attr::Lsize, &fmt_num(self.width));
        s.set(Attr::Lkind, if self.dashed { DASH } else { "0" });
        s.set(Attr::Fkind, if self.filled { "1" } else { "0" });
        s.set(Attr::Fcolor, "0");
        s
    }
}

impl Shape {
    /// Ein freies Zeichenobjekt eines Blatts als Symbolform (Linie, Rechteck, Oval, Text, Vieleck); `None` für alles
    /// andere (Bögen, Bilder, Geräteteile …). Strich und Füllung kommen aus dem Stil des Objekts.
    pub fn from_obj(o: &crate::doc::Obj) -> Option<Shape> {
        let st = &o.style;
        let on = |a: Attr| st.get(a).map(|v| v.trim() != "0" && !v.trim().is_empty()).unwrap_or(false);
        let pen = Pen { width: st.num(Attr::Lsize).unwrap_or(1.0), dashed: on(Attr::Lkind), filled: on(Attr::Fkind) };
        let kind = o.raw_kind();
        match crate::style::base_kind(&kind) {
            "Line" => o.raw_nums("line").filter(|n| n.len() >= 4).map(|n| Shape::line([n[0], n[1]], [n[2], n[3]], pen)),
            "Rect" => o.raw_nums("rect").filter(|n| n.len() >= 4).map(|n| Shape::rect([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen)),
            "Oval" => o.raw_nums("rect").filter(|n| n.len() >= 4).map(|n| Shape::oval([n[0], n[1]], [n[0] + n[2], n[1] + n[3]], pen)),
            "Text" => match (o.text(), o.raw_nums("rect")) {
                (Some(t), Some(n)) if n.len() >= 2 && !t.trim().is_empty() => Some(Shape::text([n[0], n[1]], &t, st.num(Attr::Tsize).unwrap_or(12.0))),
                _ => None,
            },
            "Poly" => {
                let pts: Vec<Vec<f64>> = o.rec.lines.iter().filter(|l| l.key_str() == "pt").map(|l| parse_nums(l.value())).filter(|n| n.len() >= 2).collect();
                (pts.len() >= 2).then(|| {
                    let mut lines = vec![Line::new(format!("Poly {}", pts.len()))];
                    lines.extend(pts.iter().map(|p| Line::new(key_nums("pt", &[p[0], p[1]]))));
                    lines.push(Line::new("end"));
                    let mut s = Shape::line([0.0, 0.0], [0.0, 0.0], pen);
                    s.kind = ShapeKind::Other("Poly".into());
                    s.lines = lines;
                    s
                })
            }
            _ => None,
        }
    }

    pub fn line(a: [f64; 2], b: [f64; 2], pen: Pen) -> Shape {
        Shape { kind: ShapeKind::Line, style: pen.style(), pre: vec![], lines: vec![Line::new(key_nums("Line", &[a[0], a[1], b[0], b[1]]))] }
    }

    /// `p0` and `p1` are opposite corners in any order.
    pub fn rect(p0: [f64; 2], p1: [f64; 2], pen: Pen) -> Shape {
        let r = norm_rect(p0, p1);
        Shape { kind: ShapeKind::Rect, style: pen.style(), pre: vec![], lines: vec![Line::new(key_nums("Rect", &r))] }
    }

    pub fn oval(p0: [f64; 2], p1: [f64; 2], pen: Pen) -> Shape {
        let r = norm_rect(p0, p1);
        Shape { kind: ShapeKind::Oval, style: pen.style(), pre: vec![], lines: vec![Line::new(key_nums("Oval", &r))] }
    }

    /// A text with its lower left corner at `at`.
    pub fn text(at: [f64; 2], text: &str, size: f64) -> Shape {
        let mut st = Style::initial();
        st.set(Attr::Tfont, "Helvetica");
        st.set(Attr::Tsize, &fmt_num(size));
        st.set(Attr::Tjust, "0");
        let w = text.split('\n').map(|l| text_width(l, size)).fold(0.0, f64::max).ceil() + 2.0;
        let h = (size * text.split('\n').count() as f64).ceil();
        let payload = crate::text::display_to_payload(text).into_bytes();
        Shape { kind: ShapeKind::Text, style: st, pre: vec![], lines: vec![Line::new(key_nums("rect", &[at[0], at[1], w, h])), Line::with_payload("Text", payload)] }
    }

    /// Vieleck durch `pts`; `closed` schliesst es (der erste Punkt wird am Ende wiederholt, wie EWF es schreibt).
    pub fn poly(pts: &[[f64; 2]], closed: bool, pen: Pen) -> Shape {
        let mut all: Vec<[f64; 2]> = pts.to_vec();
        if closed && pts.len() > 2 && pts.first() != pts.last() {
            all.push(pts[0]);
        }
        let mut lines = vec![Line::new(format!("Poly {}", all.len()))];
        lines.extend(all.iter().map(|p| Line::new(key_nums("pt", p))));
        lines.push(Line::new("end"));
        Shape { kind: ShapeKind::Other("Poly".into()), style: pen.style(), pre: vec![], lines }
    }

    /// Bogen in der Ellipse `rect` (x y b h), Anfang `start` und Länge `sweep` in Grad (0 = oben, im Uhrzeigersinn).
    pub fn arc(rect: [f64; 4], start: f64, sweep: f64, pen: Pen) -> Shape {
        let mut st = pen.style();
        st.set(Attr::Fkind, "0");
        Shape { kind: ShapeKind::Other("Arc".into()), style: st, pre: vec![], lines: vec![Line::new(key_nums("Arc", &[rect[0], rect[1], rect[2], rect[3], start, sweep]))] }
    }

    /// Ist die Form ein Vieleck (`Poly`)?
    pub fn is_poly(&self) -> bool {
        matches!(&self.kind, ShapeKind::Other(k) if k == "Poly")
    }

    /// Ist die Form ein Bogen (`Arc`)?
    pub fn is_arc(&self) -> bool {
        matches!(&self.kind, ShapeKind::Other(k) if k == "Arc")
    }

    /// Punkte eines Vielecks oder einer Kurve (`pt`-Zeilen).
    pub fn points(&self) -> Vec<[f64; 2]> {
        self.lines.iter().filter(|l| l.key_str() == "pt").map(|l| parse_nums(l.value())).filter(|n| n.len() >= 2).map(|n| [n[0], n[1]]).collect()
    }

    /// Setzt die Punkte eines Vielecks; Stil und Vorspann bleiben.
    pub fn set_points(&mut self, pts: &[[f64; 2]], closed: bool) {
        if !self.is_poly() {
            return;
        }
        let pre = std::mem::take(&mut self.pre);
        let style = self.style.clone();
        *self = Shape::poly(pts, closed, self.pen());
        self.style = style;
        self.pre = pre;
    }

    fn head(&self) -> &Line {
        &self.lines[0]
    }

    /// The numbers of the command (`Line`: x1 y1 x2 y2; `Rect`/`Oval`/`rect`: x y w h).
    pub fn nums(&self) -> Vec<f64> {
        parse_nums(self.head().value())
    }

    pub fn set_nums(&mut self, v: &[f64]) {
        let key = match &self.kind {
            ShapeKind::Line => "Line",
            ShapeKind::Rect => "Rect",
            ShapeKind::Oval => "Oval",
            ShapeKind::Text => "rect",
            ShapeKind::Other(k) if k == "Arc" => "Arc",
            ShapeKind::Other(_) => return,
        };
        self.lines[0] = Line::new(key_nums(key, v));
    }

    /// Bounding box `[x0, y0, x1, y1]`.
    pub fn bbox(&self) -> [f64; 4] {
        match &self.kind {
            ShapeKind::Line => {
                let n = self.nums();
                if n.len() < 4 {
                    return [0.0; 4];
                }
                [n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])]
            }
            ShapeKind::Rect | ShapeKind::Oval | ShapeKind::Text => {
                let n = self.nums();
                if n.len() < 4 {
                    return [0.0; 4];
                }
                [n[0], n[1], n[0] + n[2], n[1] + n[3]]
            }
            ShapeKind::Other(_) => {
                let mut pts: Vec<[f64; 2]> = Vec::new();
                for l in &self.lines {
                    if l.key_str() == "pt" {
                        let n = parse_nums(l.value());
                        if n.len() >= 2 {
                            pts.push([n[0], n[1]]);
                        }
                    }
                }
                if pts.is_empty() {
                    let n = self.nums();
                    if n.len() >= 4 && matches!(self.kind, ShapeKind::Other(ref k) if k != "Point") {
                        return [n[0], n[1], n[0] + n[2], n[1] + n[3]];
                    }
                    if n.len() >= 2 {
                        return [n[0] - 1.5, n[1] - 1.5, n[0] + 1.5, n[1] + 1.5];
                    }
                    return [0.0; 4];
                }
                let mut b = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
                for p in pts {
                    b = [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])];
                }
                b
            }
        }
    }

    pub fn is_filled(&self) -> bool {
        self.style.get(Attr::Fkind).map(|v| v.trim() != "0" && !v.trim().is_empty()).unwrap_or(false)
    }

    pub fn pen(&self) -> Pen {
        Pen { width: self.style.num(Attr::Lsize).unwrap_or(1.0), dashed: self.style.get(Attr::Lkind).map(|v| v.trim() != "0").unwrap_or(false), filled: self.is_filled() }
    }

    pub fn set_pen(&mut self, p: Pen) {
        self.style.set(Attr::Lsize, &fmt_num(p.width));
        self.style.set(Attr::Lkind, if p.dashed { DASH } else { "0" });
        if matches!(self.kind, ShapeKind::Rect | ShapeKind::Oval) || self.is_poly() {
            self.style.set(Attr::Fkind, if p.filled { "1" } else { "0" });
            if p.filled && self.style.get(Attr::Fcolor).is_none() {
                self.style.set(Attr::Fcolor, "0");
            }
        }
    }

    /// Whether `p` is on the shape (within `tol`): near the outline, inside when filled.
    pub fn hit(&self, p: [f64; 2], tol: f64) -> bool {
        let b = self.bbox();
        match &self.kind {
            ShapeKind::Line => {
                let n = self.nums();
                n.len() >= 4 && dist_to_segment(p, [n[0], n[1]], [n[2], n[3]]) <= tol
            }
            ShapeKind::Rect => {
                let inside = p[0] >= b[0] - tol && p[0] <= b[2] + tol && p[1] >= b[1] - tol && p[1] <= b[3] + tol;
                if !inside {
                    return false;
                }
                self.is_filled() || (p[0] - b[0]).abs() <= tol || (p[0] - b[2]).abs() <= tol || (p[1] - b[1]).abs() <= tol || (p[1] - b[3]).abs() <= tol
            }
            ShapeKind::Oval => {
                let (rx, ry) = (((b[2] - b[0]) / 2.0).max(0.5), ((b[3] - b[1]) / 2.0).max(0.5));
                let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
                let d = (((p[0] - cx) / rx).powi(2) + ((p[1] - cy) / ry).powi(2)).sqrt();
                if self.is_filled() {
                    d <= 1.0 + tol / rx.min(ry)
                } else {
                    (d - 1.0).abs() * rx.min(ry) <= tol
                }
            }
            ShapeKind::Text | ShapeKind::Other(_) => p[0] >= b[0] - tol && p[0] <= b[2] + tol && p[1] >= b[1] - tol && p[1] <= b[3] + tol,
        }
    }

    /// Moves the shape: `Line` moves both ends, `pt` lines of polygons and curves, and the corner
    /// (first two numbers) of `Rect`, `Oval`, `rect`, `Arc`, `RRect` and `Point`.
    pub fn translate(&mut self, dx: f64, dy: f64) {
        for l in self.lines.iter_mut() {
            let key = l.key_str().to_string();
            let count = match key.as_str() {
                "Line" => 4,
                "pt" | "Rect" | "Oval" | "rect" | "Arc" | "RRect" | "Point" => 2,
                _ => continue,
            };
            let mut n = parse_nums(l.value());
            if n.len() < count {
                continue;
            }
            for j in (0..count).step_by(2) {
                n[j] += dx;
                n[j + 1] += dy;
            }
            *l = Line::new(key_nums(&key, &n));
        }
    }

    /// Short description for lists: "Linie 0 0 → 20 -10".
    pub fn describe(&self) -> String {
        let n = self.nums();
        let f = |i: usize| n.get(i).map(|v| fmt_num(*v)).unwrap_or_default();
        match &self.kind {
            ShapeKind::Line => format!("Linie {} {} → {} {}", f(0), f(1), f(2), f(3)),
            ShapeKind::Rect => format!("Rechteck {} {}, {}×{}", f(0), f(1), f(2), f(3)),
            ShapeKind::Oval => format!("Oval {} {}, {}×{}", f(0), f(1), f(2), f(3)),
            ShapeKind::Text => format!("Text „{}“", self.lines.get(1).and_then(|l| l.payload.as_ref()).map(|p| crate::text::payload_to_display(&crate::text::decode(p))).unwrap_or_default()),
            ShapeKind::Other(k) => match k.as_str() {
                "Poly" => "Polygon".into(),
                "CPath" => "Kurve".into(),
                "Arc" => "Bogen".into(),
                "RRect" => "Rechteck, abgerundet".into(),
                "Point" => "Punkt".into(),
                o => o.into(),
            },
        }
    }
}

fn norm_rect(a: [f64; 2], b: [f64; 2]) -> [f64; 4] {
    [a[0].min(b[0]), a[1].min(b[1]), (a[0] - b[0]).abs(), (a[1] - b[1]).abs()]
}

fn dist_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 { 0.0 } else { (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0) };
    ((p[0] - (a[0] + t * dx)).powi(2) + (p[1] - (a[1] + t * dy)).powi(2)).sqrt()
}

/// Reads the drawing commands of a symbol's `stream` (the lines after `stream`).
pub fn parse_shapes(raw: &[Line]) -> Vec<Shape> {
    let mut cur = Style::initial();
    let mut pre: Vec<Line> = Vec::new();
    let mut out: Vec<Shape> = Vec::new();
    let mut i = 0;
    while i < raw.len() {
        let l = &raw[i];
        let key = l.key_str().to_string();
        if let Some(a) = Attr::from_key(l.key()) {
            cur.set(a, &l.value_str());
            i += 1;
            continue;
        }
        match key.as_str() {
            // the origin line at the start of the stream
            "pt" if out.is_empty() && pre.is_empty() && parse_nums(l.value()) == [0.0, 0.0] => i += 1,
            "Line" | "Rect" | "Oval" | "Arc" | "RRect" | "Point" => {
                let kind = match key.as_str() {
                    "Line" => ShapeKind::Line,
                    "Rect" => ShapeKind::Rect,
                    "Oval" => ShapeKind::Oval,
                    k => ShapeKind::Other(k.to_string()),
                };
                out.push(Shape { kind, style: cur.clone(), pre: std::mem::take(&mut pre), lines: vec![l.clone()] });
                i += 1;
            }
            "Poly" | "CPath" | "QPath" => {
                let mut lines = vec![l.clone()];
                i += 1;
                while i < raw.len() && raw[i].key_str() == "pt" {
                    lines.push(raw[i].clone());
                    i += 1;
                }
                if i < raw.len() && raw[i].is("end") {
                    lines.push(raw[i].clone());
                    i += 1;
                }
                out.push(Shape { kind: ShapeKind::Other(key), style: cur.clone(), pre: std::mem::take(&mut pre), lines });
            }
            "rect" if raw.get(i + 1).map(|n| n.key_str() == "Text").unwrap_or(false) => {
                out.push(Shape { kind: ShapeKind::Text, style: cur.clone(), pre: std::mem::take(&mut pre), lines: vec![l.clone(), raw[i + 1].clone()] });
                i += 2;
            }
            // a cabinet component (`rect` + `Comp rail`)
            "rect" if raw.get(i + 1).map(|n| n.key_str() == "Comp").unwrap_or(false) => {
                out.push(Shape { kind: ShapeKind::Other("Comp".into()), style: cur.clone(), pre: std::mem::take(&mut pre), lines: vec![l.clone(), raw[i + 1].clone()] });
                i += 2;
            }
            _ => {
                pre.push(l.clone());
                i += 1;
            }
        }
    }
    // modifier lines without a command: keep them
    if !pre.is_empty() {
        out.push(Shape { kind: ShapeKind::Other("?".into()), style: cur, pre: vec![], lines: pre });
    }
    out
}

/// The `stream` lines of the shapes: only style lines that changed are written.
pub fn shape_lines(shapes: &[Shape]) -> Vec<Line> {
    let mut cur = Style::initial();
    let mut out: Vec<Line> = Vec::new();
    for s in shapes {
        for a in ALL {
            if let Some(v) = s.style.get(a) {
                if cur.get(a) != Some(v) {
                    out.push(Line::new(format!("{} {}", a.key(), a.format_value(v))));
                    cur.set(a, v);
                }
            }
        }
        out.extend(s.pre.iter().cloned());
        out.extend(s.lines.iter().cloned());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polygons_and_arcs_are_written_and_read_back() {
        let pen = Pen { width: 0.5, dashed: false, filled: true };
        let tri = Shape::poly(&[[0.0, 0.0], [10.0, 0.0], [5.0, 8.0]], true, pen);
        let arc = Shape::arc([-5.0, -5.0, 10.0, 10.0], 90.0, 180.0, Pen::default());
        let back = parse_shapes(&shape_lines(&[tri.clone(), arc.clone()]));
        assert_eq!(back.len(), 2);
        assert!(back[0].is_poly() && back[1].is_arc());
        assert_eq!(back[0].points(), [[0.0, 0.0], [10.0, 0.0], [5.0, 8.0], [0.0, 0.0]]);
        assert!(back[0].is_filled() && (back[0].pen().width - 0.5).abs() < 1e-9);
        assert_eq!(back[1].nums(), [-5.0, -5.0, 10.0, 10.0, 90.0, 180.0]);
        assert_eq!(back[0].bbox(), [0.0, 0.0, 10.0, 8.0]);
        // Punkte und Bogen ändern: Stil bleibt
        let mut p = back[0].clone();
        p.set_points(&[[0.0, 0.0], [20.0, 0.0]], false);
        assert_eq!(p.points().len(), 2);
        assert!(p.is_filled());
        let mut a = back[1].clone();
        a.set_nums(&[0.0, 0.0, 20.0, 20.0, 0.0, 90.0]);
        assert_eq!(a.nums(), [0.0, 0.0, 20.0, 20.0, 0.0, 90.0]);
        a.translate(5.0, 5.0);
        assert_eq!(a.nums()[..2], [5.0, 5.0]);
    }
}
