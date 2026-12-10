//! Text group at a principle symbol: the lines beside a pump,
//! valve or sensor in the principle diagram (AKS, designation, BMK, article) are made from the
//! aggregate and the electrical device and stay current.
//!
//! * The group is made of ordinary free texts (`Obj Text`), one per line, so colleagues working in
//!   EWF see and edit normal texts. Nothing is added to the `.ewf`.
//! * The link lives in the plant model ([`crate::plant::aggregates::PlantModel::princ_labels`]): which symbol
//!   (its `Sym` number on the page), which AKS, where each line stands relative to the symbol and
//!   what was last written. Positions are *relative*, so a moved symbol does not change the record.
//! * [`follow`] keeps the group current after every edit, with the same rules as the channel
//!   texts: a line follows a new value only while its text still is what was written (or what was
//!   written before, so undo works); a text someone typed over is left alone. When the symbol was
//!   moved, the lines that still stand where they were put move along. A line the person moved or
//!   deleted is let go.
//!
//! Values (`{aks}`, `{aggregat.name}`, `{bmk}`, `{artikel.bezeichnung}` …) come from [`values_for`]:
//! the aggregate of the plant model with this AKS and the electrical device that carries the same
//! AKS (its tag and its article).

mod native;
mod template;
mod values;

pub use native::{align_native_row, native_layout, native_marker};
pub use template::{pick_template, starter_template, starter_templates, PrincipleTemplate, Side};
pub use values::{aggregate_for, collect_values, device_aks, label_key, values_for, values_for_ken};

use crate::symbols::labels::render;
use kxewf::draw::text_width;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Wires};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Distance between the lines (pt) and between symbol and text.
const LINE_H: f64 = 12.0;
const GAP: f64 = 6.0;
/// How exactly a text must stand where the record says (pt).
const TOL: f64 = 1.2;

fn dp(v: f64) -> i64 {
    (v * 10.0).round() as i64
}

fn pt(v: i64) -> f64 {
    v as f64 / 10.0
}

/// One line of a group. `text` empty = there is no text object (yet).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineRec {
    /// what was written last
    pub text: String,
    /// what was written before (an undo brings it back)
    #[serde(default)]
    pub prev: String,
    /// lower left corner of the text relative to the symbol origin, in 0.1 pt
    pub rel: [i64; 2],
    /// text size in 0.1 pt
    pub size: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrincipleLabel {
    pub page: i64,
    /// `Sym` number of the symbol
    pub sym: kxmodel::PlacementId,
    /// the AKS of the aggregate (`L01.TF21`); in [`crate::principle::xrefs`] records the key of the electrical device
    pub aks: String,
    /// the linked electrical device (`Ken` record) when the link does not go through the AKS (sensor "-B7" without
    /// AKS). The record stays the same on renaming: -B7 becomes -B12 and the link holds
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ken: Option<kxmodel::DeviceId>,
    /// native link: the symbol is a part symbol of the device (`LGer` with `sym`, as in EWF); tag, location,
    /// type and AKS show its own fields. The record has no lines; it only says that the reference
    /// into the principle diagram stands at the device ([`crate::principle::xrefs`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub native: bool,
    /// name of the template the group was made with (empty: the first one)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub template: String,
    /// the symbol origin when the group was last put in order, in 0.1 pt
    pub at: [i64; 2],
    pub lines: Vec<LineRec>,
}

/// Whether a library symbol is a principle symbol: no kind (a symbol of EWF's HLK type, not a
/// device with a tag) and pipe or duct connection points (`sPnt`).
pub fn is_principle_symbol(sym: &kxewf::library::SymbolFile) -> bool {
    sym.kind().is_empty() && !kxewf::symwrite::spec_from_file(sym).ports.is_empty()
}

/// The page position and frame of a placed symbol: (origin, `[x y w h]`).
pub(crate) fn symb_geometry(s: &Session, page: i64, sym: kxmodel::PlacementId) -> Option<([f64; 2], [f64; 4])> {
    let m = s.model(page)?;
    let d = m.placement(sym)?;
    let p = d.at;
    let r = s.ewf(page)?.rect(d.symbol).unwrap_or([p[0] - 10.0, p[1] - 10.0, 20.0, 20.0]);
    Some((p, r))
}

