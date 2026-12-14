//! What the agent sees of a page (`get_page`), read from the page's model (`kxewf::model`).

use super::r1;
use kxewf::model::handle;
use kxewf::session::Session;
use kxmodel::{Field, ShapeKind};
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
    /// Area in any corner order (as `get_page` receives it) and overview.
    pub fn new(area: Option<[f64; 4]>, overview: bool) -> View {
        View { area: area.map(|n| [n[0].min(n[2]), n[1].min(n[3]), n[0].max(n[2]), n[1].max(n[3])]), overview }
    }

    fn hits(&self, b: [f64; 4]) -> bool {
        match self.area {
            None => true,
            Some(a) => b[0] <= a[2] && b[2] >= a[0] && b[1] <= a[3] && b[3] >= a[1],
        }
    }
}

/// One end of a conductor for the agent: `-K1:13` (pin), `Punkt`, `Durchgang`, `Stoss`, `auf Leitung ohne Punkt`
/// (not connected) or `frei`.
pub fn end_text(m: &kxmodel::Sheet, e: kxmodel::End) -> String {
    use kxmodel::End;
    match e {
        End::Pin(x) => {
            let dev = m.devices.iter().chain(&m.locked_devices).find(|d| d.pins.iter().any(|p| p.id == x));
            let pin = dev.and_then(|d| d.pins.iter().find(|p| p.id == x)).map(|p| p.name.clone()).unwrap_or_default();
            match dev.map(|d| d.tag()).filter(|t| !t.is_empty()) {
                Some(tag) => format!("{tag}:{pin}"),
                None => format!("Anschluss {pin}"),
            }
        }
        End::Junction(_) => "Punkt".into(),
        End::Through { .. } => "Durchgang".into(),
        End::Joint => "Stoss".into(),
        End::OnWire(_) => "auf Leitung ohne Punkt".into(),
        End::Free => "frei".into(),
    }
}

pub fn page_view(session: Option<&mut Session>, page: i64, view: &View) -> Result<Value, String> {
    let s = session.ok_or("Kein Dokument geöffnet")?;
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let m = s.model(page).ok_or("Blatt nicht gefunden")?;
    sheet_view(&m, page, view)
}

/// The symbol kind of a device as the agent knows it: its role (`M` main, `m` part, `L`/`l` linked) and its family.
fn kind_of(d: &kxmodel::Placement) -> String {
    let role = match d.role {
        kxmodel::Role::Main => "M",
        kxmodel::Role::Part => "m",
        kxmodel::Role::Linked => "L",
        kxmodel::Role::LinkedPart => "l",
        _ => "",
    };
    format!("{role}{}", d.family.as_str())
}

/// What the agent sees of a sheet's model (`get_page`), from either store.
pub fn sheet_view(m: &kxmodel::Sheet, page: i64, view: &View) -> Result<Value, String> {
    let h = &m.header;
    let mut devices = Vec::new();
    for d in &m.devices {
        if !d.bbox.is_none_or(|b| view.hits(b)) {
            continue;
        }
        let name = d.texts.iter().find(|t| matches!(t.field, Field::Desc | Field::Type)).map(|t| t.text.clone()).unwrap_or_default();
        let bbox = d.bbox.map(|b| b.map(r1));
        if view.overview {
            devices.push(json!({"handle": handle(d.id), "kind": kind_of(d), "tag": d.tag(), "name": name, "bbox": bbox, "pins": d.pins.len()}));
        } else {
            let pins: Vec<Value> = d.pins.iter().map(|p| json!({"text": p.name, "x": r1(p.at[0]), "y": r1(p.at[1])})).collect();
            devices.push(json!({"handle": handle(d.id), "kind": kind_of(d), "tag": d.tag(), "name": name, "bbox": bbox, "pins": pins}));
        }
    }
    // Leitungen, dünne Linien und Pfeile, in der Reihenfolge des Blatts (alles lässt sich löschen und verschieben)
    let mut lines = m.lines();
    lines.extend(m.shapes.iter().filter(|s| s.kind == ShapeKind::Arrow).filter_map(|s| s.ends.map(|(a, b)| (s.id, a, b))));
    lines.sort_by_key(|l| (m.pos_of(l.0), l.0));
    let mut wires: Vec<Value> = lines
        .iter()
        .filter(|(_, a, b)| view.hits([a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]))
        .map(|(i, a, b)| {
            let mut w = json!({"handle": handle(*i), "line": [r1(a[0]), r1(a[1]), r1(b[0]), r1(b[1])]});
            // woran der Leiter dieses Stücks hängt: Wissen statt Abstand zwischen Punkten
            if let Some(c) = m.conductor_of(*i) {
                w["ends"] = json!([end_text(m, c.a), end_text(m, c.b)]);
            }
            w
        })
        .collect();
    let junctions: Vec<Value> = m.junctions.iter().filter(|j| view.hits([j.at[0], j.at[1], j.at[0], j.at[1]])).map(|j| json!({"handle": handle(j.id), "x": r1(j.at[0]), "y": r1(j.at[1])})).collect();
    let mut texts: Vec<Value> = m
        .texts
        .iter()
        .filter(|t| view.hits([t.at[0], t.at[1], t.at[0], t.at[1]]))
        .map(|t| json!({"handle": handle(t.id), "text": t.text.replace('\n', " "), "x": r1(t.at[0]), "y": r1(t.at[1]), "size": r1(t.size)}))
        .collect();
    let mut locked: Vec<([f64; 4], f64)> = m.form_boxes.iter().map(|b| (*b, (b[2] - b[0]) * (b[3] - b[1]))).collect();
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
