//! Cabinet view: the `Work` object of the page "Schaltkasten".
//!
//! EWF draws it from the device list of the cabinet (`CABINET` section
//! of main.ewm) and the components stored in the object (mounting rails and
//! cable ducts). Layout measured on EWF's own PDF preview of the
//! sample project (page 18):
//!
//! * The housing is a library symbol (`sign ESA…` of the `Work`'s device),
//!   drawn at the object's `pt`. Its scale on the page is
//!   `rect.width / frame.width` (2 pt per symbol unit for the 800x600 housing),
//!   rulers and frame are part of the symbol.
//! * Components keep their position in a local frame shifted against the
//!   page: `page = pt + local − delta`, where `delta` is the difference
//!   between the first component and the one of the same kind in the
//!   housing symbol (`Comp rail|cond`).
//! * 1 mm of a device = `scale` pt (0.8). Devices stand one after the other
//!   on the rail (their width = article width `B [mm]`), vertically
//!   centred on the rail line. The picture is the article's `Symbol`
//!   (`ES…`; one unit is 0.25 mm at `scale 1`): its frame is centred on the
//!   rail line and its left edge sits on the cursor.
//! * Labels: tag in blue, turned by 90°, below the device (its upper end
//!   3.5 pt below the article height), once per run of equal tags
//!   (at its first device, also a sub device).
//! * Sub devices that are mounted on the front (article `Montage` `A-FC`,
//!   `A-FL`) are part of their master's picture and are not drawn.
//!
//! Which devices EWF really draws could be checked only for one
//! project; the preview of the sample seems to predate some devices
//! (K11…K15), so these are drawn here although the preview lacks them.

use crate::doc::Obj;
use crate::draw::{rect_pts, stream_prims, text_width, Color, Fill, Prim, Stroke, P};
use crate::lists::{CabItem, ListSource};
use crate::num::parse_nums;
use crate::raw::Line;

struct Comp {
    kind: String,
    rect: [f64; 4],
    color: Color,
    first: usize,
    count: usize,
}

fn frame_of_graphic(g: &[Line]) -> Option<[f64; 4]> {
    let l = g.iter().find(|l| l.key() == b"frame")?;
    let v = parse_nums(l.value());
    (v.len() >= 4).then(|| [v[0], v[1], v[2], v[3]])
}

/// Page points per unit of a cabinet picture: one unit is 0.25 mm at `scale 1`
/// (the housing, `scale 0.1`, has 2.5 mm per unit).
fn pt_per_unit(g: &[Line], pt_per_mm: f64) -> f64 {
    let s = g.iter().find(|l| l.key() == b"scale").and_then(|l| l.value_str().trim().parse::<f64>().ok()).filter(|s| *s > 0.0).unwrap_or(1.0);
    pt_per_mm * 0.25 / s
}

/// Comp markers of a symbol: (kind, rect) in symbol units.
fn template_comps(g: &[Line]) -> Vec<(String, [f64; 4])> {
    let mut out = Vec::new();
    let mut rect: Option<[f64; 4]> = None;
    for l in g {
        if l.key() == b"rect" {
            let v = parse_nums(l.value());
            if v.len() >= 4 {
                rect = Some([v[0], v[1], v[2], v[3]]);
            }
        } else if l.key() == b"Comp" {
            if let Some(r) = rect {
                out.push((l.value_str().trim().to_string(), r));
            }
        }
    }
    out
}

