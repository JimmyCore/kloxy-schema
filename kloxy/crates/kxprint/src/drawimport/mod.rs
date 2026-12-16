//! Drawings from other programs as simple shapes for the symbol editor: DXF (AutoCAD and every CAD program)
//! and SVG (Inkscape, Illustrator, the browser). Read is what a symbol needs: lines, polylines, circles, arcs, ellipses,
//! texts; curves become polylines; blocks (`INSERT`) with their attribute values. Hatches, dimensions, images are counted
//! as skipped.
//!
//! Coordinates come out in pt with y up (like a symbol), see [`Drawing::fit`] to centre and scale them.

use std::f64::consts::PI;

mod dxf;
mod svg;

pub use dxf::*;
pub use svg::*;

/// One shape of an imported drawing (pt, y up).
#[derive(Clone, Debug, PartialEq)]
pub enum Prim {
    Line([f64; 2], [f64; 2]),
    Poly(Vec<[f64; 2]>, bool),
    /// ellipse with centre and radii (axis parallel)
    Oval([f64; 2], f64, f64),
    /// circle arc: centre, radius, start and sweep in degrees (0 = top, clockwise, like EWF's `Arc`)
    Arc([f64; 2], f64, f64, f64),
    /// text: baseline start, text, size
    Text([f64; 2], String, f64),
}

impl Prim {
    fn points(&self) -> Vec<[f64; 2]> {
        match self {
            Prim::Line(a, b) => vec![*a, *b],
            Prim::Poly(p, _) => p.clone(),
            Prim::Oval(c, rx, ry) => vec![[c[0] - rx, c[1] - ry], [c[0] + rx, c[1] + ry]],
            Prim::Arc(c, r, _, _) => vec![[c[0] - r, c[1] - r], [c[0] + r, c[1] + r]],
            Prim::Text(p, t, s) => vec![*p, [p[0] + t.chars().count() as f64 * s * 0.55, p[1] + s]],
        }
    }

    fn map(&mut self, f: &dyn Fn([f64; 2]) -> [f64; 2], k: f64) {
        match self {
            Prim::Line(a, b) => {
                *a = f(*a);
                *b = f(*b);
            }
            Prim::Poly(p, _) => p.iter_mut().for_each(|q| *q = f(*q)),
            Prim::Oval(c, rx, ry) => {
                *c = f(*c);
                *rx *= k;
                *ry *= k;
            }
            Prim::Arc(c, r, _, _) => {
                *c = f(*c);
                *r *= k;
            }
            Prim::Text(p, _, s) => {
                *p = f(*p);
                *s *= k;
            }
        }
    }
}

/// An imported drawing.
#[derive(Clone, Debug, Default)]
pub struct Drawing {
    pub prims: Vec<Prim>,
    /// objects that were not taken (hatches, dimensions, images, unknown blocks …)
    pub skipped: usize,
}

impl Drawing {
    /// Outline (x0, y0, x1, y1), `None` when empty.
    pub fn bbox(&self) -> Option<[f64; 4]> {
        let pts: Vec<[f64; 2]> = self.prims.iter().flat_map(|p| p.points()).filter(|p| p[0].is_finite() && p[1].is_finite()).collect();
        if pts.is_empty() {
            return None;
        }
        Some(pts.iter().fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]))
    }

    /// Centres the drawing on the origin and scales it so that its larger side is at most `max` pt (a drawing in mm
    /// of a whole cabinet becomes a symbol); `max <= 0` keeps the size. Returns the factor.
    pub fn fit(&mut self, max: f64) -> f64 {
        let Some(b) = self.bbox() else { return 1.0 };
        let side = (b[2] - b[0]).max(b[3] - b[1]);
        let k = if max > 0.0 && side > max { max / side } else { 1.0 };
        let (cx, cy) = ((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0);
        let f = move |p: [f64; 2]| [round((p[0] - cx) * k), round((p[1] - cy) * k)];
        for p in &mut self.prims {
            p.map(&f, k);
        }
        k
    }
}

pub(super) fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

pub(super) const MM: f64 = 72.0 / 25.4;

