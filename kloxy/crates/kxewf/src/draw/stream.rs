//! Drawing streams (symbol graphics, library previews).

use super::prim::{fill_of, point_radius, stroke_of, stroke_shape, Color, Fill, Prim, Stroke, P};
use super::texts::{payload_text, text_prim};
use crate::num::parse_nums;
use crate::raw::Line;
use crate::style::{Attr, Style};
use crate::text;
use kxmodel::draw::shapes::{arc_pts, bezier_pts, ellipse_pts, qpath_pts, rect_pts, rrect_pts};

/// Draws an Ext / GRAPHIC drawing stream with origin `at`.
pub fn stream_prims(rec_lines: &[Line], at: P, out: &mut Vec<Prim>) {
    let mut st = Style::default();
    st.set(Attr::Lkind, "0");
    st.set(Attr::Tjust, "0");
    st.set(Attr::Tface, "0");
    let mut started = false;
    let mut rect: Vec<f64> = vec![0.0; 4];
    let mut radius = 0.0;
    // kind of the next picture (`type png|jpg|pdf`), applies to the following line `Pict N`
    let mut pict_kind = String::new();
    let off = |p: P| [p[0] + at[0], p[1] + at[1]];
    let mut i = 0;
    let lines = rec_lines;
    while i < lines.len() {
        let l = &lines[i];
        i += 1;
        let k = l.key();
        if k == b"stream" {
            started = true;
            continue;
        }
        if !started {
            continue;
        }
        let v = parse_nums(l.value());
        if let Some(a) = Attr::from_key(k) {
            st.set(a, &l.value_str());
            continue;
        }
        match k {
            b"rect" => rect = v,
            b"radius" => radius = v.first().copied().unwrap_or(0.0),
            b"type" => pict_kind = l.value_str().trim().to_string(),
            b"Pict" if rect.len() >= 4 => {
                // picture in the symbol (logo, address block, device photo): fills `rect`
                let r = [rect[0] + at[0], rect[1] + at[1], rect[2], rect[3]];
                match l.payload.as_deref().and_then(|p| crate::image::picture(&pict_kind, p, r[2], r[3])) {
                    Some(raster) => out.push(Prim::Image { rect: r, raster }),
                    None => out.push(Prim::Placeholder { rect: r, label: "Bild".into() }),
                }
            }
            b"Line" if v.len() >= 4 => out.push(Prim::Path { pts: vec![off([v[0], v[1]]), off([v[2], v[3]])], closed: false, stroke: Some(stroke_of(&st)), fill: None }),
            b"Rect" if v.len() >= 4 => out.push(Prim::Path { pts: rect_pts(v[0], v[1], v[2], v[3]).into_iter().map(off).collect(), closed: true, stroke: stroke_shape(&st), fill: fill_of(&st) }),
            b"RRect" if v.len() >= 4 => {
                out.push(Prim::Path { pts: rrect_pts(v[0], v[1], v[2], v[3], radius).into_iter().map(off).collect(), closed: true, stroke: stroke_shape(&st), fill: fill_of(&st) })
            }
            b"Oval" if v.len() >= 4 => out.push(Prim::Path { pts: ellipse_pts(v[0], v[1], v[2], v[3]).into_iter().map(off).collect(), closed: true, stroke: stroke_shape(&st), fill: fill_of(&st) }),
            b"Arc" if v.len() >= 6 => out.push(Prim::Path { pts: arc_pts(v[0], v[1], v[2], v[3], v[4], v[5]).into_iter().map(off).collect(), closed: false, stroke: stroke_shape(&st), fill: None }),
            b"Point" if v.len() >= 2 => {
                let r = point_radius(&st);
                out.push(Prim::Path { pts: ellipse_pts(v[0] - r, v[1] - r, 2.0 * r, 2.0 * r).into_iter().map(off).collect(), closed: true, stroke: None, fill: Some(Fill::Solid(Color::BLACK)) })
            }
            b"Poly" | b"CPath" | b"QPath" => {
                let mut pts = Vec::new();
                while i < lines.len() && lines[i].key() == b"pt" {
                    let p = parse_nums(lines[i].value());
                    if p.len() >= 2 {
                        pts.push([p[0], p[1]]);
                    }
                    i += 1;
                }
                if i < lines.len() && lines[i].is("end") {
                    i += 1;
                }
                let closed_flag = pts.len() > 2 && pts.first() == pts.last();
                let pts = match k {
                    b"CPath" => bezier_pts(&pts),
                    b"QPath" => qpath_pts(&pts),
                    _ => pts,
                };
                let fill = fill_of(&st);
                out.push(Prim::Path { pts: pts.into_iter().map(off).collect(), closed: closed_flag || k == b"QPath" || fill.is_some(), stroke: stroke_shape(&st), fill });
            }
            b"Text" => {
                let s = payload_text(l);
                let r = [rect.first().copied().unwrap_or(0.0) + at[0], rect.get(1).copied().unwrap_or(0.0) + at[1], rect.get(2).copied().unwrap_or(0.0), rect.get(3).copied().unwrap_or(st.tsize())];
                out.push(text_prim(&st, &r, s));
            }
            b"Comp" => {
                if rect.len() >= 4 {
                    out.push(Prim::Path {
                        pts: rect_pts(rect[0], rect[1], rect[2], rect[3]).into_iter().map(off).collect(),
                        closed: true,
                        stroke: Some(Stroke { width: 0.5, color: Color(120, 120, 120), dash: vec![] }),
                        fill: None,
                    });
                }
            }
            _ => {}
        }
    }
}

/// Preview of a library symbol (drawing + texts) at `at`.
pub fn symbol_prims(sym: &crate::library::SymbolFile, at: P) -> Vec<Prim> {
    let mut out = Vec::new();
    stream_prims(&sym.graphic, at, &mut out);
    let mut st = Style::initial();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).unwrap_or_default();
        if rect.len() < 4 {
            continue;
        }
        let t = match r.get("text").and_then(|l| l.payload.as_ref()) {
            Some(p) => text::payload_to_display(&text::decode(p)),
            None if k == "sKen" => "-?".to_string(),
            None => continue,
        };
        out.push(text_prim(&st, &[rect[0] + at[0], rect[1] + at[1], rect[2], rect[3]], t));
    }
    out
}

/// Like [`symbol_prims`], with the symbol turned and mirrored by `ops` (see `session::ops_of`) around the insertion point: the
/// picture a symbol will have after it is placed and rotated (ghost image of placing).
pub fn symbol_prims_ops(sym: &crate::library::SymbolFile, at: P, ops: &[crate::session::Transform]) -> Vec<Prim> {
    if ops.is_empty() {
        return symbol_prims(sym, at);
    }
    let mut out = Vec::new();
    stream_prims(&crate::session::graphic_ops(&sym.graphic, ops), at, &mut out);
    let mut st = Style::initial();
    for r in &sym.objects {
        let k = r.head_value();
        crate::style::apply(r, &k, &mut st);
        let rect = r.get("rect").map(|l| parse_nums(l.value())).unwrap_or_default();
        if rect.len() < 4 {
            continue;
        }
        let t = match r.get("text").and_then(|l| l.payload.as_ref()) {
            Some(p) => text::payload_to_display(&text::decode(p)),
            None if k == "sKen" => "-?".to_string(),
            None => continue,
        };
        let b = crate::session::box_centre_ops(ops, &rect);
        out.push(text_prim(&st, &[b[0] + at[0], b[1] + at[1], b[2], b[3]], t));
    }
    out
}