/// A free text whose lower left corner is at `p`.
fn find_text(s: &Session, page: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
    let m = s.model(page)?;
    m.texts.iter().find(|t| t.placement.is_none() && (t.at[0] - p[0]).abs() <= TOL && (t.at[1] - p[1]).abs() <= TOL).map(|t| t.id)
}

fn text_of(s: &Session, page: i64, id: kxmodel::ElementId) -> String {
    s.model(page).and_then(|m| m.texts.iter().find(|t| t.id == id).map(|t| t.text.clone())).unwrap_or_default()
}

/// Page on which the symbol `sym` stands (0: nowhere), from the device index.
pub fn page_of_sym_pub(s: &Session, sym: kxmodel::PlacementId) -> i64 {
    page_of_sym(s, sym)
}

pub(crate) fn page_of_sym(s: &Session, sym: kxmodel::PlacementId) -> i64 {
    s.devices().placement(sym).map(|p| p.page).unwrap_or(0)
}

/// Puts a group beside the symbol `sym` of `page`.
pub fn create(s: &mut Session, page: i64, sym: kxmodel::PlacementId, aks: &str, tpl: &PrincipleTemplate, vals: &HashMap<String, String>) -> Result<PrincipleLabel, String> {
    if aks.trim().is_empty() {
        return Err("Ohne AKS lässt sich keine Beschriftung anlegen.".into());
    }
    build(s, page, sym, aks, tpl, vals)
}

/// A group for a symbol that has no aggregate yet: "AKS?" and the name of the symbol. It stays as it
/// is (no value follows) until an aggregate is assigned; assigning makes the real group in its place
/// (`create` removes the old one first). The record has an empty AKS.
pub fn create_placeholder(s: &mut Session, page: i64, sym: kxmodel::PlacementId, tpl: &PrincipleTemplate, name: &str) -> Result<PrincipleLabel, String> {
    let mut vals = HashMap::new();
    vals.insert("aks".to_string(), "AKS?".to_string());
    vals.insert("aggregat.name".to_string(), name.trim().to_string());
    build(s, page, sym, "", tpl, &vals)
}

/// The template for this symbol with the side changed when a connection point (pipe) sits where the
/// group would stand: a pipe through the middle of the text is never wanted. Order: the asked side,
/// then above, then below, then right.
pub fn clear_of_pipes(s: &Session, page: i64, sym: kxmodel::PlacementId, tpl: &PrincipleTemplate) -> PrincipleTemplate {
    let Some((_, rect)) = symb_geometry(s, page, sym) else { return tpl.clone() };
    let ports: Vec<[f64; 2]> = s.port_points(page).into_iter().filter(|p| p.1 == Some(sym)).map(|p| p.0).collect();
    let near = 3.0;
    let blocked = |side: Side| match side {
        Side::Right => ports.iter().any(|p| p[0] >= rect[0] + rect[2] - near && p[1] > rect[1] + rect[3] * 0.2 && p[1] < rect[1] + rect[3] * 0.8),
        Side::Left => ports.iter().any(|p| p[0] <= rect[0] + near && p[1] > rect[1] + rect[3] * 0.2 && p[1] < rect[1] + rect[3] * 0.8),
        Side::Below => ports.iter().any(|p| p[1] <= rect[1] + near),
        Side::Above => ports.iter().any(|p| p[1] >= rect[1] + rect[3] - near),
    };
    let mut out = tpl.clone();
    if blocked(tpl.side) {
        if let Some(side) = [Side::Above, Side::Below, Side::Right].into_iter().find(|s| *s != tpl.side && !blocked(*s)) {
            out.side = side;
        }
    }
    out
}

