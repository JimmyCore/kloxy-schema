//! Device tree and object list for the left column:
//!
//! * `device_tree`: the devices and cables of the project by kind, then by tag, below them their symbols with location
//!   (read only, from the register of the project).
//! * `page_objects`: the objects of a sheet by type (devices, wires, texts, shapes, points); each row names the
//!   elements a click selects and the spot on the sheet.
//! * `locate_symbol`: the elements of the device of a symbol of the project.
//!
//! The plant view (navigator) is `Workspace::nav_rows` (`kxcore::project`).

use crate::workspace::Document;

use serde::Serialize;
use std::collections::BTreeSet;

/// A symbol of a device or cable in the tree.
#[derive(Serialize, Clone, Debug)]
pub struct DevRow {
    pub sym: kxmodel::PlacementId,
    pub name: String,
    pub sign: String,
    pub typ: String,
    pub lage: String,
    pub page: Option<i64>,
}

/// A tag with its symbols.
#[derive(Serialize, Clone, Debug)]
pub struct DevTag {
    pub label: String,
    /// `=plant +place`
    pub place: String,
    pub rows: Vec<DevRow>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DevGroup {
    pub title: &'static str,
    pub tags: Vec<DevTag>,
}

#[derive(Serialize, Clone, Debug)]
pub struct DevTree {
    /// the tree is for projects only (.ewf)
    pub is_project: bool,
    pub groups: Vec<DevGroup>,
    /// number of tags in all
    pub total: usize,
}

const TITLES: [&str; 5] = ["Geräte", "Abgänge", "Klemmen", "Kabel", "Weitere"];

fn category(t: &kxmodel::Tagged) -> usize {
    use kxmodel::{Class, Tagged};
    match t {
        Tagged::Cable(_) => 3,
        Tagged::Device(d) => match d.class {
            Class::Field(_) | Class::Equipment | Class::Protection => 0,
            Class::Break | Class::PlcChannel => 1,
            Class::Terminal => 2,
            _ => 4,
        },
    }
}

/// Sorts `Q2` before `Q10`.
fn natural_key(s: &str) -> (String, u64, String) {
    let letters: String = s.chars().take_while(|c| !c.is_ascii_digit()).collect();
    let rest = &s[letters.len()..];
    let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
    let tail = rest[digits.len()..].to_string();
    (letters.to_lowercase(), digits.parse().unwrap_or(0), tail)
}

/// A row of the object list.
#[derive(Serialize, Clone, Debug)]
pub struct ObjRow {
    /// the elements a click selects (a device with all its parts, a wire with all its pieces)
    pub ids: Vec<kxmodel::ElementId>,
    pub label: String,
    pub sub: String,
    /// centre of the object on the sheet
    pub at: [f64; 2],
}

/// Objects of one kind.
#[derive(Serialize, Clone, Debug)]
pub struct ObjGroup {
    /// `device`, `wire`, `text`, `shape`, `point`
    pub kind: &'static str,
    pub title: &'static str,
    /// number of objects (more than `rows` when the list is cut)
    pub total: usize,
    pub rows: Vec<ObjRow>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct PageObjects {
    pub page: i64,
    pub groups: Vec<ObjGroup>,
}

/// The list shows no more rows per kind.
const ROWS_MAX: usize = 300;

fn centre(b: [f64; 4]) -> [f64; 2] {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

fn union(a: Option<[f64; 4]>, b: [f64; 4]) -> Option<[f64; 4]> {
    Some(match a {
        Some(x) => [x[0].min(b[0]), x[1].min(b[1]), x[2].max(b[2]), x[3].max(b[3])],
        None => b,
    })
}

impl Document {
    /// The objects of the sheet by type, without form parts (locked frames, title block).
    pub fn page_objects(&self, page: i64) -> PageObjects {
        let mut res = PageObjects { page, groups: vec![] };
        let Some(m) = self.model(page) else { return res };
        let mut dev = ObjGroup { kind: "device", title: "Geräte", total: 0, rows: vec![] };
        let mut wire = ObjGroup { kind: "wire", title: "Leitungen", total: 0, rows: vec![] };
        let mut text = ObjGroup { kind: "text", title: "Texte", total: 0, rows: vec![] };
        let mut shape = ObjGroup { kind: "shape", title: "Formen", total: 0, rows: vec![] };
        let mut point = ObjGroup { kind: "point", title: "Verbindungspunkte", total: 0, rows: vec![] };
        // devices: each with tag or symbol
        for dv in &m.devices {
            let tag = dv.tag();
            dev.total += 1;
            if dev.rows.len() < ROWS_MAX {
                let name = dv.placement.and_then(|id| self.devices().placement(id).map(|p| p.name.clone())).unwrap_or_default();
                dev.rows.push(ObjRow {
                    ids: dv.members.clone(),
                    label: if tag.is_empty() { "(ohne Kennzeichen)".into() } else { tag },
                    sub: if name.is_empty() { dv.symbol_name.clone() } else { name },
                    at: dv.bbox.map(centre).unwrap_or([0.0, 0.0]),
                });
            }
        }
        // single objects outside the devices
        let locked = |id: kxmodel::ElementId| m.is_form(id);
        let mut seen: BTreeSet<kxmodel::ElementId> = BTreeSet::new();
        for &id in &m.order {
            if seen.contains(&id) || locked(id) {
                continue;
            }
            match m.what(id) {
                kxmodel::What::Wire(_) => {
                    let chain = m.conductor_of(id).map(|c| c.wires.clone()).filter(|c| !c.is_empty()).unwrap_or_else(|| vec![id]);
                    seen.extend(chain.iter().copied());
                    wire.total += 1;
                    if wire.rows.len() < ROWS_MAX {
                        let (mut len, mut bb) = (0.0, None);
                        for &j in &chain {
                            if let Some((p, q)) = m.line_ends(j) {
                                let v = [p[0], p[1], q[0], q[1]];
                                len += ((v[2] - v[0]).powi(2) + (v[3] - v[1]).powi(2)).sqrt();
                                bb = union(bb, [v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])]);
                            }
                        }
                        wire.rows.push(ObjRow {
                            ids: chain.clone(),
                            label: "Leitung".into(),
                            sub: format!("{} Stück{}, {} pt", chain.len(), if chain.len() == 1 { "" } else { "e" }, len.round()),
                            at: bb.map(centre).unwrap_or([0.0, 0.0]),
                        });
                    }
                }
                kxmodel::What::Text(i) => {
                    let first = m.texts[*i].text.lines().next().unwrap_or_default().trim().to_string();
                    if first.is_empty() {
                        continue;
                    }
                    text.total += 1;
                    if text.rows.len() < ROWS_MAX {
                        text.rows.push(ObjRow { ids: vec![id], label: first.chars().take(60).collect(), sub: String::new(), at: m.extent(id).map(centre).unwrap_or([0.0, 0.0]) });
                    }
                }
                kxmodel::What::Junction(i) => {
                    point.total += 1;
                    if point.rows.len() < ROWS_MAX {
                        let at = m.junctions[*i].at;
                        point.rows.push(ObjRow { ids: vec![id], label: "Punkt".into(), sub: format!("{} / {}", at[0].round(), at[1].round()), at });
                    }
                }
                kxmodel::What::Line(i) | kxmodel::What::Shape(i) => {
                    use kxmodel::ShapeKind as K;
                    let name = match m.shapes[*i].kind {
                        K::Line => "Linie",
                        K::Arrow => "Pfeillinie",
                        K::Rect => "Rechteck",
                        K::RoundRect => "Rundeck",
                        K::Oval => "Oval",
                        K::Arc => "Bogen",
                        K::Poly => "Vieleck",
                    };
                    shape.total += 1;
                    if shape.rows.len() < ROWS_MAX {
                        shape.rows.push(ObjRow { ids: vec![id], label: name.into(), sub: String::new(), at: m.extent(id).map(centre).unwrap_or([0.0, 0.0]) });
                    }
                }
                _ => {}
            }
        }
        // top to bottom, then left to right (y grows upwards)
        for g in [&mut dev, &mut wire, &mut text, &mut shape, &mut point] {
            g.rows.sort_by(|a, b| b.at[1].round().total_cmp(&a.at[1].round()).then(a.at[0].total_cmp(&b.at[0])));
        }
        res.groups = [dev, wire, text, shape, point].into_iter().filter(|g| g.total > 0).collect();
        res
    }

