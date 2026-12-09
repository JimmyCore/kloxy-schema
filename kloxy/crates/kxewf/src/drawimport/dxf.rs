//! DXF: entities, blocks with their inserts and attribute values.

use super::*;

/// Points of a bulged segment (DXF `42`): from `a` to `b`, without `a`.
pub(super) fn bulge_points(a: [f64; 2], b: [f64; 2], bulge: f64) -> Vec<[f64; 2]> {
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
pub(super) fn arc_of(start: f64, end: f64) -> (f64, f64) {
    let sweep = (end - start).rem_euclid(360.0);
    let sweep = if sweep < 1e-9 { 360.0 } else { sweep };
    ((90.0 - end).rem_euclid(360.0), sweep)
}

/// MTEXT without its formatting codes (`\P` new line, `{\fArial;…}`, `\~`).
pub(super) fn plain_mtext(s: &str) -> String {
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

/// Group codes of one DXF entity (code, value).
pub(super) type Groups<'a> = Vec<(i32, &'a str)>;

/// A block definition: base point and its entities.
pub(super) struct Block<'a> {
    base: [f64; 2],
    ents: Vec<(&'a str, Groups<'a>)>,
}

/// Blocks inside blocks deeper than this are skipped (also guards against a block that inserts itself).
pub(super) const MAX_BLOCK_DEPTH: usize = 8;

/// The entities of a section, from the pair after `2 <name>` up to `ENDSEC`.
pub(super) fn section<'a>(pairs: &[(i32, &'a str)], name: &str) -> Vec<(&'a str, Groups<'a>)> {
    let Some(start) = pairs.windows(2).position(|w| w[0] == (0, "SECTION") && w[1] == (2, name)) else { return Vec::new() };
    let mut ents: Vec<(&str, Groups)> = Vec::new();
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
    ents
}

/// Block definitions of the `BLOCKS` section by name (`BLOCK` … `ENDBLK`).
pub(super) fn blocks<'a>(pairs: &[(i32, &'a str)]) -> std::collections::HashMap<String, Block<'a>> {
    let mut out = std::collections::HashMap::new();
    let mut cur: Option<(String, Block)> = None;
    for (kind, g) in section(pairs, "BLOCKS") {
        match kind {
            "BLOCK" => {
                let name = g.iter().find(|p| p.0 == 2).map(|p| p.1.to_string()).unwrap_or_default();
                let num = |k: i32| g.iter().find(|p| p.0 == k).and_then(|p| p.1.parse::<f64>().ok()).unwrap_or(0.0);
                cur = Some((name, Block { base: [num(10), num(20)], ents: Vec::new() }));
            }
            "ENDBLK" => {
                if let Some((name, b)) = cur.take() {
                    out.insert(name, b);
                }
            }
            _ => {
                if let Some((_, b)) = cur.as_mut() {
                    b.ents.push((kind, g));
                }
            }
        }
    }
    out
}

/// Points of an EWF arc (start and sweep in degrees, 0 = top, clockwise).
pub(super) fn arc_points(c: [f64; 2], r: f64, start: f64, sweep: f64) -> Vec<[f64; 2]> {
    let n = ((sweep.abs() / 7.5).ceil() as usize).clamp(4, 48);
    (0..=n)
        .map(|i| {
            let a = (90.0 - (start + sweep * i as f64 / n as f64)).to_radians();
            [c[0] + r * a.cos(), c[1] + r * a.sin()]
        })
        .collect()
}

