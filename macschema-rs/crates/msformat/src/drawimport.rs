//! Drawings from other programs as simple shapes for the symbol editor (plan S7): DXF (AutoCAD and every CAD program)
//! and SVG (Inkscape, Illustrator, the browser). Read is what a symbol needs: lines, polylines, circles, arcs, ellipses,
//! texts; curves become polylines. Blocks, hatches, dimensions, images are counted as skipped.
//!
//! Coordinates come out in pt with y up (like a symbol), see [`Drawing::fit`] to centre and scale them.

use std::f64::consts::PI;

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
    /// objects that were not taken (blocks, hatches, dimensions, images …)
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

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

const MM: f64 = 72.0 / 25.4;

// ------------------------------------------------------------------ DXF

/// Points of a bulged segment (DXF `42`): from `a` to `b`, without `a`.
fn bulge_points(a: [f64; 2], b: [f64; 2], bulge: f64) -> Vec<[f64; 2]> {
    if bulge.abs() < 1e-9 {
        return vec![b];
    }
    let theta = 4.0 * bulge.atan();
    let chord = ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt();
    if chord < 1e-12 {
        return vec![b];
    }
    let r = chord / (2.0 * (theta / 2.0).sin());
    let mid = [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let h = r * (theta / 2.0).cos();
    let n = [-(b[1] - a[1]) / chord, (b[0] - a[0]) / chord];
    let c = [mid[0] + n[0] * h, mid[1] + n[1] * h];
    let a0 = (a[1] - c[1]).atan2(a[0] - c[0]);
    let steps = ((theta.abs() / (PI / 12.0)).ceil() as usize).clamp(2, 48);
    (1..=steps)
        .map(|i| {
            let t = a0 + theta * i as f64 / steps as f64;
            if i == steps {
                b
            } else {
                [c[0] + r.abs() * t.cos(), c[1] + r.abs() * t.sin()]
            }
        })
        .collect()
}

/// Math angles (degrees, counter-clockwise from +x) of a circle arc to EWF's start and sweep (0 = top, clockwise).
fn arc_of(start: f64, end: f64) -> (f64, f64) {
    let sweep = (end - start).rem_euclid(360.0);
    let sweep = if sweep < 1e-9 { 360.0 } else { sweep };
    ((90.0 - end).rem_euclid(360.0), sweep)
}

/// MTEXT without its formatting codes (`\P` new line, `{\fArial;…}`, `\~`).
fn plain_mtext(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '{' | '}' => {}
            '\\' => match it.next() {
                Some('P') => out.push('\n'),
                Some('~') => out.push(' '),
                Some('\\') => out.push('\\'),
                Some('{') => out.push('{'),
                Some('}') => out.push('}'),
                // codes with an argument up to ';' (font, height, colour …)
                Some(_) => {
                    for d in it.by_ref() {
                        if d == ';' {
                            break;
                        }
                    }
                }
                None => {}
            },
            c => out.push(c),
        }
    }
    out
}