    /// The device tree of the project: kind, tag, symbols. A single sheet has none.
    pub fn device_tree(&self) -> DevTree {
        if !self.has_project() {
            return DevTree { is_project: false, groups: vec![], total: 0 };
        }
        let devs = self.devices();
        let mut groups: Vec<DevGroup> = TITLES.iter().map(|t| DevGroup { title: t, tags: Vec::new() }).collect();
        for d in devs.tagged() {
            let mut place = String::new();
            if !d.plant().is_empty() {
                place.push('=');
                place.push_str(d.plant());
            }
            if !d.place().is_empty() {
                if !place.is_empty() {
                    place.push(' ');
                }
                place.push('+');
                place.push_str(d.place());
            }
            let label = if d.tag().is_empty() { "(ohne Kennz.)".to_string() } else { format!("-{}", d.tag()) };
            let rows = d
                .placements()
                .iter()
                .filter_map(|p| devs.placement(*p))
                .map(|p| DevRow {
                    sym: p.id,
                    name: p.name.clone(),
                    sign: p.symbol.clone(),
                    typ: p.article.clone(),
                    lage: p.location.clone(),
                    page: p.location.split('.').next().and_then(|n| n.trim().parse::<i64>().ok()).filter(|n| *n > 0),
                })
                .collect();
            groups[category(&d)].tags.push(DevTag { label, place, rows });
        }
        for g in &mut groups {
            g.tags.retain(|t| !t.rows.is_empty());
            g.tags.sort_by(|a, b| natural_key(a.label.trim_start_matches('-')).cmp(&natural_key(b.label.trim_start_matches('-'))));
            for t in &mut g.tags {
                t.rows.sort_by(|a, b| a.page.cmp(&b.page).then_with(|| a.lage.cmp(&b.lage)));
            }
        }
        groups.retain(|g| !g.tags.is_empty());
        let total = groups.iter().map(|g| g.tags.len()).sum();
        DevTree { is_project: true, groups, total }
    }

    /// The device of symbol `sym` on sheet `page`: all elements of its group (empty when it is not there).
    pub fn locate_symbol(&self, page: i64, sym: kxmodel::PlacementId) -> Vec<kxmodel::ElementId> {
        let Some(m) = self.model(page) else { return vec![] };
        m.placement(sym).map(|d| d.members.clone()).unwrap_or_default()
    }
}
