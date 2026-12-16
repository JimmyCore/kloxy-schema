//! Zeichnet alle Symbole einer Bibliothek als HTML mit SVG: Zeichnung, Anschlüsse und Textfelder mit Beispieltexten.
//! `cargo run -p kxadapter --example symsheet -- <Bibliothek.ewl> <aus.html> [dunkel]`
use kxewf::draw::symbol_prims;
use kxewf::library::SymbolFile;
use kxmodel::draw::{Fill, Prim};
use kxmodel::library::Library;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn sample(kind: &str) -> &'static str {
    match kind {
        "sKen" => "-M1",
        "sTx4" => "Fussbodenheizung Gruppe 1",
        "sBez" => "Vorlaufpumpe",
        "sTx1" => "H12.PU001",
        "sTx2" => "Grundfos",
        "sTyp" => "Magna3 32-80",
        "sTx3" => "0,18 kW · 1,3 A",
        "sBem" => "Bemerkung",
        "sOrt" => "+ZS1",
        _ => "",
    }
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let dark = a.get(3).map(|s| s == "dunkel").unwrap_or(false);
    let (paper, ink, mute) = if dark { ("#1A1D21", "#E4E7EA", "#9AA1A8") } else { ("#FFFFFF", "#111315", "#6A6F73") };
    let lib = Library::open(std::path::Path::new(&a[1]));
    let mut out = format!(
        "<!doctype html><meta charset=utf-8><body style='margin:0;background:{paper};color:{ink};font-family:Helvetica,Arial,sans-serif'><div style='display:flex;flex-wrap:wrap;gap:6px;padding:8px'>"
    );
    for sec in &lib.sectors {
        for g in &sec.groups {
            for item in &g.items {
                // SYMSHEET_NUR=SPB,SPZ001,…: nur diese Ids (Anfang genügt)
                if let Ok(only) = std::env::var("SYMSHEET_NUR") {
                    let id = format!("{}{}{}", sec.code, g.code, item);
                    if !only.split(',').any(|p| id.starts_with(p.trim())) {
                        continue;
                    }
                }
                let Ok(sym) = SymbolFile::load(&lib.path_of(&sec.code, &g.code, item)) else { continue };
                let f = sym.frame();
                // Ansichtsfenster: Rahmen plus Platz für die Textfelder
                let mut bb = [f[0] - 4.0, f[1] - 4.0, f[0] + f[2] + 4.0, f[1] + f[3] + 4.0];
                let mut fields = Vec::new();
                for r in &sym.objects {
                    let k = r.head_value();
                    if let Some(v) = r.get("rect").map(|l| kxmodel::num::parse_nums(l.value())).filter(|v| v.len() >= 4) {
                        if k.starts_with("sKen") || k.starts_with("sTx") || k == "sBez" || k == "sTyp" || k == "sBem" || k == "sOrt" {
                            bb = [bb[0].min(v[0]), bb[1].min(v[1]), bb[2].max(v[0] + 110.0), bb[3].max(v[1] + v[3])];
                            fields.push((k, v));
                        }
                    }
                }
                let (w, h) = (bb[2] - bb[0], bb[3] - bb[1]);
                let mut svg = format!("<svg viewBox='{} {} {} {}' width='{}' height='{}' xmlns='http://www.w3.org/2000/svg'>", bb[0], -bb[3], w, h, w * 1.5, h * 1.5);
                for p in symbol_prims(&sym, [0.0, 0.0]) {
                    match p {
                        Prim::Path { pts, closed, stroke, fill } => {
                            let d: String =
                                pts.iter().enumerate().map(|(i, p)| format!("{}{},{}", if i == 0 { "M" } else { "L" }, p[0], -p[1])).collect::<Vec<_>>().join(" ") + if closed { " Z" } else { "" };
                            let fl = match fill {
                                Some(Fill::Solid(c)) if c.0 == 255 && c.1 == 255 && c.2 == 255 => paper.to_string(),
                                Some(Fill::Solid(c)) if c.0 == 0 && c.1 == 0 && c.2 == 0 => ink.to_string(),
                                Some(Fill::Solid(c)) => format!("rgb({},{},{})", c.0, c.1, c.2),
                                _ => "none".into(),
                            };
                            let (sw, sd) = stroke.as_ref().map(|s| (s.width, s.dash.clone())).unwrap_or((0.0, vec![]));
                            let dash = if sd.is_empty() { String::new() } else { format!(" stroke-dasharray='{}'", sd.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(" ")) };
                            svg += &format!("<path d='{d}' fill='{fl}' stroke='{}' stroke-width='{}'{dash}/>", if stroke.is_some() { ink } else { "none" }, sw);
                        }
                        Prim::Text { origin, h, text, size, .. } => {
                            svg += &format!("<text x='{}' y='{}' font-size='{size}' fill='{ink}'>{}</text>", origin[0], -(origin[1] + h) + size * 0.85, esc(&text));
                        }
                        _ => {}
                    }
                }
                for (k, v) in &fields {
                    let size = (v[3] - 1.0).max(8.0);
                    svg += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='none' stroke='#E66E00' stroke-width='.3' stroke-dasharray='1 1'/>", v[0], -(v[1] + v[3]), v[2], v[3]);
                    svg += &format!("<text x='{}' y='{}' font-size='{}' fill='{mute}'>{}</text>", v[0], -(v[1] + v[3]) + size * 0.85, size.min(12.0), esc(sample(k)));
                }
                for (n, p) in sym.pins() {
                    svg += &format!("<circle cx='{}' cy='{}' r='1.6' fill='#E66E00'/>", p[0], -p[1]);
                    let _ = n;
                }
                svg += "</svg>";
                out += &format!("<div style='border:1px solid #8884;padding:4px'><div style='font-size:11px;color:{mute}'>{}{}{} · {}</div>{svg}</div>", sec.code, g.code, item, esc(&sym.name()));
            }
        }
    }
    out += "</div>";
    std::fs::write(&a[2], out).unwrap();
}