/// Reads the entities of a DXF file (text format). Units from `$INSUNITS` (none: mm).
pub fn read_dxf(bytes: &[u8]) -> Result<Drawing, String> {
    let text = String::from_utf8(bytes.to_vec()).unwrap_or_else(|e| e.into_bytes().iter().map(|&b| b as char).collect());
    if bytes.starts_with(b"AutoCAD Binary DXF") {
        return Err("Binäres DXF wird nicht gelesen: im Zeichenprogramm als DXF (Text) speichern.".into());
    }
    let lines: Vec<&str> = text.lines().map(|l| l.trim()).collect();
    let pairs: Vec<(i32, &str)> = lines.chunks(2).filter(|c| c.len() == 2).filter_map(|c| c[0].parse::<i32>().ok().map(|k| (k, c[1]))).collect();
    if !pairs.iter().any(|p| p.0 == 0 && p.1 == "SECTION") {
        return Err("keine DXF-Datei".into());
    }
    // units
    let mut unit = MM;
    if let Some(i) = pairs.iter().position(|p| p.0 == 9 && p.1 == "$INSUNITS") {
        if let Some(v) = pairs.get(i + 1).and_then(|p| p.1.parse::<i32>().ok()) {
            unit = match v {
                1 => 72.0,
                2 => 72.0 * 12.0,
                5 => MM * 10.0,
                6 => MM * 1000.0,
                _ => MM,
            };
        }
    }
    // entities
    let Some(start) = pairs.windows(2).position(|w| w[0] == (0, "SECTION") && w[1] == (2, "ENTITIES")) else { return Ok(Drawing::default()) };
    let mut ents: Vec<(&str, Vec<(i32, &str)>)> = Vec::new();
    for &(k, v) in &pairs[start + 2..] {
        if k == 0 {
            if v == "ENDSEC" {
                break;
            }
            ents.push((v, Vec::new()));
        } else if let Some(e) = ents.last_mut() {
            e.1.push((k, v));
        }
    }
    let num = |g: &[(i32, &str)], k: i32| g.iter().find(|p| p.0 == k).and_then(|p| p.1.parse::<f64>().ok());
    let pt = |x: f64, y: f64| [x * unit, y * unit];
    let mut d = Drawing::default();
    let mut i = 0;
    while i < ents.len() {
        let (kind, g) = (&ents[i].0, &ents[i].1);
        i += 1;
        match *kind {
            "LINE" => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (num(g, 10), num(g, 20), num(g, 11), num(g, 21)) {
                    d.prims.push(Prim::Line(pt(x1, y1), pt(x2, y2)));
                }
            }
            "LWPOLYLINE" => {
                let closed = num(g, 70).map(|f| f as i32 & 1 == 1).unwrap_or(false);
                let mut verts: Vec<([f64; 2], f64)> = Vec::new();
                for &(k, v) in g {
                    let v = v.parse::<f64>().unwrap_or(0.0);
                    match k {
                        10 => verts.push(([v, 0.0], 0.0)),
                        20 => {
                            if let Some(l) = verts.last_mut() {
                                l.0[1] = v;
                            }
                        }
                        42 => {
                            if let Some(l) = verts.last_mut() {
                                l.1 = v;
                            }
                        }
                        _ => {}
                    }
                }
                push_poly(&mut d, &verts, closed, unit);
            }
            "POLYLINE" => {
                let closed = num(g, 70).map(|f| f as i32 & 1 == 1).unwrap_or(false);
                let mut verts = Vec::new();
                while i < ents.len() && ents[i].0 == "VERTEX" {
                    let v = &ents[i].1;
                    verts.push(([num(v, 10).unwrap_or(0.0), num(v, 20).unwrap_or(0.0)], num(v, 42).unwrap_or(0.0)));
                    i += 1;
                }
                if i < ents.len() && ents[i].0 == "SEQEND" {
                    i += 1;
                }
                push_poly(&mut d, &verts, closed, unit);
            }
            "CIRCLE" => {
                if let (Some(x), Some(y), Some(r)) = (num(g, 10), num(g, 20), num(g, 40)) {
                    d.prims.push(Prim::Oval(pt(x, y), r * unit, r * unit));
                }
            }
            "ARC" => {
                if let (Some(x), Some(y), Some(r), Some(a1), Some(a2)) = (num(g, 10), num(g, 20), num(g, 40), num(g, 50), num(g, 51)) {
                    let (s, w) = arc_of(a1, a2);
                    d.prims.push(Prim::Arc(pt(x, y), r * unit, s, w));
                }
            }
            "ELLIPSE" => {
                if let (Some(x), Some(y), Some(mx), Some(my), Some(ratio)) = (num(g, 10), num(g, 20), num(g, 11), num(g, 21), num(g, 40)) {
                    let (t0, t1) = (num(g, 41).unwrap_or(0.0), num(g, 42).unwrap_or(2.0 * PI));
                    let full = ((t1 - t0).rem_euclid(2.0 * PI)).abs() < 1e-6 || (t1 - t0 - 2.0 * PI).abs() < 1e-6;
                    let a = (mx * mx + my * my).sqrt();
                    if full && my.abs() < 1e-9 {
                        d.prims.push(Prim::Oval(pt(x, y), a * unit, a * ratio * unit));
                    } else {
                        let rot = my.atan2(mx);
                        let span = if full { 2.0 * PI } else { (t1 - t0).rem_euclid(2.0 * PI) };
                        let pts: Vec<[f64; 2]> = (0..=48)
                            .map(|k| {
                                let t = t0 + span * k as f64 / 48.0;
                                let (ex, ey) = (a * t.cos(), a * ratio * t.sin());
                                pt(x + ex * rot.cos() - ey * rot.sin(), y + ex * rot.sin() + ey * rot.cos())
                            })
                            .collect();
                        d.prims.push(Prim::Poly(pts, full));
                    }
                }
            }
            "SPLINE" => {
                // fit points when there are, else the control polygon
                let pick = |kx: i32, ky: i32| -> Vec<[f64; 2]> {
                    let xs: Vec<f64> = g.iter().filter(|p| p.0 == kx).filter_map(|p| p.1.parse().ok()).collect();
                    let ys: Vec<f64> = g.iter().filter(|p| p.0 == ky).filter_map(|p| p.1.parse().ok()).collect();
                    xs.iter().zip(ys.iter()).map(|(x, y)| pt(*x, *y)).collect()
                };
                let fit = pick(11, 21);
                let pts = if fit.len() >= 2 { fit } else { pick(10, 20) };
                if pts.len() >= 2 {
                    d.prims.push(Prim::Poly(pts, num(g, 70).map(|f| f as i32 & 1 == 1).unwrap_or(false)));
                }
            }
            "TEXT" | "MTEXT" => {
                let raw: String = g.iter().filter(|p| p.0 == 3 || p.0 == 1).map(|p| p.1).collect();
                let t = if *kind == "MTEXT" { plain_mtext(&raw) } else { raw };
                if let (Some(x), Some(y)) = (num(g, 10), num(g, 20)) {
                    if !t.trim().is_empty() {
                        let h = num(g, 40).unwrap_or(2.5) * unit;
                        // MTEXT is anchored at the top left
                        let y = if *kind == "MTEXT" { y * unit - h } else { y * unit };
                        d.prims.push(Prim::Text([x * unit, y], t.trim().to_string(), h));
                    }
                }
            }
            "POINT" | "VERTEX" | "SEQEND" => {}
            _ => d.skipped += 1,
        }
    }
    Ok(d)
}

