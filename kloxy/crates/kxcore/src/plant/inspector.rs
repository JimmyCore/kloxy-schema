//! Inspector of the selection (the logic of the right column, without UI).
//!
//! `inspect_full` gives for the selection the sections the right column shows: head (kind, name), device with
//! fields, pins, contact mirror and references, text, frame (size), position, look (line, fill),
//! for wires the geometry (read only). Changes run as commands with an argument (each one undo step):
//!
//! * `sel.set`   `blatt=N;ids=1,2,3` or `blatt=N;sym=S`: set the selection (groups are completed, locked things drop out)
//! * `obj.text`  first line the object number (optionally `N;seite=S`), then the text: field of a device or free text
//! * `obj.style` `attr=lsize;wert=0.5` (lsize, lkind, lcolor, fkind, fcolor, tsize, tjust) for the selection
//! * `obj.pos`   `x=…;y=…`: set the lower left corner of the selection, wires follow
//! * `obj.size`  `obj=N;b=…;h=…`: frame of a rectangle, oval, arc or text
//!
//! Selection signature: `obj.pos` and `obj.style` optionally take `obj=1,2,3;seite=S` (objects of the selection and sheet),
//! `obj.text` and `obj.size` optionally `seite=S`. If the signature differs from the current selection (the UI
//! only sends input when the field is left, by then the selection may be another one), the core refuses:
//! "Auswahl hat sich geändert". Without a signature (command line) the command acts on the current selection.
//! * `dev.type` (article type) belongs to `articles.rs`; the inspector calls it

use crate::base::args::{get, parse_args};
use crate::commands::{CommandOut, Inspect};
use crate::draw::tools::Tool;
use crate::out::out;
use crate::workspace::Workspace;
use kxewf::session::nav::LinkTarget;
use kxewf::session::objgeom::has_rect;
use kxewf::style::{base_kind, Attr};
use kxmodel::edit::{Edit, Fill, Look, Rgb};
use kxmodel::{Align, ElementId};
use kxsdk::geom::prim_bbox;
use serde::Serialize;
use std::collections::BTreeSet;

// ------------------------------------------------------------------ Data

#[derive(Serialize, Clone, Debug)]
pub struct FieldRow {
    pub obj: ElementId,
    pub label: &'static str,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct PinRow {
    pub obj: ElementId,
    pub text: String,
}

#[derive(Serialize, Clone, Debug)]
pub struct LinkRow {
    pub label: String,
    pub page: i64,
    pub sym: kxmodel::PlacementId,
    pub at: Option<[f64; 2]>,
}

impl From<&LinkTarget> for LinkRow {
    fn from(t: &LinkTarget) -> Self {
        LinkRow { label: t.label.clone(), page: t.page, sym: t.placement, at: t.pt }
    }
}

/// A device: fields, pins, contact mirror, references.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DevDetail {
    /// the device (id of its first object)
    pub first: ElementId,
    pub tag: String,
    /// article type (`typ` of the symbol)
    pub typ: String,
    pub name: String,
    /// symbol name and kind
    pub sub: String,
    pub lage: String,
    pub fields: Vec<FieldRow>,
    pub pins: Vec<PinRow>,
    /// contact mirror: (place, position of the contact or "frei")
    pub slots: Vec<(String, String)>,
    pub links: Vec<LinkRow>,
    /// coil of a contactor contact: `Ok` = position, `Err` = no coil assigned
    pub coil: Option<Result<String, ()>>,
    /// project (.ewf): the article type can be changed
    pub project: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct TextDetail {
    pub obj: ElementId,
    pub text: String,
    pub size: f64,
    /// 0 left, 1 centre, 2 right
    pub just: i32,
}

#[derive(Serialize, Clone, Debug)]
pub struct LineDetail {
    pub obj: ElementId,
    pub line: [f64; 4],
    /// ends at free places (otherwise at a device pin)
    pub free: [bool; 2],
    pub length: f64,
    pub angle: f64,
}

