//! SVG export of a document (page coordinates flipped to SVG's y down).

use crate::doc::Doc;
use crate::draw::{doc_items_with, Color, Fill, LogoResolver, Prim};
use std::fmt::Write;

fn col(c: Color) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn font_family(f: &str) -> &'static str {
    let l = f.to_ascii_lowercase();
    if l.contains("narrow") {
        "Arial Narrow, Arial, Helvetica, sans-serif"
    } else if l.contains("courier") || l.contains("menlo") || l.contains("monaco") {
        "Courier New, monospace"
    } else if l.contains("times") || l.contains("palatino") || l.contains("georgia") {
        "Times New Roman, serif"
    } else if l == "symbol" {
        "Symbol, Arial, sans-serif"
    } else {
        "Helvetica, Arial, sans-serif"
    }
}

pub fn to_svg(doc: &Doc, logos: &dyn LogoResolver) -> String {
    to_svg_with(doc, logos, &())
}

/// SVG with list contents (Stückliste, Klemmenplan …) from `lists`.
pub fn to_svg_with(doc: &Doc, logos: &dyn LogoResolver, lists: &dyn crate::lists::ListSource) -> String {
    let h = doc.header();
    let (pw, ph) = (h.paper[2], h.paper[3]);
    let y = |v: f64| ph - v;
    let mut s = String::new();
    let _ = writeln!(
        s,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{pw}" height="{ph}" viewBox="0 0 {pw} {ph}"><rect width="100%" height="100%" fill="white"/>"#
    );
    for it in doc_items_with(doc, logos, lists) {
        match it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                if pts.is_empty() {
                    continue;
                }
                let mut d = String::new();
                for (i, p) in pts.iter().enumerate() {
                    let _ = write!(d, "{}{:.2},{:.2} ", if i == 0 { "M" } else { "L" }, p[0], y(p[1]));
                }
                if closed {
                    d.push('Z');
                }
                let fill_s = match fill {
                    None => "none".to_string(),
                    Some(Fill::Solid(c)) => col(c),
                    Some(Fill::Pattern(_)) => "#d8d8d8".to_string(),
                };
                let stroke_s = match &stroke {
                    None => r#"stroke="none""#.to_string(),
                    Some(st) => {
                        let dash = if st.dash.is_empty() {
                            String::new()
                        } else {
                            format!(r#" stroke-dasharray="{}""#, st.dash.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" "))
                        };
                        format!(r#"stroke="{}" stroke-width="{}"{} stroke-linecap="round""#, col(st.color), st.width, dash)
                    }
                };
                let _ = writeln!(s, r#"<path d="{d}" fill="{fill_s}" {stroke_s}/>"#);
            }
            Prim::Text { origin, w, h: bh, text, size, just, bold, italic, line, rotate, color, font, kern } => {
                let anchor = match just {
                    1 => "middle",
                    2 => "end",
                    _ => "start",
                };
                let x = match just {
                    1 => origin[0] + w / 2.0,
                    2 => origin[0] + w,
                    _ => origin[0],
                };
                let lines: Vec<&str> = text.split('\n').collect();
                let top = origin[1] + bh;
                let rot = if rotate != 0.0 { format!(r#" transform="rotate({} {} {})""#, -rotate, origin[0], y(origin[1])) } else { String::new() };
                let _ = write!(
                    s,
                    r#"<text font-family="{}" font-size="{}" fill="{}" text-anchor="{}"{}{}{}{}>"#,
                    font_family(&font),
                    size,
                    col(color),
                    anchor,
                    if bold { r#" font-weight="bold""# } else { "" },
                    if italic { r#" font-style="italic""# } else { "" },
                    if kern != 0.0 { format!(r#" letter-spacing="{}""#, kern * size) } else { String::new() },
                    rot
                );
                for (i, l) in lines.iter().enumerate() {
                    let base = top - size * 0.8 - i as f64 * size * line.max(1.0) * 1.15;
                    let _ = write!(s, r#"<tspan x="{:.2}" y="{:.2}">{}</tspan>"#, x, y(base), esc(l));
                }
                let _ = writeln!(s, "</text>");
            }
            Prim::Image { rect, raster } => {
                let b64 = base64(&crate::image::encode_png(&raster));
                let _ = writeln!(
                    s,
                    r#"<image x="{}" y="{}" width="{}" height="{}" preserveAspectRatio="none" href="data:image/png;base64,{}"/>"#,
                    rect[0],
                    y(rect[1] + rect[3]),
                    rect[2],
                    rect[3],
                    b64
                );
            }
            Prim::Placeholder { rect, label } => {
                let _ = writeln!(
                    s,
                    r##"<rect x="{}" y="{}" width="{}" height="{}" fill="none" stroke="#999" stroke-dasharray="4 3"/><text x="{}" y="{}" font-size="10" fill="#999" font-family="Arial">{}</text>"##,
                    rect[0],
                    y(rect[1] + rect[3]),
                    rect[2],
                    rect[3],
                    rect[0] + 3.0,
                    y(rect[1] + rect[3]) + 12.0,
                    esc(&label)
                );
            }
        }
    }
    s.push_str("</svg>\n");
    s
}

fn base64(d: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::with_capacity(d.len() * 4 / 3 + 4);
    for c in d.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        o.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    o
}