fn push_poly(d: &mut Drawing, verts: &[([f64; 2], f64)], closed: bool, unit: f64) {
    if verts.len() < 2 {
        return;
    }
    let mut pts = vec![verts[0].0];
    let n = verts.len();
    let segs = if closed { n } else { n - 1 };
    for k in 0..segs {
        let (a, bulge) = verts[k];
        let b = verts[(k + 1) % n].0;
        pts.extend(bulge_points(a, b, bulge));
    }
    if closed && pts.len() > 2 && pts.first() == pts.last() {
        pts.pop();
    }
    let pts: Vec<[f64; 2]> = pts.iter().map(|p| [p[0] * unit, p[1] * unit]).collect();
    if pts.len() == 2 && !closed {
        d.prims.push(Prim::Line(pts[0], pts[1]));
    } else {
        d.prims.push(Prim::Poly(pts, closed));
    }
}

// ------------------------------------------------------------------ SVG

/// Affine matrix (a b c d e f) as in SVG: x' = a x + c y + e, y' = b x + d y + f.
type M = [f64; 6];
const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

fn mul(m: &M, n: &M) -> M {
    [m[0] * n[0] + m[2] * n[1], m[1] * n[0] + m[3] * n[1], m[0] * n[2] + m[2] * n[3], m[1] * n[2] + m[3] * n[3], m[0] * n[4] + m[2] * n[5] + m[4], m[1] * n[4] + m[3] * n[5] + m[5]]
}

