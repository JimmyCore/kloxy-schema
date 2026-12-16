//! SVG: paths, basic shapes and texts under their transforms.

use super::*;

/// Numbers in an SVG attribute (`1.5-2`, `.5.5`, `1e-3` …).
pub(super) fn svg_nums(s: &str) -> Vec<f64> {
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

pub(super) fn transform_of(s: &str) -> M {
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
pub(super) fn length_pt(s: &str) -> Option<f64> {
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
pub(super) fn path_points(d: &str) -> Vec<(Vec<[f64; 2]>, bool)> {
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
pub(super) fn svg_arc(p: [f64; 2], e: [f64; 2], mut rx: f64, mut ry: f64, phi: f64, large: bool, sweep: bool) -> Vec<[f64; 2]> {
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

pub(super) fn walk(node: roxmltree::Node, m: &M, d: &mut Drawing) {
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
