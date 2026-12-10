//! Drawing of list objects (frame, header, cell texts).

use super::prim::{Color, Prim, Stroke, P};
use super::texts::payload_text;
use crate::doc::Obj;
use crate::num::parse_nums;
use crate::style::{Attr, Style};

/// Draws a EWF list (`Obj List`): frame, header with column titles,
/// column/row lines (kind suffixes `box`, `col`, `row`) and cell texts from
/// `lists`. Rotated lists (`rotate 90`) turn counter clockwise around the
/// upper left corner of their rect (measured on EWF's PDF output).
pub(super) fn list_prims(o: &Obj, lists: &dyn crate::lists::ListSource, out: &mut Vec<Prim>) {
    let num = |k: &str| o.raw_nums(k).and_then(|v| v.first().copied());
    let Some(r) = o.raw_nums("rect").filter(|v| v.len() >= 4) else { return };
    let kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
    let header = num("header").unwrap_or(40.0);
    let height = num("height").unwrap_or(16.0);
    let count = num("count").unwrap_or(0.0).max(0.0) as usize;
    let parts: Vec<&str> = kind.split('_').collect();
    let (boxed, col_lines, row_lines) = (parts.contains(&"box"), parts.contains(&"col"), parts.contains(&"row"));

    struct Col {
        name: String,
        width: f64,
        cell: Style,
        title: Style,
        text: String,
    }
    // rows and columns; styles are sticky through the column blocks:
    // cell style = state at `title`, title style = state at `end`
    let mut rows: Vec<i64> = Vec::new();
    let mut cols: Vec<Col> = Vec::new();
    let mut st = o.style.clone();
    let mut in_rows = false;
    let mut cur: Option<Col> = None;
    let mut in_title = false;
    for l in &o.rec.lines {
        let k = l.key();
        if in_rows {
            match k {
                b"row" => rows.push(l.value_str().trim().parse().unwrap_or(0)),
                b"end" => in_rows = false,
                _ => {}
            }
            continue;
        }
        if cur.is_some() {
            match k {
                b"width" => cur.as_mut().unwrap().width = parse_nums(l.value()).first().copied().unwrap_or(0.0),
                b"title" => {
                    cur.as_mut().unwrap().cell = st.clone();
                    in_title = true;
                }
                b"text" => cur.as_mut().unwrap().text = payload_text(l),
                b"end" => {
                    let mut c = cur.take().unwrap();
                    c.title = st.clone();
                    if !in_title {
                        c.cell = st.clone();
                    }
                    cols.push(c);
                    in_title = false;
                }
                _ => {
                    if let Some(a) = Attr::from_key(k) {
                        st.set(a, &l.value_str());
                    }
                }
            }
            continue;
        }
        match k {
            b"row" => {
                rows.push(l.value_str().trim().parse().unwrap_or(0));
                in_rows = true;
            }
            b"column" => cur = Some(Col { name: l.value_str().trim().to_string(), width: 0.0, cell: st.clone(), title: st.clone(), text: String::new() }),
            _ => {}
        }
    }

    // unrotated frame: x0..x0+w, top = y0+h, header at the top, rows below
    let (x0, y0, w, h) = (r[0], r[1], r[2], r[3]);
    let top = y0 + h;
    let rot = o.style.rotate();
    let (sn, cs) = rot.to_radians().sin_cos();
    let piv = [x0, top];
    let tf = move |p: P| -> P {
        if rot == 0.0 {
            return p;
        }
        let (dx, dy) = (p[0] - piv[0], p[1] - piv[1]);
        [piv[0] + dx * cs - dy * sn, piv[1] + dx * sn + dy * cs]
    };
    let stroke = Stroke { width: o.style.lsize().max(0.25), color: Color::BLACK, dash: vec![] };
    let thin = Stroke { width: (o.style.lsize() * 0.5).max(0.25), color: Color::BLACK, dash: vec![] };
    let line = |a: P, b: P, s: &Stroke, out: &mut Vec<Prim>| out.push(Prim::Path { pts: vec![tf(a), tf(b)], closed: false, stroke: Some(s.clone()), fill: None });
    if boxed {
        line([x0, y0], [x0 + w, y0], &stroke, out);
        line([x0 + w, y0], [x0 + w, top], &stroke, out);
        line([x0 + w, top], [x0, top], &stroke, out);
        line([x0, top], [x0, y0], &stroke, out);
    }
    line([x0, top - header], [x0 + w, top - header], &stroke, out);
    // column x positions (the last column takes the rest)
    let mut xs = vec![x0];
    for c in &cols {
        let nx = xs.last().unwrap() + c.width;
        xs.push(nx.min(x0 + w));
    }
    if let Some(last) = xs.last_mut() {
        *last = x0 + w;
    }
    if col_lines {
        for x in xs.iter().skip(1).take(cols.len().saturating_sub(1)) {
            line([*x, top], [*x, y0], &stroke, out);
        }
    }
    let n_rows = count.max(rows.len());
    if row_lines {
        for i in 1..n_rows {
            let y = top - header - i as f64 * height;
            if y > y0 {
                line([x0, y], [x0 + w, y], &thin, out);
            }
        }
    }
    let text = |st: &Style, x: f64, y: f64, cw: f64, ch: f64, s: String, out: &mut Vec<Prim>| {
        if s.is_empty() {
            return;
        }
        let size = st.tsize();
        let n = s.split('\n').count() as f64;
        let th = size * n * st.tline().max(1.0);
        let by = y + (ch - th) / 2.0;
        let pad = 3.0;
        let face = st.tface();
        out.push(Prim::Text {
            origin: tf([x + pad, by]),
            w: cw - 2.0 * pad,
            h: th,
            text: s,
            size,
            just: st.tjust(),
            bold: face & 1 != 0,
            italic: face & 2 != 0,
            line: st.tline(),
            rotate: rot,
            color: st.get(Attr::Tcolor).map(super::prim::parse_color).unwrap_or(Color::BLACK),
            font: st.get(Attr::Tfont).unwrap_or("Helvetica").to_string(),
            kern: st.tkern(),
        });
    };
    for (ci, c) in cols.iter().enumerate() {
        let (cx, cw) = (xs[ci], xs[ci + 1] - xs[ci]);
        if cw <= 0.0 {
            continue;
        }
        let mut title_style = c.title.clone();
        title_style.set(Attr::Tjust, "1");
        text(&title_style, cx, top - header, cw, header, c.text.clone(), out);
        for (ri, rv) in rows.iter().enumerate().take(n_rows) {
            if *rv == 0 {
                continue;
            }
            let y = top - header - (ri as f64 + 1.0) * height;
            if y < y0 - 0.5 {
                break;
            }
            if let Some(v) = lists.cell(&kind, *rv, &c.name) {
                text(&c.cell, cx, y, cw, height, v, out);
            }
        }
    }
}