fn apply(m: &M, p: [f64; 2]) -> [f64; 2] {
    [m[0] * p[0] + m[2] * p[1] + m[4], m[1] * p[0] + m[3] * p[1] + m[5]]
}

/// Numbers in an SVG attribute (`1.5-2`, `.5.5`, `1e-3` …).
fn svg_nums(s: &str) -> Vec<f64> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_ascii_digit() || c == b'-' || c == b'+' || c == b'.' {
            let st = i;
            i += 1;
            let mut dot = c == b'.';
            while i < b.len() {
                let d = b[i];
                if d.is_ascii_digit() {
                    i += 1;
                } else if d == b'.' && !dot {
                    dot = true;
                    i += 1;
                } else if (d == b'e' || d == b'E') && i + 1 < b.len() && (b[i + 1].is_ascii_digit() || b[i + 1] == b'-' || b[i + 1] == b'+') {
                    i += 2;
                    dot = true;
                } else {
                    break;
                }
            }
            if let Ok(v) = s[st..i].parse::<f64>() {
                out.push(v);
            }
        } else {
            i += 1;
        }
    }
    out
}

fn transform_of(s: &str) -> M {
    let mut m = ID;
    for part in s.split(')') {
        let Some((name, args)) = part.split_once('(') else { continue };
        let v = svg_nums(args);
        let g = |i: usize, d: f64| v.get(i).copied().unwrap_or(d);
        let t: M = match name.trim().trim_start_matches(',').trim() {
            "matrix" if v.len() >= 6 => [v[0], v[1], v[2], v[3], v[4], v[5]],
            "translate" => [1.0, 0.0, 0.0, 1.0, g(0, 0.0), g(1, 0.0)],
            "scale" => [g(0, 1.0), 0.0, 0.0, g(1, g(0, 1.0)), 0.0, 0.0],
            "rotate" => {
                let a = g(0, 0.0).to_radians();
                let (cx, cy) = (g(1, 0.0), g(2, 0.0));
                let r = [a.cos(), a.sin(), -a.sin(), a.cos(), 0.0, 0.0];
                mul(&mul(&[1.0, 0.0, 0.0, 1.0, cx, cy], &r), &[1.0, 0.0, 0.0, 1.0, -cx, -cy])
            }
            "skewX" => [1.0, 0.0, g(0, 0.0).to_radians().tan(), 1.0, 0.0, 0.0],
            "skewY" => [1.0, g(0, 0.0).to_radians().tan(), 0.0, 1.0, 0.0, 0.0],
            _ => ID,
        };
        m = mul(&m, &t);
    }
    m
}

/// Length with unit in pt (`10mm`, `12pt`, `20` = px).
fn length_pt(s: &str) -> Option<f64> {
    let s = s.trim();
    let v = svg_nums(s).first().copied()?;
    Some(
        v * if s.ends_with("mm") {
            MM
        } else if s.ends_with("cm") {
            MM * 10.0
        } else if s.ends_with("in") {
            72.0
        } else if s.ends_with("pt") {
            1.0
        } else if s.ends_with('%') {
            return None;
        } else {
            0.75
        },
    )
}