/// Affine matrix (a b c d e f) as in SVG: x' = a x + c y + e, y' = b x + d y + f.
pub(super) type M = [f64; 6];
pub(super) const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

pub(super) fn mul(m: &M, n: &M) -> M {
    [m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5]]
}

pub(super) fn apply(m: &M, p: [f64; 2]) -> [f64; 2] {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dxf(body: &str) -> Vec<u8> {
        format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n").into_bytes()
    }

    #[test]
    fn dxf_lines_circles_arcs_polylines_texts() {
        let d = read_dxf(&dxf(
            "0\nLINE\n8\n0\n10\n0\n20\n0\n11\n10\n21\n0\n0\nCIRCLE\n10\n5\n20\n5\n40\n2\n0\nARC\n10\n0\n20\n0\n40\n5\n50\n0\n51\n90\n0\nLWPOLYLINE\n90\n3\n70\n1\n10\n0\n20\n0\n10\n10\n20\n0\n10\n10\n20\n10\n0\nTEXT\n10\n1\n20\n2\n40\n3.5\n1\nK1\n0\nINSERT\n2\nBLOCK\n",
        ))
        .unwrap();
        assert_eq!(d.skipped, 1);
        assert_eq!(d.prims.len(), 5);
        assert_eq!(d.prims[0], Prim::Line([0.0, 0.0], [10.0 * MM, 0.0]));
        assert!(matches!(d.prims[1], Prim::Oval(c, r, _) if (c[0] - 5.0 * MM).abs() < 1e-9 && (r - 2.0 * MM).abs() < 1e-9));
        // 0°..90° counter-clockwise from +x = from the top (0) clockwise to the right (90)
        assert!(matches!(d.prims[2], Prim::Arc(_, _, s, w) if s.abs() < 1e-9 && (w - 90.0).abs() < 1e-9));
        assert!(matches!(&d.prims[3], Prim::Poly(p, true) if p.len() == 3));
        assert!(matches!(&d.prims[4], Prim::Text(_, t, s) if t == "K1" && (*s - 3.5 * MM).abs() < 1e-9));
        assert!(read_dxf(b"hallo").is_err());
    }

    /// DXF with a BLOCKS section before the entities.
    fn dxf_blocks(blocks: &str, body: &str) -> Vec<u8> {
        format!("0\nSECTION\n2\nHEADER\n9\n$INSUNITS\n70\n4\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n{blocks}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n").into_bytes()
    }

    fn close(a: [f64; 2], b: [f64; 2]) -> bool {
        (a[0] - b[0]).abs() < 1e-6 && (a[1] - b[1]).abs() < 1e-6
    }

    #[test]
    fn dxf_blocks_are_inserted_with_base_point_scale_turn_and_mirror() {
        // block K: line (10,0)-(20,0), circle at (10,0) r 2, arc 0..90 at (10,0) r 5; base point (10,0)
        let k = "0\nBLOCK\n2\nK\n70\n0\n10\n10\n20\n0\n0\nLINE\n10\n10\n20\n0\n11\n20\n21\n0\n0\nCIRCLE\n10\n10\n20\n0\n40\n2\n0\nARC\n10\n10\n20\n0\n40\n5\n50\n0\n51\n90\n0\nENDBLK\n";
        // plain at (100,50); scaled 2 and turned 90° at (0,0); mirrored (x -1) at (0,0)
        let body = "0\nINSERT\n2\nK\n10\n100\n20\n50\n0\nINSERT\n2\nK\n10\n0\n20\n0\n41\n2\n42\n2\n50\n90\n0\nINSERT\n2\nK\n10\n0\n20\n0\n41\n-1\n";
        let d = read_dxf(&dxf_blocks(k, body)).unwrap();
        assert_eq!(d.skipped, 0, "{:?}", d.prims);
        assert_eq!(d.prims.len(), 9);
        let p = |x: f64, y: f64| [x * MM, y * MM];
        // plain: base point (10,0) lands on (100,50)
        assert!(matches!(d.prims[0], Prim::Line(a, b) if close(a, p(100.0, 50.0)) && close(b, p(110.0, 50.0))), "{:?}", d.prims[0]);
        assert!(matches!(d.prims[1], Prim::Oval(c, r, _) if close(c, p(100.0, 50.0)) && (r - 2.0 * MM).abs() < 1e-6));
        assert!(matches!(d.prims[2], Prim::Arc(_, _, s, w) if s.abs() < 1e-9 && (w - 90.0).abs() < 1e-9));
        // scale 2, turned 90° counter-clockwise: the line points up, the arc starts a quarter earlier (EWF: clockwise)
        assert!(matches!(d.prims[3], Prim::Line(a, b) if close(a, p(0.0, 0.0)) && close(b, p(0.0, 20.0))), "{:?}", d.prims[3]);
        assert!(matches!(d.prims[4], Prim::Oval(_, r, _) if (r - 4.0 * MM).abs() < 1e-6));
        assert!(matches!(d.prims[5], Prim::Arc(_, r, s, w) if (r - 10.0 * MM).abs() < 1e-6 && (s - 270.0).abs() < 1e-9 && (w - 90.0).abs() < 1e-9), "{:?}", d.prims[5]);
        // mirrored: the line points left, the arc becomes a polyline (mirrored arcs run the other way)
        assert!(matches!(d.prims[6], Prim::Line(a, b) if close(a, p(0.0, 0.0)) && close(b, p(-10.0, 0.0))), "{:?}", d.prims[6]);
        let Prim::Poly(arc, false) = &d.prims[8] else { panic!("{:?}", d.prims[8]) };
        // the arc 0..90° from (15,0) to (10,5), mirrored: from (-5,0) to (0,5)
        assert!(arc.iter().any(|q| close(*q, p(-5.0, 0.0))) && arc.iter().any(|q| close(*q, p(0.0, 5.0))), "{arc:?}");
    }

    #[test]
    fn dxf_nested_blocks_arrays_attributes_and_self_reference() {
        // A: a line (0,0)-(1,0) with an attribute template; B: A at (10,0); S inserts itself
        let blocks = "0\nBLOCK\n2\nA\n10\n0\n20\n0\n0\nLINE\n10\n0\n20\n0\n11\n1\n21\n0\n0\nATTDEF\n10\n0\n20\n1\n40\n1\n1\n?\n2\nBMK\n0\nENDBLK\n\
0\nBLOCK\n2\nB\n10\n0\n20\n0\n0\nINSERT\n2\nA\n10\n10\n20\n0\n0\nENDBLK\n\
0\nBLOCK\n2\nS\n10\n0\n20\n0\n0\nLINE\n10\n0\n20\n0\n11\n0\n21\n1\n0\nINSERT\n2\nS\n10\n0\n20\n0\n0\nENDBLK\n";
        // B at (0,5); A as 3 columns x 2 rows, spacing 2 and 4, with a visible and an invisible attribute value;
        // S once; a block that does not exist
        let body = "0\nINSERT\n2\nB\n10\n0\n20\n5\n\
0\nINSERT\n66\n1\n2\nA\n10\n0\n20\n0\n70\n3\n71\n2\n44\n2\n45\n4\n0\nATTRIB\n10\n0\n20\n1\n40\n1\n1\n-K1\n2\nBMK\n70\n0\n0\nATTRIB\n10\n0\n20\n2\n40\n1\n1\ngeheim\n2\nX\n70\n1\n0\nSEQEND\n\
0\nINSERT\n2\nS\n10\n0\n20\n0\n0\nINSERT\n2\nGibtsNicht\n10\n0\n20\n0\n";
        let d = read_dxf(&dxf_blocks(blocks, body)).unwrap();
        let p = |x: f64, y: f64| [x * MM, y * MM];
        let lines: Vec<([f64; 2], [f64; 2])> = d.prims.iter().filter_map(|q| if let Prim::Line(a, b) = q { Some((*a, *b)) } else { None }).collect();
        // nested: A in B at (0,5) → (10,5)-(11,5)
        assert!(lines.iter().any(|(a, b)| close(*a, p(10.0, 5.0)) && close(*b, p(11.0, 5.0))), "{lines:?}");
        // array: 6 copies, the last at column 2, row 1 → (4,4)
        for (c, r) in [(0.0, 0.0), (2.0, 0.0), (4.0, 0.0), (0.0, 4.0), (2.0, 4.0), (4.0, 4.0)] {
            assert!(lines.iter().any(|(a, _)| close(*a, p(c, r))), "({c},{r}) {lines:?}");
        }
        // the visible attribute value is a text, the invisible one and the template are not
        let texts: Vec<&str> = d.prims.iter().filter_map(|q| if let Prim::Text(_, t, _) = q { Some(t.as_str()) } else { None }).collect();
        assert_eq!(texts, vec!["-K1"]);
        // the self-insert stops at the depth limit; it and the missing block count as skipped
        let s_lines = lines.iter().filter(|(a, b)| close(*a, p(0.0, 0.0)) && close(*b, p(0.0, 1.0))).count();
        assert_eq!(s_lines, MAX_BLOCK_DEPTH);
        assert_eq!(d.skipped, 2, "{:?}", d.prims.len());
    }

    #[test]
    fn dxf_bulge_becomes_an_arc() {
        // half circle from (0,0) to (10,0), bulge 1
        let d = read_dxf(&dxf("0\nLWPOLYLINE\n90\n2\n70\n0\n10\n0\n20\n0\n42\n1\n10\n10\n20\n0\n")).unwrap();
        let Prim::Poly(p, false) = &d.prims[0] else { panic!("{:?}", d.prims) };
        assert!(p.len() > 5);
        let r = 5.0 * MM;
        assert!(p.iter().all(|q| (((q[0] - r).powi(2) + q[1].powi(2)).sqrt() - r).abs() < 1e-6));
        assert!((p.last().unwrap()[0] - 10.0 * MM).abs() < 1e-9);
    }

    #[test]
    fn svg_shapes_with_transform_and_units() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="20mm" height="20mm" viewBox="0 0 20 20">
            <g transform="translate(10,10)"><circle cx="0" cy="0" r="5"/><line x1="-5" y1="0" x2="5" y2="0"/></g>
            <rect x="0" y="0" width="4" height="2"/><path d="M0 0 L10 0 l0 10 z M 1 1 C 2 2 3 2 4 1"/>
            <text x="1" y="19" font-size="3">-K1</text><image href="x.png"/></svg>"#;
        let d = read_svg(svg.as_bytes()).unwrap();
        assert_eq!(d.skipped, 1);
        // circle centre (10,10) mm → pt, y flipped
        assert!(matches!(d.prims[0], Prim::Oval(c, rx, _) if (c[0] - 10.0 * MM).abs() < 1e-9 && (c[1] + 10.0 * MM).abs() < 1e-9 && (rx - 5.0 * MM).abs() < 1e-9));
        assert!(matches!(d.prims[1], Prim::Line(a, b) if (a[0] - 5.0 * MM).abs() < 1e-9 && (b[0] - 15.0 * MM).abs() < 1e-9));
        assert!(matches!(&d.prims[2], Prim::Poly(p, true) if p.len() == 4));
        assert!(matches!(&d.prims[3], Prim::Poly(p, true) if p.len() == 3));
        assert!(matches!(&d.prims[4], Prim::Poly(p, false) if p.len() == 13));
        assert!(matches!(&d.prims[5], Prim::Text(_, t, s) if t == "-K1" && (*s - 3.0 * MM).abs() < 1e-9));
        assert!(read_svg(b"<html/>").is_err());
    }

    #[test]
    fn fit_centres_and_scales() {
        let mut d = Drawing { prims: vec![Prim::Line([100.0, 100.0], [500.0, 100.0]), Prim::Oval([300.0, 200.0], 50.0, 50.0)], skipped: 0 };
        let k = d.fit(40.0);
        assert!((k - 0.1).abs() < 1e-9);
        let b = d.bbox().unwrap();
        assert!((b[0] + 20.0).abs() < 1e-6 && (b[2] - 20.0).abs() < 1e-6);
        assert!(matches!(d.prims[1], Prim::Oval(_, r, _) if (r - 5.0).abs() < 1e-9));
    }
}
