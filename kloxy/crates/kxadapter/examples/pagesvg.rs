//! Zeichnet einen Ausschnitt eines Blatts als HTML mit SVG (zum Prüfen von Bauteilen ohne das Programm).
//! `cargo run -p kxadapter --example pagesvg -- <Schema.ewf> <Blatt> <x0> <y0> <x1> <y1> <aus.html> [dunkel]`
//! Koordinaten in pt, y nach oben. Ohne gespeicherte Änderungen: das Schema muss vorher gespeichert sein.
use kxewf::draw::doc_items;
use kxmodel::draw::{Fill, Prim};

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let n: i64 = a[2].parse().unwrap();
    s.ensure_loaded(n).unwrap();
    let doc = s.doc(n).unwrap();
    let v: Vec<f64> = a[3..7].iter().map(|x| x.parse().unwrap()).collect();
    let dark = a.get(8).map(|x| x == "dunkel").unwrap_or(false);
    let (paper, ink) = if dark { ("#1A1D21", "#E4E7EA") } else { ("#FFFFFF", "#111315") };
    let (w, h) = (v[2] - v[0], v[3] - v[1]);
    let scale = (1500.0 / w).min(900.0 / h);
    let mut svg = format!("<svg viewBox='{} {} {} {}' width='{}' height='{}' xmlns='http://www.w3.org/2000/svg' style='background:{paper}'>", v[0], -v[3], w, h, w * scale, h * scale);
    for it in doc_items(doc, &()) {
        match it.prim {
            Prim::Path { pts, closed, stroke, fill } => {
                let d: String = pts.iter().enumerate().map(|(i, p)| format!("{}{},{}", if i == 0 { "M" } else { "L" }, p[0], -p[1])).collect::<Vec<_>>().join(" ") + if closed { " Z" } else { "" };
                let fl = match fill {
                    Some(Fill::Solid(c)) if c.0 == 255 && c.1 == 255 && c.2 == 255 => paper.to_string(),
                    Some(Fill::Solid(c)) if c.0 == 0 && c.1 == 0 && c.2 == 0 => ink.to_string(),
                    Some(Fill::Solid(c)) => format!("rgb({},{},{})", c.0, c.1, c.2),
                    _ => "none".into(),
                };
                let (sw, sd) = stroke.as_ref().map(|s| (s.width, s.dash.clone())).unwrap_or((0.0, vec![]));
                let dash = if sd.is_empty() { String::new() } else { format!(" stroke-dasharray='{}'", sd.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" ")) };
                svg += &format!("<path d='{d}' fill='{fl}' stroke='{}' stroke-width='{}'{dash}/>", if stroke.is_some() { ink } else { "none" }, sw.max(0.4));
            }
            Prim::Text { origin, h, text, size, .. } => {
                for (i, l) in text.split('\n').enumerate() {
                    svg += &format!(
                        "<text x='{}' y='{}' font-size='{size}' fill='{ink}' font-family='Helvetica,Arial,sans-serif'>{}</text>",
                        origin[0],
                        -(origin[1] + h) + size * (0.85 + 1.15 * i as f64),
                        esc(l)
                    );
                }
            }
            _ => {}
        }
    }
    svg += "</svg>";
    std::fs::write(&a[7], format!("<!doctype html><meta charset=utf-8><body style='margin:0;background:{paper}'>{svg}")).unwrap();
}
