//! Native link: the principle symbol is a part symbol of the electrical device; where its fields go and how they line up.

use super::template::{starter_template, Side};
use super::{clear_of_pipes, symb_geometry, PrincipleLabel, GAP, LINE_H};
use crate::principle::view;
use crate::sync::SyncStore;
use kxewf::draw::text_width;
use kxmodel::edit::{Edit, NewField, Wires};
use kxmodel::Field;

/// Record of a native link (without lines): the symbol `sym` on `page` is a part symbol of the device `ken`.
pub fn native_marker(page: i64, sym: kxmodel::PlacementId, ken: kxmodel::DeviceId) -> PrincipleLabel {
    PrincipleLabel { page, sym, aks: String::new(), ken: Some(ken), native: true, template: String::new(), at: [0, 0], lines: vec![] }
}

/// Where the new fields of a linked principle symbol go (kind, lower left corner, font size), like the
/// text group: on the side of the template that crosses no pipe; from the top AKS (`sTx3`), tag with location after it
/// in one line ("-260B1 /260.1"), type. `fields`: kind and text of the missing fields. An existing tag
/// stays where it is: the location then comes right after it.
pub fn native_layout<S: SyncStore + ?Sized>(s: &S, page: i64, sym: kxmodel::PlacementId, fields: &[(&'static str, String)]) -> Vec<(&'static str, [f64; 2], f64)> {
    const KEN_SIZE: f64 = 10.0;
    const SIZE: f64 = 9.0;
    let Some((_, rect)) = symb_geometry(s, page, sym) else { return vec![] };
    let has = |k: &str| fields.iter().any(|f| f.0 == k);
    let text = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    // a tag that is already there
    let ken_rect = view::model(s, page).and_then(|m| m.texts_of(sym).find(|t| t.field == kxmodel::Field::Tag).and_then(|t| view::text_rect(s, page, t.id)));
    let mut out = Vec::new();
    let mut rows: Vec<Vec<&'static str>> = Vec::new();
    if has("sTx3") {
        rows.push(vec!["sTx3"]);
    }
    match (&ken_rect, has("sKen")) {
        (Some(r), false) => {
            if has("sLge") {
                out.push(("sLge", [r[0] + r[2] + 4.0, r[1]], SIZE));
            }
        }
        _ => {
            let row: Vec<&'static str> = ["sKen", "sLge"].into_iter().filter(|k| has(k)).collect();
            if !row.is_empty() {
                rows.push(row);
            }
        }
    }
    if has("sTyp") {
        rows.push(vec!["sTyp"]);
    }
    if rows.is_empty() {
        return out;
    }
    let tpl = clear_of_pipes(s, page, sym, &starter_template());
    let row_width = |row: &[&str]| -> f64 { row.iter().map(|k| text_width(&text(k), if *k == "sKen" { KEN_SIZE } else { SIZE }) + 4.0).sum::<f64>() };
    let width = rows.iter().map(|r| row_width(r)).fold(0.0, f64::max).ceil();
    let total = rows.len() as f64 * LINE_H;
    let (x, top) = match tpl.side {
        Side::Right => (rect[0] + rect[2] + GAP, rect[1] + rect[3] / 2.0 + total / 2.0),
        Side::Left => (rect[0] - GAP - width, rect[1] + rect[3] / 2.0 + total / 2.0),
        Side::Below => (rect[0], rect[1] - GAP + 2.0),
        Side::Above => (rect[0], rect[1] + rect[3] + GAP + total - 2.0),
    };
    for (i, row) in rows.iter().enumerate() {
        let y = top - (i as f64 + 1.0) * LINE_H + 2.0;
        let mut cx = x;
        for k in row {
            let size = if *k == "sKen" { KEN_SIZE } else { SIZE };
            out.push((*k, [cx, y], size));
            cx += text_width(&text(k), size).ceil() + 4.0;
        }
    }
    out
}

/// Tag and location of a natively linked principle symbol stand in one line ("-104B2 /104.2"). If the
/// tag changes (tagging by path turns "-B1" into "-104B2"), the location moves so that it stands right after it
/// instead of overlapping. If the location is not in the same line to the right, it stays. `true` if moved.
pub fn align_native_row<S: SyncStore + ?Sized>(s: &mut S, page: i64, sym: kxmodel::PlacementId) -> bool {
    let Some(m) = view::model(s, page) else { return false };
    let find = |f: kxmodel::Field| m.texts_of(sym).find(|t| t.field == f).cloned();
    let (Some(ken), Some(lge)) = (find(kxmodel::Field::Tag), find(kxmodel::Field::Location)) else { return false };
    let (Some(kr), Some(lr)) = (view::text_rect(s, page, ken.id), view::text_rect(s, page, lge.id)) else { return false };
    if (kr[1] - lr[1]).abs() > 1.0 || lr[0] <= kr[0] {
        return false;
    }
    let text = ken.text.replace('\n', " ");
    let want = kr[0] + text_width(text.trim(), ken.size).ceil() + 4.0;
    if (lr[0] - want).abs() < 0.5 {
        return false;
    }
    crate::ops::apply(s, page, |sheet| Edit::MoveParts { sheet, ids: vec![lge.id], by: [want - lr[0], 0.0], wires: Wires::Stay }).is_ok()
}

/// The EWF kind of a field of a linked principle symbol, as `native_layout` names it.
fn field_of_kind(kind: &str) -> Option<Field> {
    match kind {
        "sTx3" => Some(Field::Text(3)),
        "sKen" => Some(Field::Tag),
        "sLge" => Some(Field::Location),
        "sTyp" => Some(Field::Type),
        _ => None,
    }
}

/// What the four fields of the linked symbol `sym` show: AKS, tag, location of the main symbol, type.
fn shown_fields<S: SyncStore + ?Sized>(s: &S, page: i64, sym: kxmodel::PlacementId) -> Vec<(&'static str, String)> {
    let devs = s.devices();
    let Some(p) = devs.placement(sym) else { return vec![] };
    let master = p.master.and_then(|m| devs.placement(m));
    let aks = p.texts.iter().find(|t| t.0 == 3).map(|t| t.1.trim().to_string()).unwrap_or_default();
    let location = master.map(|m| m.location.trim().to_string()).filter(|l| !l.is_empty()).map(|l| format!("/{l}")).unwrap_or_default();
    vec![("sTx3", aks), ("sKen", s.tag_of(sym, page).replace('\n', "")), ("sLge", location), ("sTyp", master.map(|m| m.article.trim().to_string()).unwrap_or_default())]
}

/// Makes the principle symbol `sym` of `page` a part symbol of the main symbol `master`: it takes the device and its texts,
/// and the fields it lacks but would show are added beside it. `aks` goes into the device when that has none. Gives the
/// tag the symbol shows.
pub fn link_native<S: SyncStore + ?Sized>(s: &mut S, page: i64, sym: kxmodel::PlacementId, master: kxmodel::PlacementId, aks: Option<&str>) -> Result<String, String> {
    let (view, mpage, mview) = {
        let devs = s.devices();
        let view = view::model(s, page).and_then(|m| m.placement(sym).map(|p| p.symbol)).ok_or("Symbol nicht gefunden.")?;
        let mp = devs.placement(master).ok_or("Gerät nicht gefunden.")?;
        let mview = view::model(s, mp.page).and_then(|m| m.placement(master).map(|p| p.symbol)).ok_or("Gerät nicht gefunden.")?;
        (view, mp.page, mview)
    };
    let sheet_of = |s: &S, n: i64| s.sheet_of(n).ok_or_else(|| "Blatt nicht gefunden.".to_string());
    if let Some(a) = aks.map(str::trim).filter(|a| !a.is_empty()) {
        let has = s.devices().placement(master).is_some_and(|m| m.texts.iter().any(|t| t.0 == 3 && !t.1.trim().is_empty()));
        if !has {
            let sheet = sheet_of(s, mpage)?;
            s.apply(&Edit::SetNumberedText { sheet, device: mview, number: 3, text: a.to_string() }).map_err(|e| e.to_string())?;
        }
    }
    let sheet = sheet_of(s, page)?;
    s.apply(&Edit::LinkPrinciple { sheet, view, master }).map_err(|e| e.to_string())?;
    add_fields(s, page, sym, &["sTx3", "sKen", "sLge", "sTyp"])?;
    Ok(s.tag_of(sym, page).replace('\n', ""))
}

/// Adds the fields of `kinds` (`sTx3`, `sKen`, `sLge`, `sTyp`) the linked symbol `sym` lacks but would show something in.
pub fn add_fields<S: SyncStore + ?Sized>(s: &mut S, page: i64, sym: kxmodel::PlacementId, kinds: &[&str]) -> Result<(), String> {
    let view = view::model(s, page).and_then(|m| m.placement(sym).map(|p| p.symbol)).ok_or("Symbol nicht gefunden.")?;
    let sheet = s.sheet_of(page).ok_or("Blatt nicht gefunden.")?;
    let have: Vec<Field> = view::model(s, page).map(|m| m.texts_of(sym).map(|t| t.field.clone()).collect()).unwrap_or_default();
    let missing: Vec<(&'static str, String)> =
        shown_fields(s, page, sym).into_iter().filter(|(k, t)| kinds.contains(k) && !t.is_empty() && field_of_kind(k).is_some_and(|f| !have.contains(&f))).collect();
    let fields: Vec<NewField> = native_layout(s, page, sym, &missing).into_iter().filter_map(|(k, at, size)| Some(NewField { field: field_of_kind(k)?, at, size })).collect();
    if !fields.is_empty() {
        s.apply(&Edit::AddFields { sheet, view, fields }).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Takes the link of the principle symbol `sym` to its device away again.
pub fn unlink_native<S: SyncStore + ?Sized>(s: &mut S, page: i64, sym: kxmodel::PlacementId) -> Result<(), String> {
    let view = view::model(s, page).and_then(|m| m.placement(sym).map(|p| p.symbol)).ok_or("Symbol nicht gefunden.")?;
    let sheet = s.sheet_of(page).ok_or("Blatt nicht gefunden.")?;
    s.apply(&Edit::UnlinkPrinciple { sheet, view }).map_err(|e| e.to_string())?;
    Ok(())
}
