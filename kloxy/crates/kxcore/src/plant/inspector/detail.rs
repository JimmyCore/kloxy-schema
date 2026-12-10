//! Reads the sections of the inspector from the selection.

use super::data::{DevDetail, FieldRow, InspectDetail, LineDetail, LinkRow, Palette, PinRow, StrokeDetail, TextDetail, WireDetail, COLORS, DASHES};
use crate::commands::Inspect;
use crate::workspace::Workspace;
use kxewf::session::objgeom::has_rect;
use kxewf::style::{base_kind, Attr};
use kxmodel::ElementId;
use kxsdk::geom::prim_bbox;
use std::collections::BTreeSet;

fn same<T: PartialEq + Clone>(v: &[T]) -> Option<T> {
    let f = v.first()?.clone();
    v.iter().all(|x| *x == f).then_some(f)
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
    let sess = w.doc.session.as_ref()?;
    let doc = sess.doc(page)?;
    let (m, x) = (sess.model(page)?, sess.ewf(page)?);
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
    let mut singles: Vec<ElementId> = Vec::new();
    for &i in &sel {
        match m.device_of(i) {
            Some(g) => {
                seen_groups.insert(g.id);
            }
            None => singles.push(i),
        }
    }
    d.n_dev = seen_groups.len();
    let (mut lsizes, mut lkinds, mut lcolors, mut fkinds, mut fcolors) = (vec![], vec![], vec![], vec![], vec![]);
    let (mut stroke, mut fill): (Vec<ElementId>, Vec<ElementId>) = (vec![], vec![]);
    for &i in &singles {
        let Some(o) = doc.obj(i) else { continue };
        let k = kxewf::model::kind_name(&m, i);
        let base = base_kind(&k).to_string();
        match base.as_str() {
            "Line" if !k.ends_with("_arr") => d.n_line += 1,
            "Text" | "Feld" => d.n_text += 1,
            "Point" => d.n_point += 1,
            "Rect" | "RRect" | "Oval" | "Arc" | "Poly" | "Line" => d.n_shape += 1,
            _ => d.n_other += 1,
        }
        if matches!(base.as_str(), "Line" | "Rect" | "RRect" | "Oval" | "Arc" | "Poly") {
            stroke.push(i);
            lsizes.push((o.style.lsize() * 100.0).round() as i64);
            lkinds.push(o.style.lkind().to_string());
            lcolors.push(o.style.get(Attr::Lcolor).unwrap_or("0").to_string());
        }
        if matches!(base.as_str(), "Rect" | "RRect" | "Oval" | "Poly") {
            fill.push(i);
            fkinds.push(o.style.fkind());
            fcolors.push(o.style.get(Attr::Fcolor).unwrap_or("0").to_string());
        }
    }
    d.units = d.n_dev + d.n_line + d.n_text + d.n_shape + d.n_point + d.n_other;
    // only wires: count runs (a run of several pieces is one wire)
    let mut wire_runs = 0;
    if seen_groups.is_empty() && !singles.is_empty() && d.n_line == singles.len() - d.n_point {
        let mut runs: Vec<Vec<ElementId>> = Vec::new();
        for &i in &singles {
            if !m.is_line(i) || runs.iter().any(|r| r.contains(&i)) {
                continue;
            }
            runs.push(sess.wire_chain(page, i));
        }
        wire_runs = runs.len();
        let length: f64 = singles.iter().filter_map(|i| m.line_ends(*i)).map(|(a, b)| ((b[0] - a[0]).powi(2) + (b[1] - a[1]).powi(2)).sqrt()).sum();
        d.wire = Some(WireDetail { runs: wire_runs, segments: d.n_line, length });
    }
    if !stroke.is_empty() && stroke.len() == d.units {
        d.stroke = Some(StrokeDetail {
            lsize: same(&lsizes).map(|v| v as f64 / 100.0),
            lkind: same(&lkinds),
            lcolor: same(&lcolors),
            fill: !fill.is_empty() && fill.len() == d.units,
            fkind: same(&fkinds),
            fcolor: same(&fcolors),
        });
    }

    // a single device
    if seen_groups.len() == 1 && singles.is_empty() {
        let g = *seen_groups.iter().next().expect("exactly one group seen: checked with len() == 1 above");
        let Some(group) = m.device_of(g) else { return Some(d) };
        let mut dev = DevDetail { first: group.id, project: sess.project().is_some(), ..Default::default() };
        for &i in &group.members {
            let Some(o) = doc.obj(i) else { continue };
            let label = match kxewf::model::kind_name(&m, i).as_str() {
                "sKen" => "Kennzeichen",
                "sBez" => "Bezeichnung",
                "sOrt" => "Ort",
                "sTx1" => "Text 1",
                "sTx2" => "Text 2",
                "sTx3" => "Text 3",
                "sTx4" => "Text 4",
                "sLge" => "Verweislage",
                "sAns" => {
                    dev.pins.push(PinRow { obj: i, text: o.text().unwrap_or_default() });
                    continue;
                }
                _ => continue,
            };
            let t = o.text().unwrap_or_default();
            if label == "Kennzeichen" {
                dev.tag = t.replace('\n', " ");
            }
            dev.fields.push(FieldRow { obj: i, label, text: t });
        }
        if let Some(sy) = Some(group) {
            let kind = x.kind(sy.id).to_string();
            dev.sub = kind.clone();
            dev.typ = sy.article.clone();
            let devs = sess.devices();
            if let Some(r) = sy.placement.and_then(|id| devs.placement(id)) {
                dev.name = r.name.clone();
                dev.sub = format!("{}, {}", r.symbol, kind);
                dev.lage = format!("{}, Sym {}", r.location, r.id);
                for (k, c) in &r.slots {
                    let t = c.and_then(|c| devs.placement(c)).map(|x| format!("/{}", x.location)).unwrap_or_else(|| "frei".into());
                    dev.slots.push((k.to_string(), t));
                }
                // contact (`LKon_*`): position of its coil
                if r.role == kxmodel::Role::Linked && matches!(r.class, kxmodel::Class::Coil | kxmodel::Class::Switch | kxmodel::Class::Protection) {
                    dev.coil = Some(r.master.and_then(|m| devs.placement(m)).map(|m| format!("/{}", m.location)).ok_or(()));
                }
                let (ty, chosen) = match devs.device_of(r.id) {
                    Some(d) => crate::commands::devices::type_and_options(w, &devs, d.id),
                    None => (None, vec![]),
                };
                dev.views = super::views::views(&devs, r.id, ty.as_ref(), &chosen);
                if let Some(v) = dev.views.as_mut() {
                    v.channels = super::views::plc_channels(w, &devs, r.id);
                }
            }
            dev.links = sess.link_targets(page, group.id).iter().map(LinkRow::from).collect();
        }
        d.kind = "device";
        d.title = if dev.tag.trim().is_empty() { "(ohne Kennzeichen)".to_string() } else { dev.tag.clone() };
        d.sub = if dev.name.is_empty() { dev.sub.clone() } else { format!("{}, {}", dev.name, dev.sub) };
        d.device = Some(dev);
        return Some(d);
    }
    // a single object
    if seen_groups.is_empty() && singles.len() == 1 {
        let i = singles[0];
        let o = doc.obj(i)?;
        let k = kxewf::model::kind_name(&m, i);
        let mut line_sub = None;
        if k == "Line" {
            if let Some((a, b)) = m.line_ends(i) {
                let (len, ang) = kxsdk::wiring::linemode::length_angle(a, b);
                d.line = Some(LineDetail { obj: i, line: [a[0], a[1], b[0], b[1]], free: [sess.wire_end_free(page, i, 0), sess.wire_end_free(page, i, 1)], length: len, angle: ang });
                line_sub = Some(format!("{} pt, {}°", (len * 10.0).round() / 10.0, (ang * 10.0).round() / 10.0));
            }
        }
        if base_kind(&k) == "Text" {
            let t = o.text().unwrap_or_default();
            d.sub = t.lines().next().unwrap_or_default().chars().take(40).collect();
            d.text = Some(TextDetail { obj: i, text: t, size: o.style.tsize(), just: o.style.tjust() });
        }
        if has_rect(&k) {
            d.rect = sess.obj_rect(page, i).map(|r| (i, r));
        }
        if base_kind(&k) == "Point" {
            d.point = m.junctions.iter().find(|j| j.id == i).map(|j| j.at);
        }
        let (kind, name) = match base_kind(&k) {
            "Line" if k.ends_with("_arr") => ("shape", "Pfeillinie"),
            "Line" => ("wire", "Leitung"),
            "Text" => ("text", "Text"),
            "Feld" => ("text", "Feld"),
            "Point" => ("point", "Verbindungspunkt"),
            "Rect" => ("shape", "Rechteck"),
            "RRect" => ("shape", "Rundeck"),
            "Oval" => ("shape", "Oval"),
            "Arc" => ("shape", "Bogen"),
            "Poly" => ("shape", "Vieleck"),
            _ => ("other", "Objekt"),
        };
        d.kind = kind;
        d.title = name.to_string();
        if let Some(s) = line_sub {
            d.sub = s;
        } else if d.sub.is_empty() {
            d.sub = k.clone();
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
