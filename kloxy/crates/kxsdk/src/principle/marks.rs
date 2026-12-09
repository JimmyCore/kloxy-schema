//! Data point marks at a principle symbol (plan E4): one small oval with the code (`B01`, `S01`,
//! `X01` …) for every target data point of the aggregate, in a row below the symbol.
//!
//! The marks come from the plant model (the data points of the aggregate type for the parameters of
//! the aggregate), are kept up to date and can be shown and hidden. Like the text group
//! (`princlabel`) they are ordinary objects on the sheet; the plant model only remembers where they
//! belong: the symbol, the AKS and the codes. The position of a mark is a function of the symbol's
//! frame and the index of the code, so nothing has to be stored per mark:
//!
//! * the symbol moved: the marks move with it;
//! * the codes changed (a parameter of the aggregate, a new data point in the catalog): the marks
//!   are made again, in order;
//! * a mark that was moved away or deleted by hand: the group is not followed any more (a note).

use crate::plant::aggregates::PlantModel;
use crate::principle::label::{aggregate_for, symb_geometry};
use kxcatalog::Catalog;
use kxewf::draw::text_width;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Figure, Fill, Stroke, Wires};
use serde::{Deserialize, Serialize};

/// Size of a mark (pt) and the gap between two.
const W: f64 = 26.0;
const H: f64 = 13.0;
const GAP: f64 = 3.0;
const SIZE: f64 = 6.5;
/// marks per row
const PER_ROW: usize = 4;
/// Two positions are the same when they are this close (pt).
const TOL: f64 = 1.2;

/// The marks of one symbol.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpMarks {
    pub page: i64,
    /// symbol number
    pub sym: kxmodel::PlacementId,
    pub aks: String,
    /// where the symbol was when the marks were made (to see that it moved), in 1/100 pt
    pub at: [i64; 2],
    /// the codes shown, in order
    pub codes: Vec<String>,
    /// the frame of the symbol the marks were made for, relative to its insertion point, in 1/100 pt
    /// (zero in old records: the frame as it is now). A turned symbol has another frame: the marks
    /// are made again around it.
    #[serde(default)]
    pub frame: [i64; 4],
}

/// The frame relative to the insertion point, in 1/100 pt.
fn rel_frame(origin: [f64; 2], rect: [f64; 4]) -> [i64; 4] {
    [dp(rect[0] - origin[0]), dp(rect[1] - origin[1]), dp(rect[2]), dp(rect[3])]
}

/// The frame of marks made earlier, at the insertion point `origin`: the stored one, else `now`.
fn stored_frame(m: &DpMarks, origin: [f64; 2], now: [f64; 4]) -> [f64; 4] {
    if m.frame == [0; 4] {
        return now;
    }
    [origin[0] + pt(m.frame[0]), origin[1] + pt(m.frame[1]), pt(m.frame[2]), pt(m.frame[3])]
}

fn pt(v: i64) -> f64 {
    v as f64 / 100.0
}

fn dp(v: f64) -> i64 {
    (v * 100.0).round() as i64
}

/// Bottom left corner of mark `i` for a symbol frame `[x y w h]`.
fn slot(rect: [f64; 4], i: usize) -> [f64; 2] {
    let (col, row) = ((i % PER_ROW) as f64, (i / PER_ROW) as f64);
    [rect[0] + col * (W + GAP), rect[1] - 4.0 - H - row * (H + GAP)]
}

/// The target data points of the aggregate with this AKS: code and name, in catalog order. Empty if
/// there is no aggregate, no catalog type or the type has no data points.
pub fn wanted(plant: &PlantModel, cat: &Catalog, aks: &str) -> Vec<(String, String)> {
    let Some(a) = aggregate_for(plant, aks) else { return vec![] };
    let Some(t) = cat.aggregate_type(&a.type_id) else { return vec![] };
    t.expected_points(&a.params).into_iter().map(|p| (p.code, p.template.text.clone())).collect()
}

fn near(a: f64, b: f64) -> bool {
    (a - b).abs() <= TOL
}

fn find_oval(s: &Session, page: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
    let m = s.model(page)?;
    let fits = |b: [f64; 4]| near(b[0], p[0]) && near(b[1], p[1]) && near(b[2] - b[0], W) && near(b[3] - b[1], H);
    m.shapes.iter().find(|x| x.kind == kxmodel::ShapeKind::Oval && x.bbox.is_some_and(fits)).map(|x| x.id)
}

fn find_text(s: &Session, page: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
    let m = s.model(page)?;
    m.texts.iter().find(|t| near(t.at[0], p[0]) && near(t.at[1], p[1])).map(|t| t.id)
}

/// Where the text of the mark at `slot` stands: centred in the oval.
fn text_at(code: &str, at: [f64; 2]) -> [f64; 2] {
    [at[0] + ((W - text_width(code, SIZE)) / 2.0).max(0.0), at[1] + (H - SIZE) / 2.0 - 0.5]
}

fn draw(s: &mut Session, page: i64, rect: [f64; 4], codes: &[String]) -> Result<(), String> {
    for (i, code) in codes.iter().enumerate() {
        let at = slot(rect, i);
        let figure = Figure::Oval { a: at, b: [at[0] + W, at[1] + H] };
        crate::ops::apply(s, page, |sheet| Edit::AddShape { sheet, figure, stroke: Stroke { width: 0.5, ..Stroke::default() }, fill: Fill::None })?;
        crate::ops::apply(s, page, |sheet| Edit::AddText { sheet, at: text_at(code, at), text: code.clone(), size: SIZE })?;
    }
    Ok(())
}

