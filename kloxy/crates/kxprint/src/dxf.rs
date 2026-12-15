//! DXF export (R12 / AC1009, ASCII) of one page, coordinates in mm.
//! Lines become `LINE` entities (dashed lines on layer `GESTRICHELT`),
//! filled areas `SOLID` (triangle fan), texts `TEXT` with alignment and
//! rotation. Text is written in Windows-1252 (`$DWGCODEPAGE ANSI_1252`).

use kxmodel::draw::{Fill, Item, Prim};

const MM: f64 = 25.4 / 72.0;

fn n(v: f64) -> String {
    let r = (v * MM * 1000.0).round() / 1000.0;
    format!("{r}")
}

fn pair(out: &mut Vec<u8>, code: i32, val: &str) {
    out.extend_from_slice(format!("{code:>3}\r\n").as_bytes());
    out.extend_from_slice(val.as_bytes());
    out.extend_from_slice(b"\r\n");
}

fn pair_bytes(out: &mut Vec<u8>, code: i32, val: &[u8]) {
    out.extend_from_slice(format!("{code:>3}\r\n").as_bytes());
    out.extend_from_slice(val);
    out.extend_from_slice(b"\r\n");
}

/// Ein Eintrag einer DXF-Tabelle: schreibt seine Gruppen in den Ausgabepuffer.
type TableEntry = dyn Fn(&mut Vec<u8>);

fn table(out: &mut Vec<u8>, name: &str, entries: &[&TableEntry]) {
    pair(out, 0, "TABLE");
    pair(out, 2, name);
    pair(out, 70, &entries.len().to_string());
    for e in entries {
        e(out);
    }
    pair(out, 0, "ENDTAB");
}

