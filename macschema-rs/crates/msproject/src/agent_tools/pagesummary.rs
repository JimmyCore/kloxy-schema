//! Was der Agent von einem Blatt sieht (`get_page`).

use super::r1;
use msformat::session::Session;
use serde_json::{json, Value};

/// What the agent sees of a page (`get_page`): devices with pins, free wires, junctions, texts.
pub fn page_summary(session: Option<&mut Session>, page: i64) -> Result<Value, String> {
    page_view(session, page, &View::default())
}

/// How much of a page the agent reads: an area (only what touches it) and/or an overview (devices
/// without pins, wires and texts only counted). Both make `get_page` much cheaper on full sheets.
#[derive(Default, Clone, Copy, Debug)]
pub struct View {
    /// [x0, y0, x1, y1] in page units; `None` = whole page
    pub area: Option<[f64; 4]>,
    pub overview: bool,
}

impl View {
    /// From the input of `get_page`: `area` (4 numbers, any corner order) and `overview`.
    pub fn from_input(input: &Value) -> Result<View, String> {
        let area = match input.get("area") {
            None | Some(Value::Null) => None,
            Some(v) => {
                let n: Vec<f64> = v.as_array().map(|a| a.iter().filter_map(|x| x.as_f64()).collect()).unwrap_or_default();
                if n.len() != 4 {
                    return Err("'area' braucht vier Zahlen [x0, y0, x1, y1]".into());
                }
                Some([n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])])
            }
        };
        Ok(View { area, overview: input.get("overview").and_then(|v| v.as_bool()).unwrap_or(false) })
    }

    fn hits(&self, b: [f64; 4]) -> bool {
        match self.area {
            None => true,
            Some(a) => b[0] <= a[2] && b[2] >= a[0] && b[1] <= a[3] && b[3] >= a[1],
        }
    }
}

pub fn page_view(session: Option<&mut Session>, page: i64, view: &View) -> Result<Value, String> {
    let s = session.ok_or("Kein Dokument geöffnet")?;
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let doc = s.doc(page).ok_or("Blatt nicht gefunden")?;
    let h = doc.header();
    let n = doc.objects.len();
    let mut in_group = vec![false; n];
    let mut devices = Vec::new();
    for (a, b) in doc.groups() {
        for g in in_group.iter_mut().take(b + 1).skip(a) {
            *g = true;
        }
        let mut bb: Option<[f64; 4]> = None;
        let (mut tag, mut kind, mut name) = (String::new(), String::new(), String::new());
        let mut pins = Vec::new();
        for i in a..=b {
            let o = &doc.objects[i];
            let k = o.raw_kind();
            match k.as_str() {
                "Symb" => kind = o.raw_get("kind").unwrap_or_default(),
                "sKen" => tag = o.text().unwrap_or_default().replace('\n', " "),
                "sBez" | "sTyp" if name.is_empty() => name = o.text().unwrap_or_default(),
                "sAns" => {
                    if let Some(p) = o.raw_nums("pt").filter(|v| v.len() >= 2) {
                        pins.push(json!({"text": o.text().unwrap_or_default(), "x": r1(p[0]), "y": r1(p[1])}));
                    }
                }
                _ => {}
            }
            if !matches!(k.as_str(), "SBeg" | "SEnd") {
                if let Some(b) = o.bbox() {
                    bb = Some(match bb {
                        None => b,
                        Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
                    });
                }
            }
        }
        if !bb.is_none_or(|b| view.hits(b)) {
            continue;
        }
        if view.overview {
            devices.push(json!({"handle": a, "kind": kind, "tag": tag, "name": name, "bbox": bb.map(|b| b.map(r1)), "pins": pins.len()}));
        } else {
            devices.push(json!({"handle": a, "kind": kind, "tag": tag, "name": name, "bbox": bb.map(|b| b.map(r1)), "pins": pins}));
        }
    }
    let mut wires = Vec::new();
    let mut texts = Vec::new();
    let mut junctions: Vec<Value> = Vec::new();
    let mut locked: Vec<([f64; 4], f64)> = Vec::new();
    for (i, o) in doc.objects.iter().enumerate() {
        if o.is_locked() {
            if let Some(b) = o.bbox() {
                locked.push((b, (b[2] - b[0]) * (b[3] - b[1])));
            }
            continue;
        }
        if in_group[i] {
            continue;
        }
        let k = o.raw_kind();
        match msformat::style::base_kind(&k) {
            "Line" => {
                if let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4 && view.hits([v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])) {
                    wires.push(json!({"handle": i, "line": [r1(v[0]), r1(v[1]), r1(v[2]), r1(v[3])]}));
                }
            }
            "Point" => {
                if let Some(v) = o.raw_nums("pt").filter(|v| v.len() >= 2 && view.hits([v[0], v[1], v[0], v[1]])) {
                    junctions.push(json!({"handle": i, "x": r1(v[0]), "y": r1(v[1])}));
                }
            }
            "Text" => {
                if let (Some(t), Some(r)) = (o.text(), o.raw_nums("rect").filter(|v| v.len() >= 2 && view.hits([v[0], v[1], v[0], v[1]]))) {
                    texts.push(json!({"handle": i, "text": t.replace('\n', " "), "x": r1(r[0]), "y": r1(r[1]), "size": r1(o.style.tsize())}));
                }
            }
            _ => {}
        }
    }
    locked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let locked: Vec<Value> = locked.iter().take(8).map(|(b, _)| json!(b.map(r1))).collect();
    let total_wires = wires.len();
    if view.overview {
        return Ok(json!({
            "page": page,
            "paper": h.paper.map(r1),
            "frame": h.frame.map(r1),
            "grid": h.grid,
            "locked": locked,
            "area": view.area.map(|a| a.map(r1)),
            "overview": true,
            "devices": devices,
            "wires_total": total_wires,
            "junctions_total": junctions.len(),
            "texts_total": texts.len(),
            "note": "Übersicht ohne Anschlüsse, Leitungen und Texte. Für Einzelheiten get_page mit 'area' um die Stelle, an der du arbeitest.",
        }));
    }
    wires.truncate(400);
    texts.truncate(150);
    Ok(json!({
        "area": view.area.map(|a| a.map(r1)),
        "page": page,
        "paper": h.paper.map(r1),
        "frame": h.frame.map(r1),
        "grid": h.grid,
        "locked": locked,
        "devices": devices,
        "wires": wires,
        "wires_total": total_wires,
        "junctions": junctions,
        "texts": texts,
    }))
}