/// A shape under an affine matrix (block insert). Circles, ellipses and arcs stay what they are as long as the matrix
/// keeps them (same scale in x and y; arcs not mirrored; ellipses only turned by quarters), else they become polylines.
pub(super) fn transform(p: &Prim, m: &M) -> Prim {
    let (sx, sy) = ((m[0] * m[0] + m[1] * m[1]).sqrt(), (m[2] * m[2] + m[3] * m[3]).sqrt());
    let det = m[0] * m[3] - m[1] * m[2];
    let uniform = (sx - sy).abs() < 1e-9 * sx.max(1.0) && (m[0] * m[2] + m[1] * m[3]).abs() < 1e-9 * (sx * sy).max(1.0);
    let turn = m[1].atan2(m[0]).to_degrees();
    let quarter = (turn / 90.0 - (turn / 90.0).round()).abs() < 1e-9;
    match p {
        Prim::Line(a, b) => Prim::Line(apply(m, *a), apply(m, *b)),
        Prim::Poly(pts, closed) => Prim::Poly(pts.iter().map(|q| apply(m, *q)).collect(), *closed),
        Prim::Oval(c, rx, ry) => {
            if uniform && ((rx - ry).abs() < 1e-9 || quarter) {
                // a quarter turn swaps the axes
                let odd = (turn / 90.0).round().rem_euclid(2.0) == 1.0;
                let (rx, ry) = if odd { (*ry, *rx) } else { (*rx, *ry) };
                Prim::Oval(apply(m, *c), rx * sx, ry * sx)
            } else {
                let pts = (0..48)
                    .map(|i| {
                        let t = 2.0 * PI * i as f64 / 48.0;
                        apply(m, [c[0] + rx * t.cos(), c[1] + ry * t.sin()])
                    })
                    .collect();
                Prim::Poly(pts, true)
            }
        }
        Prim::Arc(c, r, start, sweep) => {
            if uniform && det > 0.0 {
                // counter-clockwise turn = EWF angles (clockwise from the top) go back
                Prim::Arc(apply(m, *c), r * sx, (start - turn).rem_euclid(360.0), *sweep)
            } else {
                Prim::Poly(arc_points(*c, *r, *start, *sweep).into_iter().map(|q| apply(m, q)).collect(), false)
            }
        }
        Prim::Text(q, t, s) => Prim::Text(apply(m, *q), t.clone(), s * sy),
    }
}

/// Reads the entities of a DXF file (text format) with the blocks they insert. Units from `$INSUNITS` (none: mm).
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
    let blocks = blocks(&pairs);
    let mut d = Drawing::default();
    entities(&section(&pairs, "ENTITIES"), &blocks, 0, &mut d);
    // drawing units → pt
    let f = move |p: [f64; 2]| [p[0] * unit, p[1] * unit];
    for p in &mut d.prims {
        p.map(&f, unit);
    }
    Ok(d)
}