fn build(s: &mut Session, page: i64, sym: kxmodel::PlacementId, aks: &str, tpl: &PrincipleTemplate, vals: &HashMap<String, String>) -> Result<PrincipleLabel, String> {
    let (origin, rect) = symb_geometry(s, page, sym).ok_or_else(|| "Das Symbol steht nicht auf diesem Blatt.".to_string())?;
    let total = tpl.lines.len() as f64 * LINE_H;
    let texts: Vec<String> = tpl.lines.iter().map(|p| render(p, vals)).collect();
    let width = texts.iter().map(|t| text_width(t, tpl.size)).fold(0.0, f64::max).ceil();
    let (x, top) = match tpl.side {
        Side::Right => (rect[0] + rect[2] + GAP, rect[1] + rect[3] / 2.0 + total / 2.0),
        Side::Left => (rect[0] - GAP - width, rect[1] + rect[3] / 2.0 + total / 2.0),
        Side::Below => (rect[0], rect[1] - GAP + 2.0),
        // above the symbol the first line stands nearest to it and the others pile up: lines that stay
        // empty (no device yet) are at the far end and leave no gap
        Side::Above => (rect[0], rect[1] + rect[3] + GAP + LINE_H - 2.0),
    };
    let mut lines = Vec::new();
    for (i, text) in texts.into_iter().enumerate() {
        let at = if tpl.side == Side::Above { [x, top - LINE_H + 2.0 + i as f64 * LINE_H] } else { [x, top - (i as f64 + 1.0) * LINE_H + 2.0] };
        if !text.is_empty() {
            crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text: text.clone(), size: tpl.size })?;
        }
        lines.push(LineRec { text, prev: String::new(), rel: [dp(at[0] - origin[0]), dp(at[1] - origin[1])], size: dp(tpl.size) });
    }
    Ok(PrincipleLabel { page, sym, aks: aks.trim().to_string(), ken: None, native: false, template: tpl.name.clone(), at: [dp(origin[0]), dp(origin[1])], lines })
}

/// Removes the texts of a group. Returns how many were removed.
pub fn remove(s: &mut Session, label: &PrincipleLabel) -> usize {
    let Some((origin, _)) = symb_geometry(s, label.page, label.sym) else { return 0 };
    let mut idx = Vec::new();
    for l in label.lines.iter().filter(|l| !l.text.is_empty()) {
        let p = [origin[0] + pt(l.rel[0]), origin[1] + pt(l.rel[1])];
        let old = [pt(label.at[0]) + pt(l.rel[0]), pt(label.at[1]) + pt(l.rel[1])];
        if let Some(i) = find_text(s, label.page, p).or_else(|| find_text(s, label.page, old)) {
            if !idx.contains(&i) {
                idx.push(i);
            }
        }
    }
    let n = idx.len();
    let _ = crate::ops::apply(s, label.page, |sheet| Edit::Delete { sheet, ids: idx });
    n
}

/// What [`follow`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FollowReport {
    /// texts written, created or moved
    pub changed: usize,
    /// things that need a person: a group without its symbol, a line that was moved away
    pub notes: Vec<String>,
}

/// A group for a symbol linked through the device `ken` (with or without AKS).
pub fn create_linked(
    s: &mut Session,
    page: i64,
    sym: kxmodel::PlacementId,
    aks: &str,
    ken: kxmodel::DeviceId,
    tpl: &PrincipleTemplate,
    vals: &HashMap<String, String>,
) -> Result<PrincipleLabel, String> {
    let mut l = build(s, page, sym, aks, tpl, vals)?;
    l.ken = Some(ken);
    Ok(l)
}

