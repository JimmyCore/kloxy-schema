//! Reads the sections of the inspector from the selection: from the model and the look of the elements, so it reads
//! the same on either store.

use super::data::{color_code, dash_code, fill_code, DevDetail, FieldRow, InspectDetail, LineDetail, LinkRow, Palette, PinRow, StrokeDetail, TextDetail, WireDetail, COLORS, DASHES};
use crate::commands::Inspect;
use crate::workspace::Workspace;
use kxmodel::edit::Fill;
use kxmodel::{Align, ElementId, Field, ShapeKind, Sheet, What};
use kxsdk::api::geom::prim_bbox;
use std::collections::BTreeSet;

fn same<T: PartialEq + Clone>(v: &[T]) -> Option<T> {
    let f = v.first()?.clone();
    v.iter().all(|x| *x == f).then_some(f)
}

/// What a selected element outside a device is, as the inspector sorts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Single {
    /// a wire or a drawn line
    Line,
    Text,
    /// a device text outside its group
    Field,
    Point,
    Figure(Figure),
    Other,
}

/// A drawn figure.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Figure {
    Arrow,
    Rect,
    RoundRect,
    Oval,
    Arc,
    Poly,
}

impl Single {
    pub(super) fn of(m: &Sheet, i: ElementId) -> Single {
        match m.what(i) {
            What::Wire(_) | What::Line(_) => Single::Line,
            What::Text(_) => Single::Text,
            What::Loose(_) => Single::Field,
            What::Junction(_) => Single::Point,
            What::Shape(k) => match m.shapes.get(*k).map(|s| &s.kind) {
                Some(ShapeKind::Line) => Single::Line,
                Some(ShapeKind::Arrow) => Single::Figure(Figure::Arrow),
                Some(ShapeKind::Rect) => Single::Figure(Figure::Rect),
                Some(ShapeKind::RoundRect) => Single::Figure(Figure::RoundRect),
                Some(ShapeKind::Oval) => Single::Figure(Figure::Oval),
                Some(ShapeKind::Arc) => Single::Figure(Figure::Arc),
                Some(ShapeKind::Poly) => Single::Figure(Figure::Poly),
                None => Single::Other,
            },
            _ => Single::Other,
        }
    }

    /// Has a stroke (line width, dash, colour).
    pub(super) fn stroked(self) -> bool {
        matches!(self, Single::Line | Single::Figure(_))
    }

    /// Has an area that can be filled.
    pub(super) fn filled(self) -> bool {
        matches!(self, Single::Figure(Figure::Rect | Figure::RoundRect | Figure::Oval | Figure::Poly))
    }

    /// Section kind and German name.
    fn name(self) -> (&'static str, &'static str) {
        match self {
            Single::Line => ("wire", "Leitung"),
            Single::Text => ("text", "Text"),
            Single::Field => ("text", "Feld"),
            Single::Point => ("point", "Verbindungspunkt"),
            Single::Figure(Figure::Arrow) => ("shape", "Pfeillinie"),
            Single::Figure(Figure::Rect) => ("shape", "Rechteck"),
            Single::Figure(Figure::RoundRect) => ("shape", "Rundeck"),
            Single::Figure(Figure::Oval) => ("shape", "Oval"),
            Single::Figure(Figure::Arc) => ("shape", "Bogen"),
            Single::Figure(Figure::Poly) => ("shape", "Vieleck"),
            Single::Other => ("other", "Objekt"),
        }
    }
}

/// The label of a device field in the inspector; `None` for fields it does not list.
pub(super) fn field_label(f: &Field) -> Option<&'static str> {
    Some(match f {
        Field::Tag => "Kennzeichen",
        Field::Desc => "Bezeichnung",
        Field::Place => "Ort",
        Field::Text(1) => "Text 1",
        Field::Text(2) => "Text 2",
        Field::Text(3) => "Text 3",
        Field::Text(4) => "Text 4",
        Field::Location => "Verweislage",
        _ => return None,
    })
}

/// 0 left, 1 centre, 2 right (left where the text says nothing).
fn just_code(a: Option<Align>) -> i32 {
    match a {
        Some(Align::Center) => 1,
        Some(Align::Right) => 2,
        _ => 0,
    }
}

/// Properties of the selection with all sections (`detail`); otherwise like `commands::inspect`.
pub fn inspect_full(w: &mut Workspace) -> Inspect {
    let mut i = crate::commands::inspect(w);
    i.detail = detail(w);
    i
}