/// Subpaths of an SVG path (`d`), curves flattened.
fn path_points(d: &str) -> Vec<(Vec<[f64; 2]>, bool)> {
    let mut toks: Vec<Result<char, f64>> = Vec::new();
    let mut num = String::new();
    let flush = |num: &mut String, toks: &mut Vec<Result<char, f64>>| {
        if !num.is_empty() {
            toks.extend(svg_nums(num).into_iter().map(Err));
            num.clear();
        }
    };
    for c in d.chars() {
        if c.is_ascii_alphabetic() && c != 'e' && c != 'E' {
            flush(&mut num, &mut toks);
            toks.push(Ok(c));
        } else {
            num.push(c);
        }
    }
    flush(&mut num, &mut toks);
    let mut out: Vec<(Vec<[f64; 2]>, bool)> = Vec::new();
    let mut cur: Vec<[f64; 2]> = Vec::new();
    let (mut p, mut start) = ([0.0, 0.0], [0.0, 0.0]);
    let mut last_ctrl: Option<[f64; 2]> = None;
    let mut cmd = 'M';
    let mut i = 0;
    let n = |i: &mut usize| -> Option<f64> {
        match toks.get(*i) {
            Some(Err(v)) => {
                *i += 1;
                Some(*v)
            }
            _ => None,
        }
    };
    let cubic = |a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]| -> Vec<[f64; 2]> {
        (1..=12)
            .map(|k| {
                let t = k as f64 / 12.0;
                let u = 1.0 - t;
                [u * u * u * a[0] + 3.0 * u * u * t * b[0] + 3.0 * u * t * t * c[0] + t * t * t * d[0], u * u * u * a[1] + 3.0 * u * u * t * b[1] + 3.0 * u * t * t * c[1] + t * t * t * d[1]]
            })
            .collect()
    };
    while i < toks.len() {
        if let Ok(c) = toks[i] {
            cmd = c;
            i += 1;
            if c == 'Z' || c == 'z' {
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), true));
                }
                p = start;
                last_ctrl = None;
                continue;
            }
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { p } else { [0.0, 0.0] };
        let before = i;
        match cmd.to_ascii_uppercase() {
            'M' => {
                let (Some(x), Some(y)) = (n(&mut i), n(&mut i)) else { break };
                if cur.len() > 1 {
                    out.push((std::mem::take(&mut cur), false));
                }
                cur.clear();
                p = [base[0] + x, base[1] + y];
                start = p;
                cur.push(p);
                // further pairs after a moveto are linetos
                cmd = if rel { 'l' } else { 'L' };
                last_ctrl = None;
            }
            'L' => {
                let (Some(x), Some(y)) = (n(&mut i), n(&mut i)) else { break };
                p = [base[0] + x, base[1] + y];
                cur.push(p);
                last_ctrl = None;
            }
            'H' => {
                let Some(x) = n(&mut i) else { break };
                p = [base[0] + x, p[1]];
                cur.push(p);
                last_ctrl = None;
            }
            'V' => {
                let Some(y) = n(&mut i) else { break };
                p = [p[0], if rel { p[1] + y } else { y }];
                cur.push(p);
                last_ctrl = None;
            }
            'C' | 'S' => {
                let c1 = if cmd.eq_ignore_ascii_case(&'C') {
                    let (Some(x), Some(y)) = (n(&mut i), n(&mut i)) else { break };
                    [base[0] + x, base[1] + y]
                } else {
                    last_ctrl.map(|c| [2.0 * p[0] - c[0], 2.0 * p[1] - c[1]]).unwrap_or(p)
                };
                let (Some(x2), Some(y2), Some(x), Some(y)) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i)) else { break };
                let (c2, e) = ([base[0] + x2, base[1] + y2], [base[0] + x, base[1] + y]);
                cur.extend(cubic(p, c1, c2, e));
                last_ctrl = Some(c2);
                p = e;
            }
            'Q' | 'T' => {
                let q = if cmd.eq_ignore_ascii_case(&'Q') {
                    let (Some(x), Some(y)) = (n(&mut i), n(&mut i)) else { break };
                    [base[0] + x, base[1] + y]
                } else {
                    last_ctrl.map(|c| [2.0 * p[0] - c[0], 2.0 * p[1] - c[1]]).unwrap_or(p)
                };
                let (Some(x), Some(y)) = (n(&mut i), n(&mut i)) else { break };
                let e = [base[0] + x, base[1] + y];
                let c1 = [p[0] + 2.0 / 3.0 * (q[0] - p[0]), p[1] + 2.0 / 3.0 * (q[1] - p[1])];
                let c2 = [e[0] + 2.0 / 3.0 * (q[0] - e[0]), e[1] + 2.0 / 3.0 * (q[1] - e[1])];
                cur.extend(cubic(p, c1, c2, e));
                last_ctrl = Some(q);
                p = e;
            }
            'A' => {
                let (Some(rx), Some(ry), Some(phi), Some(large), Some(sweep), Some(x), Some(y)) = (n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i), n(&mut i)) else { break };
                let e = [base[0] + x, base[1] + y];
                cur.extend(svg_arc(p, e, rx.abs(), ry.abs(), phi, large != 0.0, sweep != 0.0));
                p = e;
                last_ctrl = None;
            }
            _ => {
                i += 1;
            }
        }
        if i == before {
            i += 1;
        }
    }
    if cur.len() > 1 {
        out.push((cur, false));
    }
    out
}