/// Shapes of a list of entities in drawing units; `INSERT` brings in its block (with base point, scale, turn, rows
/// and columns), `ATTRIB` after it its visible values as text.
pub(super) fn entities(ents: &[(&str, Groups)], blocks: &std::collections::HashMap<String, Block>, depth: usize, d: &mut Drawing) {
    let num = |g: &[(i32, &str)], k: i32| g.iter().find(|p| p.0 == k).and_then(|p| p.1.parse::<f64>().ok());
    let mut i = 0;
    while i < ents.len() {
        let (kind, g) = (&ents[i].0, &ents[i].1);
        i += 1;
        match *kind {
            "LINE" => {
                if let (Some(x1), Some(y1), Some(x2), Some(y2)) = (num(g, 10), num(g, 20), num(g, 11), num(g, 21)) {
                    d.prims.push(Prim::Line([x1, y1], [x2, y2]));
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
                push_poly(d, &verts, closed, 1.0);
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
                push_poly(d, &verts, closed, 1.0);
            }
            "CIRCLE" => {
                if let (Some(x), Some(y), Some(r)) = (num(g, 10), num(g, 20), num(g, 40)) {
                    d.prims.push(Prim::Oval([x, y], r, r));
                }
            }
            "ARC" => {
                if let (Some(x), Some(y), Some(r), Some(a1), Some(a2)) = (num(g, 10), num(g, 20), num(g, 40), num(g, 50), num(g, 51)) {
                    let (s, w) = arc_of(a1, a2);
                    d.prims.push(Prim::Arc([x, y], r, s, w));
                }
            }
            "ELLIPSE" => {
                if let (Some(x), Some(y), Some(mx), Some(my), Some(ratio)) = (num(g, 10), num(g, 20), num(g, 11), num(g, 21), num(g, 40)) {
                    let (t0, t1) = (num(g, 41).unwrap_or(0.0), num(g, 42).unwrap_or(2.0 * PI));
                    let full = ((t1 - t0).rem_euclid(2.0 * PI)).abs() < 1e-6 || (t1 - t0 - 2.0 * PI).abs() < 1e-6;
                    let a = (mx * mx + my * my).sqrt();
                    if full && my.abs() < 1e-9 {
                        d.prims.push(Prim::Oval([x, y], a, a * ratio));
                    } else {
                        let rot = my.atan2(mx);
                        let span = if full { 2.0 * PI } else { (t1 - t0).rem_euclid(2.0 * PI) };
                        let pts: Vec<[f64; 2]> = (0..=48)
                            .map(|k| {
                                let t = t0 + span * k as f64 / 48.0;
                                let (ex, ey) = (a * t.cos(), a * ratio * t.sin());
                                [x + ex * rot.cos() - ey * rot.sin(), y + ex * rot.sin() + ey * rot.cos()]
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
                    xs.iter().zip(ys.iter()).map(|(x, y)| [*x, *y]).collect()
                };
                let fit = pick(11, 21);
                let pts = if fit.len() >= 2 { fit } else { pick(10, 20) };
                if pts.len() >= 2 {
                    d.prims.push(Prim::Poly(pts, num(g, 70).map(|f| f as i32 & 1 == 1).unwrap_or(false)));
                }
            }
            "TEXT" | "MTEXT" | "ATTRIB" => {
                // ATTRIB: the value of an attribute of the block before it; flag 1 = invisible
                if *kind == "ATTRIB" && num(g, 70).map(|f| f as i32 & 1 == 1).unwrap_or(false) {
                    continue;
                }
                let raw: String = g.iter().filter(|p| p.0 == 3 || p.0 == 1).map(|p| p.1).collect();
                let t = if *kind == "MTEXT" { plain_mtext(&raw) } else { raw };
                if let (Some(x), Some(y)) = (num(g, 10), num(g, 20)) {
                    if !t.trim().is_empty() {
                        let h = num(g, 40).unwrap_or(2.5);
                        // MTEXT is anchored at the top left
                        let y = if *kind == "MTEXT" { y - h } else { y };
                        d.prims.push(Prim::Text([x, y], t.trim().to_string(), h));
                    }
                }
            }
            "INSERT" => {
                let name = g.iter().find(|p| p.0 == 2).map(|p| p.1).unwrap_or("");
                let Some(b) = blocks.get(name).filter(|_| depth < MAX_BLOCK_DEPTH) else {
                    d.skipped += 1;
                    continue;
                };
                let mut inner = Drawing::default();
                entities(&b.ents, blocks, depth + 1, &mut inner);
                d.skipped += inner.skipped;
                let (sx, sy) = (num(g, 41).unwrap_or(1.0), num(g, 42).unwrap_or(1.0));
                let turn = num(g, 50).unwrap_or(0.0).to_radians();
                let (cols, rows) = (num(g, 70).unwrap_or(1.0).max(1.0) as usize, num(g, 71).unwrap_or(1.0).max(1.0) as usize);
                let (dc, dr) = (num(g, 44).unwrap_or(0.0), num(g, 45).unwrap_or(0.0));
                let (cos, sin) = (turn.cos(), turn.sin());
                // block point → base point to the origin, scale, turn, to the insertion point (and its row and column)
                let local: M = mul(&[cos, sin, -sin, cos, 0.0, 0.0], &mul(&[sx, 0.0, 0.0, sy, 0.0, 0.0], &[1.0, 0.0, 0.0, 1.0, -b.base[0], -b.base[1]]));
                for r in 0..rows.min(100) {
                    for c in 0..cols.min(100) {
                        let off = [c as f64 * dc, r as f64 * dr];
                        let at = [num(g, 10).unwrap_or(0.0) + off[0] * cos - off[1] * sin, num(g, 20).unwrap_or(0.0) + off[0] * sin + off[1] * cos];
                        let m = mul(&[1.0, 0.0, 0.0, 1.0, at[0], at[1]], &local);
                        d.prims.extend(inner.prims.iter().map(|p| transform(p, &m)));
                    }
                }
            }
            // ATTDEF: the attribute's template in a block (its values come as ATTRIB with the insert)
            "POINT" | "VERTEX" | "SEQEND" | "ATTDEF" => {}
            _ => d.skipped += 1,
        }
    }
}

pub(super) fn push_poly(d: &mut Drawing, verts: &[([f64; 2], f64)], closed: bool, unit: f64) {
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