pub(crate) fn detail(w: &mut Workspace) -> Option<InspectDetail> {
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return None;
    }
    let items = w.doc.page_items(page);
    let m = w.doc.model(page)?;
    let looks = w.doc.appearances(page);
    let sel: Vec<ElementId> = w.sel_ids();
    if sel.is_empty() {
        return None;
    }
    let selset: BTreeSet<ElementId> = sel.iter().copied().collect();
    let mut d = InspectDetail { palette: Palette { dashes: DASHES.to_vec(), colors: COLORS.to_vec() }, kind: "other", page, sel: sel.clone(), ..Default::default() };
    // outline of the whole selection
    for it in items.iter() {
        if it.obj.map(|o| selset.contains(&o)).unwrap_or(false) {
            let b = prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) {
                d.bbox = Some(match d.bbox {
                    Some(x) => [x[0].min(b[0]), x[1].min(b[1]), x[2].max(b[2]), x[3].max(b[3])],
                    None => b,
                });
            }
        }
    }
    // units: devices (groups) and single objects
    let mut seen_groups: BTreeSet<ElementId> = BTreeSet::new();
    let mut singles: Vec<(ElementId, Single)> = Vec::new();
    for &i in &sel {
        match m.device_of(i) {
            Some(g) => {
                seen_groups.insert(g.id);
            }
            None => singles.push((i, Single::of(&m, i))),
        }
    }
    d.n_dev = seen_groups.len();
    let (mut lsizes, mut lkinds, mut lcolors, mut fkinds, mut fcolors) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut stroked, mut filled) = (0, 0);
    for &(i, kind) in &singles {
        match kind {
            Single::Line => d.n_line += 1,
            Single::Text | Single::Field => d.n_text += 1,
            Single::Point => d.n_point += 1,
            Single::Figure(_) => d.n_shape += 1,
            Single::Other => d.n_other += 1,
        }
        let a = looks.get(&i);
        if kind.stroked() {
            stroked += 1;
            let s = a.and_then(|a| a.stroke.clone()).unwrap_or_default();
            lsizes.push((s.width * 100.0).round() as i64);
            lkinds.push(dash_code(&s.dash));
            lcolors.push(color_code(s.color));
        }
        if kind.filled() {
            filled += 1;
            let fill = a.map(|a| a.fill).unwrap_or(Fill::None);
            fkinds.push(fill_code(&fill));
            fcolors.push(match fill {
                Fill::Color(c) => color_code(c),
                _ => "0".to_string(),
            });
        }
    }
    d.units = d.n_dev + d.n_line + d.n_text + d.n_shape + d.n_point + d.n_other;
    // only wires: count runs (a run of several pieces is one wire)
    let mut wire_runs = 0;
    if seen_groups.is_empty() && !singles.is_empty() && d.n_line == singles.len() - d.n_point {
        let mut runs: Vec<Vec<ElementId>> = Vec::new();
        for &(i, _) in &singles {
            if !m.is_line(i) || runs.iter().any(|r| r.contains(&i)) {
                continue;
            }
            runs.push(w.doc.wire_chain(page, i));
        }
        wire_runs = runs.len();
        let length: f64 = singles.iter().filter_map(|(i, _)| m.line_ends(*i)).map(|(a, b)| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()).sum();
        let pieces: Vec<ElementId> = singles.iter().map(|(i, _)| *i).filter(|i| m.is_line(*i)).collect();
        d.wire = Some(WireDetail { runs: wire_runs, segments: d.n_line, length, core: w.doc.wire_core(page, &pieces) });
    }
    if stroked > 0 && stroked == d.units {
        d.stroke = Some(StrokeDetail {
            lsize: same(&lsizes).map(|v| v as f64 / 100.0),
            lkind: same(&lkinds),
            lcolor: same(&lcolors),
            fill: filled > 0 && filled == d.units,
            fkind: same(&fkinds),
            fcolor: same(&fcolors),
        });
    }

    // a single device
    if seen_groups.len() == 1 && singles.is_empty() {
        let g = *seen_groups.iter().next().expect("exactly one group seen: checked with len() == 1 above");
        let Some(group) = m.device_of(g) else { return Some(d) };
        let mut dev = DevDetail { first: group.id, project: w.doc.has_project(), ..Default::default() };
        for t in &group.texts {
            if t.field == Field::Pin {
                dev.pins.push(PinRow { obj: t.id, text: t.text.clone() });
                continue;
            }
            let Some(label) = field_label(&t.field) else { continue };
            if t.field == Field::Tag {
                dev.tag = t.text.replace('\n', " ");
            }
            dev.fields.push(FieldRow { obj: t.id, label, text: t.text.clone() });
        }
        let kind = group.family.as_str().to_string();
        dev.sub = kind.clone();
        dev.typ = group.article.clone();
        if let Some(devs) = w.doc.book().map(|b| b.devices()) {
            if let Some(r) = group.placement.and_then(|id| devs.placement(id)) {
                dev.name = r.name.clone();
                dev.sub = format!("{}, {}", r.symbol, kind);
                dev.lage = format!("{}, Sym {}", r.location, r.id);
                for (k, c) in &r.slots {
                    let t = c.and_then(|c| devs.placement(c)).map(|x| format!("/{}", x.location)).unwrap_or_else(|| "frei".into());
                    dev.slots.push((k.to_string(), t));
                }
                // a contact: position of its coil
                if r.role == kxmodel::Role::Linked && matches!(r.class, kxmodel::Class::Coil | kxmodel::Class::Switch | kxmodel::Class::Protection) {
                    dev.coil = Some(r.master.and_then(|m| devs.placement(m)).map(|m| format!("/{}", m.location)).ok_or(()));
                }
                let (ty, chosen) = match devs.device_of(r.id) {
                    Some(d) => crate::commands::devices::effective_type(w, &devs, d.id),
                    None => (None, vec![]),
                };
                dev.views = super::views::views(&devs, r.id, ty.as_ref(), &chosen);
                if let Some(v) = dev.views.as_mut() {
                    v.channels = super::views::plc_channels(w, &devs, r.id);
                }
            }
        }
        dev.links = w.doc.link_targets(page, group.id).iter().map(|t| LinkRow::of(t, w.doc.model(t.page).and_then(|m| m.group_by_placement(t.placement).map(|g| g.at)))).collect();
        d.kind = "device";
        d.title = if dev.tag.trim().is_empty() { "(ohne Kennzeichen)".to_string() } else { dev.tag.clone() };
        d.sub = if dev.name.is_empty() { dev.sub.clone() } else { format!("{}, {}", dev.name, dev.sub) };
        d.device = Some(dev);
        return Some(d);
    }
    // a single object
    if seen_groups.is_empty() && singles.len() == 1 {
        let (i, kind) = singles[0];
        if kind == Single::Line {
            if let Some((p, q)) = m.line_ends(i) {
                let (len, ang) = kxsdk::api::wiring::linemode::length_angle(p, q);
                let free = w.doc.fabric(page).map(|f| [f.end_free(i, 0), f.end_free(i, 1)]).unwrap_or_default();
                d.line = Some(LineDetail { obj: i, line: [p[0], p[1], q[0], q[1]], free, length: len, angle: ang });
                d.sub = format!("{} pt, {}°", (len * 10.0).round() / 10.0, (ang * 10.0).round() / 10.0);
            }
        }
        if kind == Single::Text {
            let t = m.texts.iter().find(|t| t.id == i).map(|t| t.text.clone()).unwrap_or_default();
            d.sub = t.lines().next().unwrap_or_default().chars().take(40).collect();
            let tl = looks.get(&i).and_then(|a| a.text.as_ref());
            d.text = Some(TextDetail { obj: i, text: t, size: tl.map(|l| l.size).unwrap_or(12.0), just: just_code(tl.and_then(|l| l.align)) });
        }
        d.rect = w.doc.obj_rect(page, i).map(|r| (i, r));
        if kind == Single::Point {
            d.point = m.junctions.iter().find(|j| j.id == i).map(|j| j.at);
        }
        let (k, name) = kind.name();
        d.kind = k;
        d.title = name.to_string();
        if d.sub.is_empty() {
            d.sub = name.to_string();
        }
        return Some(d);
    }
    // several
    if wire_runs > 0 {
        d.kind = "wire";
        d.title = if wire_runs == 1 { "Leitung".to_string() } else { format!("{wire_runs} Leitungen") };
        d.sub = format!("{} Segmente, {} pt", d.n_line, d.wire.as_ref().map(|w| w.length.round()).unwrap_or(0.0));
        return Some(d);
    }
    let mut parts = Vec::new();
    for (n, one, many) in
        [(d.n_dev, "Gerät", "Geräte"), (d.n_line, "Leitung", "Leitungen"), (d.n_text, "Text", "Texte"), (d.n_shape, "Form", "Formen"), (d.n_point, "Punkt", "Punkte"), (d.n_other, "Objekt", "Objekte")]
    {
        if n > 0 {
            parts.push(format!("{n} {}", if n == 1 { one } else { many }));
        }
    }
    d.kind = "many";
    d.title = format!("{} Objekte", d.units);
    d.sub = parts.join(", ");
    Some(d)
}