/// DXF bytes of one page.
pub fn to_dxf(width: f64, height: f64, items: &[Item]) -> Vec<u8> {
    let mut o = Vec::new();
    // header
    pair(&mut o, 0, "SECTION");
    pair(&mut o, 2, "HEADER");
    pair(&mut o, 9, "$ACADVER");
    pair(&mut o, 1, "AC1009");
    pair(&mut o, 9, "$DWGCODEPAGE");
    pair(&mut o, 3, "ANSI_1252");
    pair(&mut o, 9, "$EXTMIN");
    pair(&mut o, 10, "0");
    pair(&mut o, 20, "0");
    pair(&mut o, 9, "$EXTMAX");
    pair(&mut o, 10, &n(width));
    pair(&mut o, 20, &n(height));
    pair(&mut o, 0, "ENDSEC");
    // tables: line types, layers, text style
    pair(&mut o, 0, "SECTION");
    pair(&mut o, 2, "TABLES");
    let ltype = |name: &'static str, desc: &'static str, pattern: &'static [f64]| {
        move |o: &mut Vec<u8>| {
            pair(o, 0, "LTYPE");
            pair(o, 2, name);
            pair(o, 70, "0");
            pair(o, 3, desc);
            pair(o, 72, "65");
            pair(o, 73, &pattern.len().to_string());
            pair(o, 40, &format!("{}", pattern.iter().map(|v| v.abs()).sum::<f64>()));
            for v in pattern {
                pair(o, 49, &format!("{v}"));
            }
        }
    };
    let cont = ltype("CONTINUOUS", "Solid line", &[]);
    let dash = ltype("DASHED", "__ __ __", &[4.0, -1.5]);
    table(&mut o, "LTYPE", &[&cont, &dash]);
    let layer = |name: &'static str, lt: &'static str, color: &'static str| {
        move |o: &mut Vec<u8>| {
            pair(o, 0, "LAYER");
            pair(o, 2, name);
            pair(o, 70, "0");
            pair(o, 62, color);
            pair(o, 6, lt);
        }
    };
    let l0 = layer("0", "CONTINUOUS", "7");
    let ld = layer("GESTRICHELT", "DASHED", "7");
    let lt = layer("TEXT", "CONTINUOUS", "7");
    table(&mut o, "LAYER", &[&l0, &ld, &lt]);
    let style = |o: &mut Vec<u8>| {
        pair(o, 0, "STYLE");
        pair(o, 2, "STANDARD");
        pair(o, 70, "0");
        pair(o, 40, "0");
        pair(o, 41, "1");
        pair(o, 50, "0");
        pair(o, 71, "0");
        pair(o, 42, "2.5");
        pair(o, 3, "arial.ttf");
        pair(o, 4, "");
    };
    table(&mut o, "STYLE", &[&style]);
    pair(&mut o, 0, "ENDSEC");
    // entities
    pair(&mut o, 0, "SECTION");
    pair(&mut o, 2, "ENTITIES");
    for it in items {
        match &it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                // white fills only cover the paper: left out (CAD colour 7 would draw them black)
                if let (Some(Fill::Solid(c)), true) = (fill, pts.len() >= 3) {
                    if *c == kxmodel::draw::Color::WHITE {
                        // fall through to the outline
                    } else {
                        // triangle fan as SOLIDs (R12 has no hatch)
                        for i in 1..pts.len() - 1 {
                            let (a, b, c) = (pts[0], pts[i], pts[i + 1]);
                            pair(&mut o, 0, "SOLID");
                            pair(&mut o, 8, "0");
                            for (k, p) in [a, b, c, c].iter().enumerate() {
                                pair(&mut o, 10 + k as i32, &n(p[0]));
                                pair(&mut o, 20 + k as i32, &n(p[1]));
                            }
                        }
                    }
                }
                let Some(st) = stroke else { continue };
                let layer = if st.dash.is_empty() { "0" } else { "GESTRICHELT" };
                let seg = |a: [f64; 2], b: [f64; 2], o: &mut Vec<u8>| {
                    pair(o, 0, "LINE");
                    pair(o, 8, layer);
                    pair(o, 10, &n(a[0]));
                    pair(o, 20, &n(a[1]));
                    pair(o, 11, &n(b[0]));
                    pair(o, 21, &n(b[1]));
                };
                for w in pts.windows(2) {
                    seg(w[0], w[1], &mut o);
                }
                if *closed && pts.len() > 2 {
                    seg(pts[pts.len() - 1], pts[0], &mut o);
                }
            }
            Prim::Text { origin, w, h, text, size, just, rotate, line, .. } => {
                let (sn, cs) = rotate.to_radians().sin_cos();
                for (i, l) in text.split('\n').enumerate() {
                    if l.trim().is_empty() {
                        continue;
                    }
                    let dx = match just {
                        1 => w.abs() / 2.0,
                        2 => w.abs(),
                        _ => 0.0,
                    };
                    let dy = h - size * 0.8 - i as f64 * size * line.max(1.0) * 1.15;
                    let x = origin[0] + dx * cs - dy * sn;
                    let y = origin[1] + dx * sn + dy * cs;
                    pair(&mut o, 0, "TEXT");
                    pair(&mut o, 8, "TEXT");
                    pair(&mut o, 10, &n(x));
                    pair(&mut o, 20, &n(y));
                    pair(&mut o, 40, &n(size * 0.72));
                    pair_bytes(&mut o, 1, &crate::pdf::win_ansi(l));
                    if *rotate != 0.0 {
                        pair(&mut o, 50, &format!("{rotate}"));
                    }
                    if *just == 1 || *just == 2 {
                        pair(&mut o, 72, &just.to_string());
                        pair(&mut o, 11, &n(x));
                        pair(&mut o, 21, &n(y));
                    }
                }
            }
            Prim::Placeholder { rect, .. } | Prim::Image { rect, .. } => {
                let r = rect;
                let c = [[r[0], r[1]], [r[0] + r[2], r[1]], [r[0] + r[2], r[1] + r[3]], [r[0], r[1] + r[3]]];
                for i in 0..4 {
                    pair(&mut o, 0, "LINE");
                    pair(&mut o, 8, "GESTRICHELT");
                    pair(&mut o, 10, &n(c[i][0]));
                    pair(&mut o, 20, &n(c[i][1]));
                    pair(&mut o, 11, &n(c[(i + 1) % 4][0]));
                    pair(&mut o, 21, &n(c[(i + 1) % 4][1]));
                }
            }
        }
    }
    pair(&mut o, 0, "ENDSEC");
    pair(&mut o, 0, "EOF");
    o
}