/// Points of an SVG elliptical arc (endpoint form), without the start point.
fn svg_arc(p: [f64; 2], e: [f64; 2], mut rx: f64, mut ry: f64, phi: f64, large: bool, sweep: bool) -> Vec<[f64; 2]> {
    if rx < 1e-12 || ry < 1e-12 || (p[0] - e[0]).abs() + (p[1] - e[1]).abs() < 1e-12 {
        return vec![e];
    }
    let (sp, cp) = phi.to_radians().sin_cos();
    let (dx, dy) = ((p[0] - e[0]) / 2.0, (p[1] - e[1]) / 2.0);
    let (x1, y1) = (cp * dx + sp * dy, -sp * dx + cp * dy);
    let lam = x1 * x1 / (rx * rx) + y1 * y1 / (ry * ry);
    if lam > 1.0 {
        rx *= lam.sqrt();
        ry *= lam.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * y1 * y1 - ry * ry * x1 * x1).max(0.0);
    let den = rx * rx * y1 * y1 + ry * ry * x1 * x1;
    let mut co = if den > 0.0 { (num / den).sqrt() } else { 0.0 };
    if large == sweep {
        co = -co;
    }
    let (cx1, cy1) = (co * rx * y1 / ry, -co * ry * x1 / rx);
    let c = [cp * cx1 - sp * cy1 + (p[0] + e[0]) / 2.0, sp * cx1 + cp * cy1 + (p[1] + e[1]) / 2.0];
    let ang = |ux: f64, uy: f64| uy.atan2(ux);
    let t1 = ang((x1 - cx1) / rx, (y1 - cy1) / ry);
    let mut dt = ang((-x1 - cx1) / rx, (-y1 - cy1) / ry) - t1;
    if sweep && dt < 0.0 {
        dt += 2.0 * PI;
    } else if !sweep && dt > 0.0 {
        dt -= 2.0 * PI;
    }
    let steps = ((dt.abs() / (PI / 12.0)).ceil() as usize).clamp(2, 48);
    (1..=steps)
        .map(|k| {
            if k == steps {
                return e;
            }
            let t = t1 + dt * k as f64 / steps as f64;
            let (x, y) = (rx * t.cos(), ry * t.sin());
            [cp * x - sp * y + c[0], sp * x + cp * y + c[1]]
        })
        .collect()
}

/// Reads an SVG drawing. Units: px (0.75 pt) unless `width` with a unit and `viewBox` set the scale.
pub fn read_svg(bytes: &[u8]) -> Result<Drawing, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "SVG-Datei ist kein UTF-8".to_string())?;
    let opt = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let doc = roxmltree::Document::parse_with_options(text, opt).map_err(|e| format!("keine SVG-Datei: {e}"))?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return Err("keine SVG-Datei".into());
    }
    // user units → pt, y down → up
    let vb = root.attribute("viewBox").map(svg_nums).filter(|v| v.len() == 4 && v[2] > 0.0 && v[3] > 0.0);
    let k = match (vb.as_ref(), root.attribute("width").and_then(length_pt)) {
        (Some(v), Some(w)) => w / v[2],
        _ => 0.75,
    };
    let top: M = mul(&[k, 0.0, 0.0, -k, 0.0, 0.0], &vb.map(|v| [1.0, 0.0, 0.0, 1.0, -v[0], -v[1]]).unwrap_or(ID));
    let mut d = Drawing::default();
    walk(root, &top, &mut d);
    Ok(d)
}