/// Shows the marks below the symbol `sym` of `page`.
pub fn create(s: &mut Session, page: i64, sym: kxmodel::PlacementId, aks: &str, points: &[(String, String)]) -> Result<DpMarks, String> {
    let (origin, rect) = symb_geometry(s, page, sym).ok_or_else(|| "Das Symbol steht nicht auf diesem Blatt.".to_string())?;
    if points.is_empty() {
        return Err("Zu dieser AKS gibt es keine Soll-Datenpunkte (Aggregat mit Katalogtyp nötig).".into());
    }
    let codes: Vec<String> = points.iter().map(|p| p.0.clone()).collect();
    draw(s, page, rect, &codes)?;
    Ok(DpMarks { page, sym, aks: aks.trim().to_string(), at: [dp(origin[0]), dp(origin[1])], codes, frame: rel_frame(origin, rect) })
}

/// The object indices of the marks (oval and text) at the symbol's frame `rect`; `None` if one is missing.
fn objects_at(s: &Session, page: i64, rect: [f64; 4], codes: &[String]) -> Option<Vec<kxmodel::ElementId>> {
    let mut out = Vec::new();
    for (i, code) in codes.iter().enumerate() {
        let at = slot(rect, i);
        out.push(find_oval(s, page, at)?);
        out.push(find_text(s, page, text_at(code, at))?);
    }
    Some(out)
}

/// Hides the marks. Returns how many objects were removed.
pub fn remove(s: &mut Session, marks: &DpMarks) -> usize {
    let Some((origin, rect)) = symb_geometry(s, marks.page, marks.sym) else { return 0 };
    let old = [pt(marks.at[0]), pt(marks.at[1])];
    let (here, there) = (stored_frame(marks, origin, rect), stored_frame(marks, old, rect));
    let idx = objects_at(s, marks.page, here, &marks.codes).or_else(|| objects_at(s, marks.page, there, &marks.codes)).unwrap_or_default();
    let n = idx.len();
    let _ = crate::ops::apply(s, marks.page, |sheet| Edit::Delete { sheet, ids: idx });
    n
}

/// What [`follow`] did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FollowReport {
    /// groups moved or made again
    pub changed: usize,
    pub notes: Vec<String>,
}

/// Puts the marks in order after an edit. `wanted` gives the codes per AKS (upper case) from the
/// model. A group whose symbol is gone is dropped from `marks` (its objects are the person's to delete).
pub fn follow(s: &mut Session, marks: &mut Vec<DpMarks>, wanted: &std::collections::HashMap<String, Vec<(String, String)>>) -> FollowReport {
    let mut rep = FollowReport::default();
    let mut keep = Vec::new();
    for mut m in marks.drain(..) {
        let Some((origin, rect)) = symb_geometry(s, m.page, m.sym) else {
            rep.notes.push(format!("Datenpunkte {}: das Symbol fehlt auf Blatt {}", m.aks, m.page));
            continue;
        };
        let old = [pt(m.at[0]), pt(m.at[1])];
        let (dx, dy) = (origin[0] - old[0], origin[1] - old[1]);
        let moved = dx.abs() > 0.001 || dy.abs() > 0.001;
        // where the marks are: at the symbol, or where the symbol was before it moved; they were made
        // for the frame stored with them
        let here = objects_at(s, m.page, stored_frame(&m, origin, rect), &m.codes);
        let there = if moved { objects_at(s, m.page, stored_frame(&m, old, rect), &m.codes) } else { None };
        let turned = m.frame != [0; 4] && m.frame.iter().zip(rel_frame(origin, rect)).any(|(a, b)| (a - b).abs() > 5);
        // no data points known (no aggregate, no catalog): keep what is shown, never erase it
        let now: Vec<String> = wanted.get(&m.aks.to_ascii_uppercase()).filter(|v| !v.is_empty()).map(|v| v.iter().map(|p| p.0.clone()).collect()).unwrap_or_else(|| m.codes.clone());
        let (found, at_old) = match (here, there) {
            (Some(h), _) => (h, false),
            (None, Some(t)) => (t, true),
            (None, None) => {
                rep.notes.push(format!("Datenpunkte {}: ein Kreis wurde verschoben oder gelöscht, sie werden nicht mehr nachgeführt", m.aks));
                continue;
            }
        };
        if now != m.codes || turned {
            // other codes, or the symbol was turned: make the group again around the frame it has now
            let _ = crate::ops::apply(s, m.page, |sheet| Edit::Delete { sheet, ids: found });
            if draw(s, m.page, rect, &now).is_ok() {
                m.codes = now;
                m.at = [dp(origin[0]), dp(origin[1])];
                m.frame = rel_frame(origin, rect);
                rep.changed += 1;
            }
        } else if at_old {
            let _ = crate::ops::apply(s, m.page, |sheet| Edit::Move { sheet, ids: found, by: [dx, dy], wires: Wires::Stay });
            m.at = [dp(origin[0]), dp(origin[1])];
            rep.changed += 1;
        }
        keep.push(m);
    }
    *marks = keep;
    rep
}

#[cfg(test)]
#[path = "marks_tests.rs"]
mod tests;
