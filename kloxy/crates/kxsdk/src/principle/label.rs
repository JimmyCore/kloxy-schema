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

use crate::plant::aggregates::PlantModel;
use crate::symbols::labels::render;
use kxewf::draw::text_width;
use kxewf::library::Article;
use kxewf::session::chantext::{parse_aks, AksRule, ChanReport};
use kxewf::session::Session;
use kxmodel::edit::{Edit, Wires};
use kxmodel::Field;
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

/// Where the group stands in relation to the symbol.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Side {
    #[default]
    Right,
    Left,
    Below,
    Above,
}

impl Side {
    pub const ALL: [(Side, &'static str); 4] = [(Side::Right, "rechts"), (Side::Left, "links"), (Side::Below, "unten"), (Side::Above, "oben")];
}

/// Which lines the group has: patterns like the label templates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PrincipleTemplate {
    pub name: String,
    /// which symbols: id prefixes (`FHP`, `KTB`) or words of the symbol name (`Pumpe`); empty = all
    #[serde(default)]
    pub applies: Vec<String>,
    pub lines: Vec<String>,
    /// text size (pt)
    pub size: f64,
    #[serde(default)]
    pub side: Side,
}

impl PrincipleTemplate {
    /// Whether the template is meant for this symbol (`applies` empty: it is the general one).
    pub fn matches(&self, id: &str, name: &str) -> bool {
        let (id, name) = (id.to_lowercase(), name.to_lowercase());
        self.applies.iter().map(|a| a.trim().to_lowercase()).filter(|a| !a.is_empty()).any(|a| id.starts_with(&a) || name.contains(&a))
    }
}

pub fn starter_template() -> PrincipleTemplate {
    PrincipleTemplate {
        name: "Prinzip-Symbol".into(),
        applies: vec![],
        lines: vec!["{aks}".into(), "{aggregat.name}".into(), "{bmk} {verweis.elektro}".into(), "{artikel.bezeichnung}".into()],
        size: 10.0,
        side: Side::Right,
    }
}

/// The templates a company starts with.
pub fn starter_templates() -> Vec<PrincipleTemplate> {
    vec![starter_template()]
}

/// The template for a symbol: the first one that names it, else the general one (no `applies`),
/// else the first.
pub fn pick_template<'a>(tpls: &'a [PrincipleTemplate], id: &str, name: &str) -> Option<&'a PrincipleTemplate> {
    tpls.iter().find(|t| t.matches(id, name)).or_else(|| tpls.iter().find(|t| t.applies.iter().all(|a| a.trim().is_empty()))).or_else(|| tpls.first())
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

/// Letters and digits of an AKS level (`TF21` → "TF", 21).
fn split_level(l: &str) -> Option<(String, u64)> {
    let letters: String = l.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let digits = &l[letters.len()..];
    if letters.is_empty() || digits.is_empty() {
        return None;
    }
    Some((letters.to_ascii_uppercase(), digits.parse().ok()?))
}

/// Tag (empty if the device has none) and type of the electrical device `dev`.
fn tag_and_type(s: &Session, dev: kxmodel::PlacementId) -> (String, String) {
    let ix = s.index();
    let tag = s.tag_of(dev, page_of_sym(s, dev));
    let tag = if tag.starts_with("Sym ") { String::new() } else { tag };
    (tag, ix.text(dev, &Field::Type).unwrap_or_default().trim().to_string())
}

/// Page on which the symbol `sym` stands (0: nowhere), from the device index.
pub fn page_of_sym_pub(s: &Session, sym: kxmodel::PlacementId) -> i64 {
    page_of_sym(s, sym)
}

pub(crate) fn page_of_sym(s: &Session, sym: kxmodel::PlacementId) -> i64 {
    s.devices().placement(sym).map(|p| p.page).unwrap_or(0)
}