#[derive(Serialize, Clone, Debug)]
pub struct WireDetail {
    pub runs: usize,
    pub segments: usize,
    pub length: f64,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct StrokeDetail {
    pub lsize: Option<f64>,
    pub lkind: Option<String>,
    pub lcolor: Option<String>,
    /// fill only if all selected objects are closed
    pub fill: bool,
    pub fkind: Option<i32>,
    pub fcolor: Option<String>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Palette {
    pub dashes: Vec<(&'static str, &'static str)>,
    /// (code, name, colour as `#rrggbb`)
    pub colors: Vec<(&'static str, &'static str, &'static str)>,
}

/// The sections of the inspector for the selection.
#[derive(Serialize, Clone, Debug, Default)]
pub struct InspectDetail {
    /// `device`, `wire`, `text`, `shape`, `point`, `many`, `other`
    pub kind: &'static str,
    /// Sheet and object numbers of the selection: the UI sends them with every change command (selection signature)
    pub page: i64,
    pub sel: Vec<ElementId>,
    pub title: String,
    pub sub: String,
    pub units: usize,
    pub n_dev: usize,
    pub n_line: usize,
    pub n_text: usize,
    pub n_shape: usize,
    pub n_point: usize,
    pub n_other: usize,
    pub bbox: Option<[f64; 4]>,
    pub device: Option<DevDetail>,
    pub text: Option<TextDetail>,
    /// Frame of a single rectangle, oval, arc or text: object and (x, y, w, h)
    pub rect: Option<(ElementId, [f64; 4])>,
    pub line: Option<LineDetail>,
    pub point: Option<[f64; 2]>,
    pub wire: Option<WireDetail>,
    pub stroke: Option<StrokeDetail>,
    pub palette: Palette,
}

const DASHES: &[(&str, &str)] = &[("0", "Durchgezogen"), ("13_3", "Gestrichelt"), ("16_3_1_3", "Strichpunkt"), ("5_3", "Kurz gestrichelt")];
/// Wire colours as in the switch cabinet (IEC 60445 and practice).
const COLORS: &[(&str, &str, &str)] = &[
    ("0", "Schwarz", "#000000"),
    ("&00C00000", "Rot", "#c00000"),
    ("&000050C8", "Blau", "#0050c8"),
    ("&007A4A1E", "Braun", "#7a4a1e"),
    ("&00808080", "Grau", "#808080"),
    ("&00008040", "Grün", "#008040"),
    ("&00E07000", "Orange", "#e07000"),
];

/// Dash and gap lengths of a line kind code (`0` is solid).
fn dash_lengths(code: &str) -> Vec<f64> {
    match code.trim() {
        "0" => Vec::new(),
        c => c.split('_').filter_map(num).collect(),
    }
}

fn same<T: PartialEq + Clone>(v: &[T]) -> Option<T> {
    let f = v.first()?.clone();
    v.iter().all(|x| *x == f).then_some(f)
}

fn num(v: &str) -> Option<f64> {
    crate::base::num::parse_f64(v)
}

/// Number for a key: if it is missing (or empty), `Ok(None)`; if something is there that is no finite number (text,
/// `nan`, `inf`), an error with a message, so that a half command never runs with the rest of the values.
fn opt_num(a: &[(String, String)], keys: &[&str], what: &str) -> Result<Option<f64>, String> {
    match get(a, keys).map(str::trim).filter(|v| !v.is_empty()) {
        None => Ok(None),
        Some(v) => crate::base::num::parse_f64_for(what, v).map(Some),
    }
}

const STALE: &str = "Auswahl hat sich geändert";

/// Object from an argument of the UI: the same number it got with the drawing (the id).
pub(crate) fn obj_of(v: &str) -> Option<ElementId> {
    v.trim().parse::<u64>().ok().and_then(kxewf::model::from_handle)
}

/// Checks the selection signature (`seite=S`, with `with_ids` also `obj=1,2,3`) against the current selection.
/// `Some(answer)` = refused; if the signature is missing, nothing is checked.
pub(crate) fn stale(w: &Workspace, a: &[(String, String)], with_ids: bool) -> Option<CommandOut> {
    if let Some(v) = get(a, &["seite", "blatt", "page"]) {
        if v.trim().parse::<i64>().ok() != Some(w.view.sel_page()) {
            return Some(out(w, false, STALE, vec![]));
        }
    }
    if with_ids {
        if let Some(v) = get(a, &["obj"]) {
            let want: Option<BTreeSet<ElementId>> = v.split(',').map(obj_of).collect();
            let have: BTreeSet<ElementId> = w.sel_ids().into_iter().collect();
            if want.as_ref() != Some(&have) {
                return Some(out(w, false, STALE, vec![]));
            }
        }
    }
    None
}

// ------------------------------------------------------------------ Reading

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
        let g = *seen_groups.iter().next().expect("genau eine Gruppe gesehen: weiter oben mit len() == 1 geprüft");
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

// ------------------------------------------------------------------ Commands

fn selected_unit_ids(w: &Workspace, obj: ElementId) -> bool {
    // the object belongs to the selection (itself or through its device)
    if w.view.selection().contains(&obj) {
        return true;
    }
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(w.view.sel_page())) else { return false };
    m.device_of(obj).is_some_and(|g| g.members.iter().any(|i| w.view.selection().contains(i)))
}

/// `sel.set`: sets the selection (from device tree, object list, references).
pub fn sel_set(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(page) = get(&a, &["blatt", "page"]).and_then(|v| v.trim().parse::<i64>().ok()) else { return out(w, false, "Blatt fehlt: blatt=N;ids=1,2,3 oder blatt=N;sym=S.", vec![]) };
    let ids: Vec<ElementId> = if let Some(sym) = get(&a, &["sym"]).and_then(|v| v.parse::<kxmodel::PlacementId>().ok()) {
        w.doc.locate_symbol(page, sym)
    } else {
        if w.doc.session.as_ref().and_then(|s| s.doc(page)).is_none() {
            return out(w, false, format!("Blatt {page} gibt es nicht."), vec![]);
        }
        let raw: Vec<ElementId> = get(&a, &["ids"]).unwrap_or("").split(',').filter_map(obj_of).collect();
        w.doc.session.as_ref().map(|s| s.expand_groups(page, &raw)).unwrap_or_default()
    };
    let ids: Vec<ElementId> = {
        let ok = w.doc.selectable(page);
        ids.into_iter().filter(|i| ok(*i)).collect()
    };
    if ids.is_empty() {
        return out(w, false, "Nichts zu wählen: das Objekt ist gesperrt oder steht nicht (mehr) auf dem Blatt.", vec![]);
    }
    w.set_tool(Tool::Select);
    w.select_ids(page, ids);
    w.set_view_page(page);
    let n = w.sel_units();
    out(w, true, format!("{n} {} gewählt", if n == 1 { "Objekt" } else { "Objekte" }), vec![])
}

/// `obj.text`: first line the object number, then the new text.
pub fn obj_text(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let raw = arg.unwrap_or("");
    let (head, text) = raw.split_once('\n').unwrap_or((raw, ""));
    let (num_part, sig) = head.split_once(';').unwrap_or((head, ""));
    let Some(obj) = obj_of(num_part) else { return out(w, false, "Objektnummer fehlt (erste Zeile).", vec![]) };
    if let Some(r) = stale(w, &parse_args(Some(sig)), false) {
        return r;
    }
    let page = w.view.sel_page();
    if w.view.selection().is_empty() || !selected_unit_ids(w, obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    let text = text.trim_end_matches(['\r', '\n']).replace("\r\n", "\n");
    let (kind, old) = {
        let Some(o) = w.doc.session.as_ref().and_then(|s| s.doc(page)).and_then(|d| d.obj(obj)) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
        let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return out(w, false, "Objekt gibt es nicht.", vec![]) };
        (kxewf::model::kind_name(&m, obj), o.text().unwrap_or_default())
    };
    let editable = matches!(kind.as_str(), "sKen" | "sBez" | "sOrt" | "sTx1" | "sTx2" | "sTx3" | "sTx4" | "sLge" | "sAns") || kind == "Text";
    if !editable {
        return out(w, false, "Dieser Text lässt sich hier nicht ändern.", vec![]);
    }
    if !w.doc.selectable(page)(obj) && kind == "Text" {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let mut text = if kind == "sKen" { text.replace('\n', " ").trim().to_string() } else { text };
    if kind == "sKen" {
        if text.is_empty() {
            return out(w, false, "Kennzeichen darf nicht leer sein.", vec![]);
        }
        if !text.starts_with(['-', '=', '+']) {
            text = w.doc.session.as_ref().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").tag_text(&text);
        }
    } else if kind == "Text" && text.trim().is_empty() {
        return out(w, false, "Der Text darf nicht leer sein (Löschen: Entf).", vec![]);
    }
    if text == old {
        return out(w, true, "Text unverändert.", vec![]);
    }
    w.doc.checkpoint();
    if let Err(e) = kxsdk::ops::set_text(w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl"), page, obj, &text) {
        w.doc.drop_checkpoint();
        return out(w, false, e.to_string(), vec![]);
    }
    w.doc.touch(page);
    out(w, true, if kind == "sKen" { format!("Kennzeichen {text}") } else { "Text geändert.".to_string() }, vec![page])
}

/// Objects of the selection that a look property acts on.
fn style_targets(w: &Workspace, attr: Attr) -> Vec<ElementId> {
    let page = w.view.sel_page();
    let Some(m) = w.doc.session.as_ref().and_then(|s| s.model(page)) else { return vec![] };
    let ok = w.doc.selectable(page);
    w.sel_ids()
        .into_iter()
        .filter(|i| ok(*i) && m.device_of(*i).is_none())
        .filter(|i| {
            let k = kxewf::model::kind_name(&m, *i);
            let base = base_kind(&k);
            match attr {
                Attr::Lsize | Attr::Lkind | Attr::Lcolor => matches!(base, "Line" | "Rect" | "RRect" | "Oval" | "Arc" | "Poly"),
                Attr::Fkind | Attr::Fcolor => matches!(base, "Rect" | "RRect" | "Oval" | "Poly"),
                Attr::Tsize | Attr::Tjust => base == "Text",
                _ => false,
            }
        })
        .collect()
}

/// `obj.style`: `attr=lsize;wert=0.5`.
pub fn obj_style(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (Some(name), Some(raw)) = (get(&a, &["attr", "eigenschaft"]), get(&a, &["wert", "value"])) else { return out(w, false, "Eigenschaft und Wert fehlen: attr=lsize;wert=0.5.", vec![]) };
    // `look`: the operation that sets the value; none where it needs the current fill colour of each object
    let (attr, value, look): (Attr, String, Option<Look>) = match name.trim().to_lowercase().as_str() {
        "lsize" => match num(raw).filter(|v| (0.25..=10.0).contains(v)) {
            Some(v) => (Attr::Lsize, kxewf::num::fmt_num(v), Some(Look::LineWidth(v))),
            None => return out(w, false, "Linienstärke: 0,25 bis 10 pt.", vec![]),
        },
        "lkind" => {
            if !DASHES.iter().any(|d| d.0 == raw.trim()) {
                return out(w, false, "Linientyp: 0, 13_3, 16_3_1_3 oder 5_3.", vec![]);
            }
            (Attr::Lkind, raw.trim().to_string(), Some(Look::Dash(dash_lengths(raw))))
        }
        "lcolor" | "fcolor" => {
            let r = raw.trim();
            if !COLORS.iter().any(|c| c.0 == r) {
                return out(w, false, "Farbe: einer der Farbcodes (0, &00C00000, …).", vec![]);
            }
            if name.trim().eq_ignore_ascii_case("lcolor") {
                let c = kxewf::draw::Color::parse(r);
                (Attr::Lcolor, r.to_string(), Some(Look::LineColor(Rgb(c.0, c.1, c.2))))
            } else {
                (Attr::Fcolor, r.to_string(), None)
            }
        }
        "fkind" => match raw.trim() {
            "0" => (Attr::Fkind, "0".to_string(), Some(Look::Fill(Fill::None))),
            "8" => (Attr::Fkind, "8".to_string(), Some(Look::Fill(Fill::Paper))),
            "1" => (Attr::Fkind, "1".to_string(), None),
            _ => return out(w, false, "Füllung: 0 (keine), 8 (weiss) oder 1 (Farbe).", vec![]),
        },
        "tsize" => match num(raw).filter(|v| (4.0..=72.0).contains(v)) {
            Some(v) => (Attr::Tsize, kxewf::num::fmt_num(v), Some(Look::TextSize(v))),
            None => return out(w, false, "Schriftgrösse: 4 bis 72 pt.", vec![]),
        },
        "tjust" => match raw.trim() {
            "0" => (Attr::Tjust, "0".to_string(), Some(Look::Align(Align::Left))),
            "1" => (Attr::Tjust, "1".to_string(), Some(Look::Align(Align::Center))),
            "2" => (Attr::Tjust, "2".to_string(), Some(Look::Align(Align::Right))),
            _ => return out(w, false, "Ausrichtung: 0 links, 1 mittig, 2 rechts.", vec![]),
        },
        other => return out(w, false, format!("Eigenschaft „{other}“ kennt der Befehl nicht."), vec![]),
    };
    let page = w.view.sel_page();
    let targets = style_targets(w, attr);
    if targets.is_empty() {
        return out(w, false, "Dafür ist nichts Passendes gewählt (oder es ist gesperrt).", vec![]);
    }
    let differs = {
        let doc = w.doc.session.as_ref().and_then(|s| s.doc(page)).expect("Blatt vorhanden: style_targets war oben nicht leer");
        targets.iter().any(|i| doc.obj(*i).is_some_and(|o| o.style.get(attr).map(|v| v.trim()) != Some(value.as_str())))
    };
    if !differs {
        return out(w, true, "Darstellung unverändert.", vec![]);
    }
    w.doc.checkpoint();
    {
        let s = w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl");
        match look {
            Some(look) => {
                if let Err(e) = kxsdk::ops::apply(s, page, |sheet| Edit::Restyle { sheet, ids: targets.clone(), look }) {
                    w.doc.drop_checkpoint();
                    return out(w, false, e.to_string(), vec![]);
                }
            }
            None => {
                for i in &targets {
                    s.set_obj_style(page, *i, attr, &value);
                }
            }
        }
    }
    w.doc.touch(page);
    out(w, true, format!("Darstellung geändert ({} Objekte).", targets.len()), vec![page])
}

/// `obj.pos`: `x=…;y=…`: lower left corner of the selection; what is missing stays.
pub fn obj_pos(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    if let Some(r) = stale(w, &a, true) {
        return r;
    }
    let (x, y) = match (opt_num(&a, &["x"], "Position x"), opt_num(&a, &["y"], "Position y")) {
        (Ok(x), Ok(y)) => (x, y),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if x.is_none() && y.is_none() {
        return out(w, false, "Position fehlt: x=…;y=….", vec![]);
    }
    let page = w.view.sel_page();
    if w.view.selection().is_empty() {
        return out(w, false, "Nichts gewählt.", vec![]);
    }
    let items = w.doc.page_items(page);
    let sel: BTreeSet<ElementId> = w.sel_ids().into_iter().collect();
    let mut bb: Option<[f64; 4]> = None;
    for it in items.iter() {
        if it.obj.map(|o| sel.contains(&o)).unwrap_or(false) {
            let b = prim_bbox(&it.prim);
            if b.iter().all(|v| v.is_finite()) {
                bb = Some(match bb {
                    Some(c) => [c[0].min(b[0]), c[1].min(b[1]), c[2].max(b[2]), c[3].max(b[3])],
                    None => b,
                });
            }
        }
    }
    let Some(bb) = bb else { return out(w, false, "Die Auswahl hat keine Lage.", vec![]) };
    let d = [x.map(|v| v - bb[0]).unwrap_or(0.0), y.map(|v| v - bb[1]).unwrap_or(0.0)];
    if d[0].abs() < 1e-9 && d[1].abs() < 1e-9 {
        return out(w, true, "Position unverändert.", vec![]);
    }
    if d[0].abs() > 1e5 || d[1].abs() > 1e5 {
        return out(w, false, "Die Position liegt weit ausserhalb des Blatts.", vec![]);
    }
    let moved = w.sel_ids();
    w.doc.checkpoint();
    w.doc.move_following(page, &moved, d);
    w.select_ids(page, moved);
    w.doc.touch(page);
    out(w, true, format!("Verschoben um {} / {} pt.", (d[0] * 100.0).round() / 100.0, (d[1] * 100.0).round() / 100.0), vec![page])
}

/// `obj.size`: `obj=N;b=…;h=…` (width, height; at least 1).
pub fn obj_size(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let a = parse_args(arg);
    let Some(obj) = get(&a, &["obj"]).and_then(obj_of) else { return out(w, false, "Objektnummer fehlt: obj=N.", vec![]) };
    if let Some(r) = stale(w, &a, false) {
        return r;
    }
    let (b, h) = match (opt_num(&a, &["b", "w"], "Breite"), opt_num(&a, &["h"], "Höhe")) {
        (Ok(b), Ok(h)) => (b, h),
        (Err(e), _) | (_, Err(e)) => return out(w, false, e, vec![]),
    };
    if b.is_none() && h.is_none() {
        return out(w, false, "Breite oder Höhe fehlt: b=…;h=….", vec![]);
    }
    if b.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) || h.map(|v| !(1.0..=10_000.0).contains(&v)).unwrap_or(false) {
        return out(w, false, "Grösse: 1 bis 10000 pt.", vec![]);
    }
    let page = w.view.sel_page();
    if !w.view.selection().contains(&obj) {
        return out(w, false, "Dieses Objekt ist nicht gewählt.", vec![]);
    }
    if !w.doc.selectable(page)(obj) {
        return out(w, false, "Gesperrt (Strg+Umschalt+L entsperrt)", vec![]);
    }
    let Some(r) = w.doc.session.as_ref().and_then(|s| s.obj_rect(page, obj)) else { return out(w, false, "Dieses Objekt hat keinen Rahmen.", vec![]) };
    let new = [r[0], r[1], b.unwrap_or(r[2]), h.unwrap_or(r[3])];
    if new == r {
        return out(w, true, "Grösse unverändert.", vec![]);
    }
    w.doc.checkpoint();
    if !w.doc.session.as_mut().expect("Schema offen: exec_arg prüft is_open vor jedem Befehl").set_obj_rect(page, obj, new) {
        w.doc.drop_checkpoint();
        return out(w, false, "Die Grösse liess sich nicht ändern.", vec![]);
    }
    w.doc.touch(page);
    out(w, true, "Grösse geändert.", vec![page])
}