fn walk(node: roxmltree::Node, m: &M, d: &mut Drawing) {
    for c in node.children().filter(|c| c.is_element()) {
        let m = match c.attribute("transform") {
            Some(t) => mul(m, &transform_of(t)),
            None => *m,
        };
        if c.attribute("display") == Some("none") || c.attribute("visibility") == Some("hidden") {
            continue;
        }
        let f = |a: &str| c.attribute(a).and_then(|v| svg_nums(v).first().copied()).unwrap_or(0.0);
        let poly = |d: &mut Drawing, pts: Vec<[f64; 2]>, closed: bool| {
            let pts: Vec<[f64; 2]> = pts.into_iter().map(|p| apply(&m, p)).collect();
            if pts.len() == 2 && !closed {
                d.prims.push(Prim::Line(pts[0], pts[1]));
            } else if pts.len() >= 2 {
                d.prims.push(Prim::Poly(pts, closed));
            }
        };
        let axis_parallel = m[1].abs() < 1e-9 && m[2].abs() < 1e-9;
        match c.tag_name().name() {
            "g" | "a" | "switch" => walk(c, &m, d),
            "line" => poly(d, vec![[f("x1"), f("y1")], [f("x2"), f("y2")]], false),
            "rect" => {
                let (x, y, w, h) = (f("x"), f("y"), f("width"), f("height"));
                if w > 0.0 && h > 0.0 {
                    poly(d, vec![[x, y], [x + w, y], [x + w, y + h], [x, y + h]], true);
                }
            }
            "circle" | "ellipse" => {
                let (cx, cy) = (f("cx"), f("cy"));
                let (rx, ry) = if c.tag_name().name() == "circle" { (f("r"), f("r")) } else { (f("rx"), f("ry")) };
                if rx <= 0.0 || ry <= 0.0 {
                    continue;
                }
                if axis_parallel {
                    d.prims.push(Prim::Oval(apply(&m, [cx, cy]), (rx * m[0]).abs(), (ry * m[3]).abs()));
                } else {
                    let pts = (0..32).map(|k| (k as f64 / 32.0 * 2.0 * PI).sin_cos()).map(|(s, co)| [cx + rx * co, cy + ry * s]).collect();
                    poly(d, pts, true);
                }
            }
            "polyline" | "polygon" => {
                let v = svg_nums(c.attribute("points").unwrap_or(""));
                poly(d, v.chunks(2).filter(|p| p.len() == 2).map(|p| [p[0], p[1]]).collect(), c.tag_name().name() == "polygon");
            }
            "path" => {
                for (pts, closed) in path_points(c.attribute("d").unwrap_or("")) {
                    poly(d, pts, closed);
                }
            }
            "text" => {
                let t: String = c.descendants().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<Vec<_>>().join("");
                let size = c
                    .attribute("font-size")
                    .and_then(|s| svg_nums(s).first().copied())
                    .or_else(|| c.attribute("style").and_then(|s| s.split(';').find_map(|p| p.trim().strip_prefix("font-size:")).and_then(|v| svg_nums(v).first().copied())))
                    .unwrap_or(12.0);
                if !t.trim().is_empty() {
                    let scale = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
                    d.prims.push(Prim::Text(apply(&m, [f("x"), f("y")]), t.split_whitespace().collect::<Vec<_>>().join(" "), size * scale));
                }
            }
            "defs" | "style" | "title" | "desc" | "metadata" | "clipPath" | "mask" | "symbol" | "marker" | "linearGradient" | "radialGradient" | "pattern" | "filter" => {}
            _ => d.skipped += 1,
        }
    }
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