/// Puts all groups in order after an edit. `values` come from [`collect_values`]. `renames` are the
/// AKS changes of devices (`old`, `new`) since the last run.
pub fn follow(s: &mut Session, labels: &mut [PrincipleLabel], tpls: &[PrincipleTemplate], values: &HashMap<String, HashMap<String, String>>, renames: &[(String, String)]) -> FollowReport {
    let mut rep = FollowReport::default();
    for label in labels.iter_mut() {
        if label.native {
            // the fields of the part symbol follow by themselves (tag, position); only the position has to follow the tag
            if align_native_row(s, label.page, label.sym) {
                rep.changed += 1;
            }
            continue;
        }
        if let Some((_, new)) = renames.iter().find(|(old, _)| old.eq_ignore_ascii_case(&label.aks)) {
            label.aks = new.clone();
        }
        let Some((origin, _)) = symb_geometry(s, label.page, label.sym) else {
            rep.notes.push(format!("Beschriftung {}: das Symbol fehlt auf Blatt {}", label.aks, label.page));
            continue;
        };
        let old_origin = [pt(label.at[0]), pt(label.at[1])];
        let (dx, dy) = (origin[0] - old_origin[0], origin[1] - old_origin[1]);
        let vals = values.get(&label_key(label)).cloned().unwrap_or_default();
        // the template the group was made with; when it is gone (renamed, deleted) the general one
        let fallback = starter_template();
        let tpl = tpls.iter().find(|t| t.name == label.template).or_else(|| tpls.first()).unwrap_or(&fallback);
        // the template may have grown: more slots
        for i in label.lines.len()..tpl.lines.len() {
            let (x0, y0) = label.lines.first().map(|l| (l.rel[0], l.rel[1])).unwrap_or((dp(GAP), 0));
            label.lines.push(LineRec { text: String::new(), prev: String::new(), rel: [x0, y0 - dp(LINE_H * i as f64)], size: dp(tpl.size) });
        }
        for (i, rec) in label.lines.iter_mut().enumerate() {
            let here = [origin[0] + pt(rec.rel[0]), origin[1] + pt(rec.rel[1])];
            // a placeholder group (no aggregate yet) keeps what it says until one is assigned
            let wanted = if label.aks.is_empty() && label.ken.is_none() { rec.text.clone() } else { tpl.lines.get(i).map(|p| render(p, &vals)).unwrap_or_default() };
            if rec.text.is_empty() {
                // no text yet: write one when there is something to say
                if !wanted.is_empty()
                    && find_text(s, label.page, here).is_none()
                    && crate::ops::apply(s, label.page, |sheet| Edit::AddText { sheet, at: here, text: wanted.clone(), size: pt(rec.size) }).is_ok()
                {
                    rec.text = wanted;
                    rep.changed += 1;
                }
                continue;
            }
            // where is the text: beside the symbol, or where the symbol was before (it moved)
            let (idx, moved) = match find_text(s, label.page, here) {
                Some(k) => (k, false),
                None => match find_text(s, label.page, [old_origin[0] + pt(rec.rel[0]), old_origin[1] + pt(rec.rel[1])]) {
                    Some(k) if dx != 0.0 || dy != 0.0 => (k, true),
                    _ => {
                        rep.notes.push(format!("Beschriftung {}: die Zeile „{}“ wurde verschoben oder gelöscht und wird nicht mehr nachgeführt", label.aks, rec.text));
                        rec.text.clear();
                        continue;
                    }
                },
            };
            if moved {
                let _ = crate::ops::apply(s, label.page, |sheet| Edit::Move { sheet, ids: vec![idx], by: [dx, dy], wires: Wires::Stay });
                rep.changed += 1;
            }
            let cur = text_of(s, label.page, idx);
            let generated = cur == rec.text || (!rec.prev.is_empty() && cur == rec.prev);
            if cur == wanted && cur != rec.text {
                // already says the new value (an AKS rename rewrote it, or an undo restored it)
                rec.prev = std::mem::replace(&mut rec.text, wanted);
            } else if generated && !wanted.is_empty() && cur != wanted {
                let _ = crate::ops::set_text(s, label.page, idx, &wanted);
                rec.prev = std::mem::replace(&mut rec.text, wanted);
                rep.changed += 1;
            } else if generated && cur != rec.text {
                // the text was an older generated one (undo) and nothing newer to say: adopt it
                rec.prev = std::mem::replace(&mut rec.text, cur);
            }
        }
        label.at = [dp(origin[0]), dp(origin[1])];
    }
    rep
}

#[cfg(test)]
#[path = "label_tests.rs"]
mod tests;
