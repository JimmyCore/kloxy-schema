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
use crate::library::SymbolFile;
use crate::lists::ListSource;
use crate::num::{fmt_nums, parse_nums};
use crate::raw::Line;
use kxmodel::symbol::Component;
use kxmodel::{CabComp, CabItem, CabinetRec};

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

/// The components (rails and ducts) a work object holds, in order.
fn parse_comps(o: &Obj) -> Vec<CabComp> {
    let mut out = Vec::new();
    let mut cur: Option<(String, CabComp)> = None;
    for l in &o.rec.lines {
        let k = l.key();
        if k == b"comp" {
            cur = Some((l.value_str().trim().to_string(), CabComp { component: Component::Rail, rect: [0.0; 4], color: [145, 144, 137], first: 1, count: 0 }));
        } else if k == b"end" {
            if let Some((kind, mut c)) = cur.take() {
                match kind.as_str() {
                    "rail" => c.component = Component::Rail,
                    "cond" => c.component = Component::Conduit,
                    _ => continue,
                }
                if c.component == Component::Conduit {
                    (c.first, c.count) = (0, 0);
                }
                out.push(c);
            }
        } else if let Some((_, c)) = cur.as_mut() {
            match k {
                b"rect" => {
                    let v = parse_nums(l.value());
                    if v.len() >= 4 {
                        c.rect = [v[0], v[1], v[2], v[3]];
                    }
                }
                b"color" => {
                    let Color(r, g, b) = crate::draw::parse_color(&l.value_str());
                    c.color = [r, g, b];
                }
                b"first" => c.first = l.value_str().trim().parse().unwrap_or(1),
                b"count" => c.count = l.value_str().trim().parse().unwrap_or(0),
                _ => {}
            }
        }
    }
    out
}

/// The view a `Work` object holds, without its device list; `None` without position, frame or housing.
pub fn view_of(o: &Obj) -> Option<CabinetRec> {
    let pt = o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])?;
    let rect = o.raw_nums("rect").filter(|v| v.len() >= 4)?;
    let scale = o.raw_nums("scale").and_then(|v| v.first().copied()).filter(|s| *s > 0.0).unwrap_or(0.8);
    Some(CabinetRec {
        place: o.raw_get("ort").unwrap_or_default().trim().to_string(),
        housing: crate::devices::placement_id(o.raw_int("sym")?),
        at: pt,
        frame: [rect[0], rect[1], rect[2], rect[3]],
        scale,
        comps: parse_comps(o),
        list: Vec::new(),
    })
}

fn comp_name(c: Component) -> &'static str {
    match c {
        Component::Rail => "rail",
        Component::Conduit => "cond",
    }
}

/// Page height constant of the local frame (measured on the sample).
const LOCAL_TOP: f64 = 1188.0;

/// Points per millimetre of a device in a new view.
const PT_PER_MM: f64 = 0.8;

/// The view of the housing `housing` (the symbol, placed as `placement` at `at`) for `place`: its frame on the sheet, the
/// rails and ducts the symbol has, an empty device list. The components stand in a local frame (`x` from the left edge
/// of the housing frame, `y` = 1188 − distance from its top edge, both scaled to points).
pub fn new_view(housing: &SymbolFile, placement: kxmodel::PlacementId, place: &str, at: P) -> CabinetRec {
    let frame = housing.frame();
    let sym_scale: f64 = housing.graphic.iter().find(|l| l.key() == b"scale").and_then(|l| l.value_str().trim().parse().ok()).filter(|s: &f64| *s > 0.0).unwrap_or(0.1);
    let k = PT_PER_MM * 0.25 / sym_scale;
    let local = |r: [f64; 4]| [r[0] * k - frame[0] * k, LOCAL_TOP + r[1] * k - (frame[1] + frame[3]) * k, r[2] * k, r[3] * k];
    let comps = template_comps(&housing.graphic)
        .into_iter()
        .map(|(kind, r)| {
            let rail = kind == "rail";
            CabComp {
                component: if rail { Component::Rail } else { Component::Conduit },
                rect: local(r),
                color: if rail { [255, 255, 255] } else { [145, 144, 137] },
                first: if rail { 1 } else { 0 },
                count: 0,
            }
        })
        .collect();
    CabinetRec { place: place.to_string(), housing: placement, at, frame: [at[0] + frame[0] * k, at[1] + frame[1] * k, frame[2] * k, frame[3] * k], scale: PT_PER_MM, comps, list: Vec::new() }
}