fn parse_comps(o: &Obj) -> Vec<Comp> {
    let mut out = Vec::new();
    let mut cur: Option<Comp> = None;
    for l in &o.rec.lines {
        let k = l.key();
        if k == b"comp" {
            cur = Some(Comp { kind: l.value_str().trim().to_string(), rect: [0.0; 4], color: Color(145, 144, 137), first: 1, count: 0 });
        } else if k == b"end" {
            if let Some(c) = cur.take() {
                out.push(c);
            }
        } else if let Some(c) = cur.as_mut() {
            match k {
                b"rect" => {
                    let v = parse_nums(l.value());
                    if v.len() >= 4 {
                        c.rect = [v[0], v[1], v[2], v[3]];
                    }
                }
                b"color" => c.color = crate::draw::parse_color(&l.value_str()),
                b"first" => c.first = l.value_str().trim().parse().unwrap_or(1),
                b"count" => c.count = l.value_str().trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    out
}

/// Moves prims drawn in symbol units to the page: `p' = at + p * k`.
fn place(prims: Vec<Prim>, k: f64, at: P) -> Vec<Prim> {
    let tp = |p: P| [at[0] + p[0] * k, at[1] + p[1] * k];
    prims
        .into_iter()
        .map(|p| match p {
            Prim::Path { pts, closed, stroke, fill } => {
                Prim::Path { pts: pts.into_iter().map(tp).collect(), closed, stroke: stroke.map(|s| Stroke { width: s.width * k, dash: s.dash.iter().map(|d| d * k).collect(), ..s }), fill }
            }
            Prim::Text { origin, w, h, text, size, just, bold, italic, line, rotate, color, font, kern } => {
                Prim::Text { origin: tp(origin), w: w * k, h: h * k, text, size: size * k, just, bold, italic, line: line * k, rotate, color, font, kern }
            }
            Prim::Placeholder { rect, label } => Prim::Placeholder { rect: [at[0] + rect[0] * k, at[1] + rect[1] * k, rect[2] * k, rect[3] * k], label },
            other => other,
        })
        .collect()
}

fn line(a: P, b: P, width: f64, dash: Vec<f64>) -> Prim {
    Prim::Path { pts: vec![a, b], closed: false, stroke: Some(Stroke { width, color: Color::BLACK, dash }), fill: None }
}

fn outline(r: [f64; 4], fill: Option<Color>) -> Prim {
    Prim::Path { pts: rect_pts(r[0], r[1], r[2], r[3]), closed: true, stroke: Some(Stroke { width: 0.5, color: Color::BLACK, dash: vec![] }), fill: fill.map(Fill::Solid) }
}

/// Does the device take room on the rail and get its own picture?
fn on_rail(it: &CabItem) -> bool {
    !it.brk && it.w > 0.0 && !matches!(it.montage.as_str(), "A-FC" | "A-FL")
}

/// A device of the view (page coordinates).
#[derive(Clone, Debug, PartialEq)]
pub struct DevBox {
    /// the list entry (Sym)
    pub sym: kxmodel::PlacementId,
    /// the main device it belongs to (itself for a main device)
    pub master: kxmodel::PlacementId,
    pub tag: String,
    /// rail number, 0-based
    pub rail: usize,
    /// `[x0, y0, x1, y1]`
    pub rect: [f64; 4],
}

/// Where things stand in a cabinet view (page coordinates).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabGeometry {
    pub ort: String,
    /// bounding rectangle of the whole view (housing and rulers), `[x0, y0, x1, y1]`
    pub bounds: [f64; 4],
    /// rails, `[x0, y0, x1, y1]`
    pub rails: Vec<[f64; 4]>,
    pub devices: Vec<DevBox>,
}

/// Primitives of a `Work` object. `None` if the data are not enough
/// (no housing symbol): the caller then shows a placeholder.
pub fn work_prims(o: &Obj, lists: &dyn ListSource) -> Option<Vec<Prim>> {
    work_layout(o, lists).map(|l| l.0)
}

/// Primitives and positions of a `Work` object.
pub fn work_layout(o: &Obj, lists: &dyn ListSource) -> Option<(Vec<Prim>, CabGeometry)> {
    let pt = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])?;
    let rect = o.raw_nums("rect").filter(|v| v.len() >= 4)?;
    let scale = o.raw_nums("scale").and_then(|v| v.first().copied()).filter(|s| *s > 0.0).unwrap_or(0.8);
    let ort = o.raw_get("ort").unwrap_or_default().trim().to_string();
    let sign = lists.sign_of_sym(o.raw_int("sym")?)?;
    let house = lists.symbol_by_sign(&sign)?;
    let frame = frame_of_graphic(&house.graphic)?;
    let k = if frame[2] > 0.0 { rect[2] / frame[2] } else { 2.0 };
    let mut out = Vec::new();
    let mut geo = CabGeometry { ort: ort.clone(), bounds: [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]], ..Default::default() };

    // housing: frame, rulers (the template components are drawn from the object)
    let g: Vec<Line> = house.graphic.iter().filter(|l| l.key() != b"Comp").cloned().collect();
    let mut hp = Vec::new();
    stream_prims(&g, [0.0, 0.0], &mut hp);
    out.extend(place(hp, k, pt));

    // components
    let comps = parse_comps(o);
    let tmpl = template_comps(&house.graphic);
    let delta = match (comps.first(), tmpl.first()) {
        (Some(c), Some((tk, t))) if *tk == c.kind => [c.rect[0] - t[0] * k, c.rect[1] - t[1] * k],
        _ => [-frame[0] * k, 536.0],
    };
    let page_rect = |r: [f64; 4]| [pt[0] + r[0] - delta[0], pt[1] + r[1] - delta[1], r[2], r[3]];
    for c in comps.iter().filter(|c| c.kind == "cond") {
        out.push(outline(page_rect(c.rect), Some(c.color)));
    }
    let items = lists.cabinet_items(&ort);
    for (rail_no, c) in comps.iter().filter(|c| c.kind == "rail").enumerate() {
        let r = page_rect(c.rect);
        geo.rails.push([r[0], r[1], r[0] + r[2], r[1] + r[3]]);
        out.push(outline(r, Some(Color::WHITE)));
        out.push(outline([r[0], r[1] + 4.0, r[2], r[3] - 8.0], None));
        let cy = r[1] + r[3] / 2.0;
        out.push(line([r[0], cy], [r[0] + r[2], cy], 0.5, vec![8.0, 3.0, 1.0, 3.0]));
        // devices of this rail
        let mut x = r[0];
        let mut last_tag = String::new();
        for it in items.iter().skip(c.first.saturating_sub(1)).take(c.count) {
            if !on_rail(it) {
                continue;
            }
            let (w, h) = (it.w * scale, it.h.max(1.0) * scale);
            let pic = it.picture.as_deref().and_then(|s| lists.symbol_by_sign(s));
            let bottom = cy - h / 2.0;
            match pic {
                Some(sf) => {
                    let kp = pt_per_unit(&sf.graphic, scale);
                    let mut pp = Vec::new();
                    stream_prims(&sf.graphic, [0.0, 0.0], &mut pp);
                    // the frame of the picture (not its origin) is centred on the rail line
                    let f = frame_of_graphic(&sf.graphic).unwrap_or([0.0, -h / kp / 2.0, w / kp, h / kp]);
                    let placed = place(pp, kp, [x - f[0] * kp, cy - (f[1] + f[3] / 2.0) * kp]);
                    out.extend(placed);
                }
                None => out.push(outline([x, cy - h / 2.0, w, h], Some(Color(216, 217, 211)))),
            }
            if !it.tag.is_empty() && it.tag != last_tag {
                let label = format!("-{}", it.tag);
                let size = 10.0;
                let tw = text_width(&label, size);
                out.push(Prim::Text {
                    origin: [x + size + 0.5, bottom - 3.5 - tw],
                    w: tw,
                    h: size,
                    text: label,
                    size,
                    just: 0,
                    bold: false,
                    italic: false,
                    line: 1.0,
                    rotate: 90.0,
                    color: Color(0, 0, 255),
                    font: "Helvetica".into(),
                    kern: 0.0,
                });
            }
            geo.devices.push(DevBox { sym: it.sym, master: it.master_sym, tag: it.tag.clone(), rail: rail_no, rect: [x, cy - h / 2.0, x + w, cy + h / 2.0] });
            last_tag = it.tag.clone();
            x += w;
        }
    }
    Some((out, geo))
}