/// The aggregate of the plant model an AKS names: the plant is the level before the last, code and
/// number are the last (`L01.TF21` → plant `L01`, `TF`, 21).
pub fn aggregate_for<'a>(plant: &'a PlantModel, aks: &str) -> Option<&'a crate::plant::aggregates::Aggregate> {
    let parsed = parse_aks(aks, &AksRule::default())?;
    let (code, num) = parsed.levels.last().and_then(|l| split_level(l))?;
    let anl = parsed.levels.len().checked_sub(2).map(|i| parsed.levels[i].to_ascii_uppercase());
    plant
        .aggregates
        .iter()
        .find(|a| a.code.eq_ignore_ascii_case(&code) && a.num.trim().parse::<u64>().ok() == Some(num) && anl.as_ref().map(|x| a.anl.trim_matches('-').eq_ignore_ascii_case(x)).unwrap_or(true))
}

/// The article values of the patterns: name, maker and every column (`artikel.<column>`).
fn put_article(v: &mut HashMap<String, String>, a: &Article) {
    v.insert("artikel.bezeichnung".into(), a.name.clone());
    v.insert("artikel.hersteller".into(), a.maker.clone());
    for (k, val) in &a.fields {
        v.insert(format!("artikel.{}", k.trim().to_lowercase()), val.clone());
    }
}

/// The values for the patterns of a group with the AKS `aks`.
pub fn values_for(s: &Session, plant: &PlantModel, chan: &ChanReport, articles: &[Article], aks: &str) -> HashMap<String, String> {
    let mut v: HashMap<String, String> = HashMap::new();
    v.insert("aks".into(), aks.to_string());
    if let Some(a) = aggregate_for(plant, aks) {
        v.insert("aggregat".into(), a.title());
        v.insert("aggregat.code".into(), a.tag());
        v.insert("aggregat.name".into(), a.name.clone());
        // the catalog product of the aggregate: a principle symbol without an electrical device has an article as well
        if let Some(art) = a.product_id.as_deref().and_then(|pid| articles.iter().find(|x| x.group == format!("katalog:{pid}"))) {
            put_article(&mut v, art);
            v.insert("typ".into(), art.typ.clone());
        }
    }
    // where the electrical devices with this AKS stand: "→ 12.3" (sheet.column of the device)
    let mut places: Vec<String> =
        chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(aks)).filter_map(|(d, _)| s.devices().placement(*d).map(|p| p.location.clone()).filter(|l| !l.is_empty())).collect();
    places.sort();
    places.dedup();
    if !places.is_empty() {
        v.insert("verweis.elektro".into(), crate::symbols::labels::place_refs(&places));
    }
    // the electrical device that carries this AKS
    if let Some((&dev, _)) = chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(aks)).min_by_key(|(d, _)| **d) {
        let (tag, typ) = tag_and_type(s, dev);
        if !tag.is_empty() {
            v.insert("bmk".into(), tag);
        }
        if let Some(a) = articles.iter().find(|a| a.typ.trim().eq_ignore_ascii_case(&typ) && !typ.is_empty()) {
            put_article(&mut v, a);
        }
        // the article typed at the device wins over the product of the aggregate
        if !typ.is_empty() {
            v.insert("typ".into(), typ);
        }
    }
    v
}