/// The lines of the `Work` object of `view`, as EWF writes them; `kind` is the kind of the housing symbol, `ext` the
/// reference to its drawing.
pub fn work_lines(view: &CabinetRec, kind: &str, ext: Option<i64>) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    let mut add = |s: String| lines.push(Line::new(s));
    add("tface 0".into());
    add("tsize 10".into());
    add("tcolor &000000FF".into());
    add(format!("pt {}", fmt_nums(&view.at)));
    add(format!("rect {}", fmt_nums(&view.frame)));
    add(format!("kind {kind}"));
    add(format!("sym {}", view.housing.as_i64()));
    if let Some(e) = ext {
        add(format!("ext {e}"));
    }
    add(format!("ort {}", view.place));
    add("label ken".into());
    add(format!("scale {}", fmt_nums(&[view.scale])));
    add("width 0".into());
    add(format!("comps {}", view.comps.len()));
    add("end".into());
    for c in &view.comps {
        let color = format!("&00{:02X}{:02X}{:02X}", c.color[0], c.color[1], c.color[2]);
        match c.component {
            Component::Rail => {
                add("comp rail".into());
                add(format!("rect {}", fmt_nums(&c.rect)));
                add(format!("color {color}"));
                add(format!("ort {}", view.place));
                add(format!("first {}", c.first.max(1)));
                add(format!("count {}", c.count));
                add("label 35".into());
                add("turn 0".into());
                add("space 17.5".into());
                add("width 35".into());
            }
            Component::Conduit => {
                add("comp cond".into());
                add(format!("rect {}", fmt_nums(&c.rect)));
                add(format!("color {color}"));
                add("label 40".into());
                add(format!("turn {}", if c.rect[3] > c.rect[2] { 1 } else { 0 }));
                add("width 40".into());
            }
        }
        add("end".into());
    }
    lines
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
    let view = view_of(o)?;
    let sign = lists.sign_of_sym(o.raw_int("sym")?)?;
    draw_view(&view, &sign, &lists.cabinet_items(&view.place), &|s| lists.symbol_by_sign(s))
}

/// Primitives and positions of the view `view` with the housing symbol `sign` and the entries `items` of its device list;
/// `symbol` finds a symbol of the library by its id. `None` without a readable housing.
pub fn draw_view(view: &CabinetRec, sign: &str, items: &[CabItem], symbol: &dyn Fn(&str) -> Option<SymbolFile>) -> Option<(Vec<Prim>, CabGeometry)> {
    let (pt, rect, scale) = (view.at, view.frame, view.scale);
    let ort = view.place.clone();
    let house = symbol(sign)?;
    let frame = frame_of_graphic(&house.graphic)?;
    let k = if frame[2] > 0.0 { rect[2] / frame[2] } else { 2.0 };
    let mut out = Vec::new();
    let mut geo = CabGeometry { ort: ort.clone(), bounds: [rect[0], rect[1], rect[0] + rect[2], rect[1] + rect[3]], ..Default::default() };

    // housing: frame, rulers (the template components are drawn from the view)
    let g: Vec<Line> = house.graphic.iter().filter(|l| l.key() != b"Comp").cloned().collect();
    let mut hp = Vec::new();
    stream_prims(&g, [0.0, 0.0], &mut hp);
    out.extend(place(hp, k, pt));

    // components
    let comps = &view.comps;
    let tmpl = template_comps(&house.graphic);
    let delta = match (comps.first(), tmpl.first()) {
        (Some(c), Some((tk, t))) if *tk == comp_name(c.component) => [c.rect[0] - t[0] * k, c.rect[1] - t[1] * k],
        _ => [-frame[0] * k, 536.0],
    };
    let page_rect = |r: [f64; 4]| [pt[0] + r[0] - delta[0], pt[1] + r[1] - delta[1], r[2], r[3]];
    for c in comps.iter().filter(|c| c.component == Component::Conduit) {
        out.push(outline(page_rect(c.rect), Some(Color(c.color[0], c.color[1], c.color[2]))));
    }
    for (rail_no, c) in comps.iter().filter(|c| c.component == Component::Rail).enumerate() {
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
            if !it.takes_room() {
                continue;
            }
            let (w, h) = (it.w * scale, it.h.max(1.0) * scale);
            let pic = it.picture.as_deref().and_then(symbol);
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