/// The AKS addresses of the electrical devices of the project (to choose from).
pub fn device_aks(chan: &ChanReport) -> Vec<String> {
    let mut v: Vec<String> = chan.devices.values().cloned().collect();
    v.sort();
    v.dedup();
    v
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

/// Record of a native link (without lines): the symbol `sym` on `page` is a part symbol of the device `ken`.
pub fn native_marker(page: i64, sym: kxmodel::PlacementId, ken: kxmodel::DeviceId) -> PrincipleLabel {
    PrincipleLabel { page, sym, aks: String::new(), ken: Some(ken), native: true, template: String::new(), at: [0, 0], lines: vec![] }
}

/// Where the new fields of a linked principle symbol go (kind, lower left corner, font size), like the
/// text group: on the side of the template that crosses no pipe; from the top AKS (`sTx3`), tag with location after it
/// in one line ("-260B1 /260.1"), type. `fields`: kind and text of the missing fields. An existing tag
/// stays where it is: the location then comes right after it.
pub fn native_layout(s: &Session, page: i64, sym: kxmodel::PlacementId, fields: &[(&'static str, String)]) -> Vec<(&'static str, [f64; 2], f64)> {
    const KEN_SIZE: f64 = 10.0;
    const SIZE: f64 = 9.0;
    let Some((_, rect)) = symb_geometry(s, page, sym) else { return vec![] };
    let has = |k: &str| fields.iter().any(|f| f.0 == k);
    let text = |k: &str| fields.iter().find(|f| f.0 == k).map(|f| f.1.clone()).unwrap_or_default();
    // a tag that is already there
    let ken_rect = s.model(page).and_then(|m| m.texts_of(sym).find(|t| t.field == kxmodel::Field::Tag).and_then(|t| s.ewf(page)?.rect(t.id)));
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
pub fn align_native_row(s: &mut Session, page: i64, sym: kxmodel::PlacementId) -> bool {
    let Some(m) = s.model(page) else { return false };
    let find = |f: kxmodel::Field| m.texts_of(sym).find(|t| t.field == f).cloned();
    let (Some(ken), Some(lge)) = (find(kxmodel::Field::Tag), find(kxmodel::Field::Location)) else { return false };
    let (Some(kr), Some(lr)) = s.ewf(page).map(|x| (x.rect(ken.id), x.rect(lge.id))).unwrap_or_default() else { return false };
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

/// Values per AKS (upper case) for [`follow`]: for the AKS of every group and of every rename. They
/// are made beforehand because [`follow`] changes the sheet while the values read it.
pub fn collect_values(s: &Session, plant: &PlantModel, chan: &ChanReport, articles: &[Article], labels: &[PrincipleLabel], renames: &[(String, String)]) -> HashMap<String, HashMap<String, String>> {
    let mut out = HashMap::new();
    for aks in labels.iter().filter(|l| l.ken.is_none() && !l.native).map(|l| l.aks.as_str()).chain(renames.iter().map(|r| r.1.as_str())) {
        out.entry(aks.to_ascii_uppercase()).or_insert_with(|| values_for(s, plant, chan, articles, aks));
    }
    for l in labels.iter().filter(|l| !l.native) {
        if let Some(ken) = l.ken {
            out.entry(label_key(l)).or_insert_with(|| values_for_ken(s, plant, chan, articles, &l.aks, ken));
        }
    }
    out
}

/// Key of the values of a group: the AKS (upper case) or, for a link through the device, `#KEN<n>`.
pub fn label_key(l: &PrincipleLabel) -> String {
    match l.ken {
        Some(k) => format!("#KEN{k}"),
        None => l.aks.to_ascii_uppercase(),
    }
}

/// Values of a group linked through the device (`Ken`): like [`values_for`] with the AKS (if there is one), plus
/// tag, type and reference from the device itself.
pub fn values_for_ken(s: &Session, plant: &PlantModel, chan: &ChanReport, articles: &[Article], aks: &str, ken: kxmodel::DeviceId) -> HashMap<String, String> {
    let mut v = if aks.trim().is_empty() { HashMap::new() } else { values_for(s, plant, chan, articles, aks) };
    let syms = crate::principle::xrefs::syms_of_ken(s, ken);
    let Some(&dev) = syms.first() else {
        v.remove("bmk");
        v.remove("verweis.elektro");
        return v;
    };
    let (tag, typ) = tag_and_type(s, dev);
    if !tag.is_empty() {
        v.insert("bmk".into(), tag);
    }
    if !typ.is_empty() {
        if let Some(a) = articles.iter().find(|a| a.typ.trim().eq_ignore_ascii_case(&typ)) {
            put_article(&mut v, a);
        }
        v.insert("typ".into(), typ);
    }
    let devs = s.devices();
    let mut places: Vec<String> = syms.iter().filter_map(|d| devs.placement(*d).map(|p| p.location.clone())).filter(|l| !l.is_empty()).collect();
    places.sort();
    places.dedup();
    let r = crate::symbols::labels::place_refs(&places);
    if r.is_empty() {
        v.remove("verweis.elektro");
    } else {
        v.insert("verweis.elektro".into(), r);
    }
    v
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
