//! References principle diagram ↔ circuit diagram.
//!
//! * **Link:** a text group at the principle symbol ([`PrincipleLabel`]) means an electrical device through the AKS (as
//!   before) or explicitly through the device itself (`ken`, for sensors like "-B7" without AKS).
//! * **Paper:** in the principle diagram the group holds `{bmk}` and `{verweis.elektro}` ("/12.3"); at the electrical device stands
//!   its own text `{verweis.prinzip}` ("/3.4"). Both are ordinary texts in the `.ewf`: readable without the program, and
//!   other programs show and print them. Format after IEC 61082, ASCII only.
//! * **Following:** the texts at the electrical device are groups with one line ([`PrincipleLabel`] in
//!   `PlantModel::elec_refs`, key `#SYM<n>`) and follow with the same rules as the principle groups
//!   ([`crate::principle::label::follow`]): moved with the device, new value, typed by hand stays.
//! * **Click and PDF:** [`text_targets`] says where such a text points.

use crate::principle::label::{page_of_sym, symb_geometry, LineRec, PrincipleLabel, PrincipleTemplate, Side};
use crate::principle::view;
use crate::symbols::labels::place_refs;
use crate::sync::SyncStore;
use kxmodel::chantext::ChanReport;
use kxmodel::Sheet;
use std::collections::HashMap;
use std::sync::Arc;

/// Name of the template of the reference text at the electrical device.
pub const ELEC_TEMPLATE: &str = "Verweis ins Prinzip";

/// Distance to the lowest line of the device texts, and text size (pt).
const LINE_H: f64 = 11.0;
const SIZE: f64 = 9.0;
/// How exactly a text must stand where the record says (pt).
const TOL: f64 = 1.2;

/// The template of the reference text at the electrical device: one line "/3.4".
pub fn elec_template() -> PrincipleTemplate {
    PrincipleTemplate { name: ELEC_TEMPLATE.into(), applies: vec![], lines: vec!["{verweis.prinzip}".into()], size: SIZE, side: Side::Below }
}

fn dp(v: f64) -> i64 {
    (v * 10.0).round() as i64
}

fn pt(v: i64) -> f64 {
    v as f64 / 10.0
}

/// The device (tag) a representation carries itself.
pub fn ken_of_sym<S: SyncStore + ?Sized>(s: &S, sym: kxmodel::PlacementId) -> Option<kxmodel::DeviceId> {
    s.devices().placement(sym)?.device
}

/// Main symbols of the device `ken`, by id; without a main symbol all its representations.
pub fn syms_of_ken<S: SyncStore + ?Sized>(s: &S, ken: kxmodel::DeviceId) -> Vec<kxmodel::PlacementId> {
    let devs = s.devices();
    let all: Vec<&kxmodel::PlacementInfo> = devs.placements_of(ken).collect();
    let main = all.iter().any(|p| p.role == kxmodel::Role::Main);
    all.iter().filter(|p| !main || p.role == kxmodel::Role::Main).map(|p| p.id).collect()
}

/// The electrical main symbols a principle group means (never symbols on principle pages).
pub fn elec_syms_of<S: SyncStore + ?Sized>(s: &S, chan: &ChanReport, l: &PrincipleLabel) -> Vec<kxmodel::PlacementId> {
    let mut v: Vec<kxmodel::PlacementId> = match l.ken {
        // native: das Hauptsymbol, zu dem das Teilsymbol gehört (auch wenn es in EWF neu verknüpft wurde)
        _ if l.native => s.devices().placement(l.sym).and_then(|p| p.master).into_iter().collect(),
        Some(k) => syms_of_ken(s, k),
        None if !l.aks.trim().is_empty() => chan.devices.iter().filter(|(_, a)| a.eq_ignore_ascii_case(l.aks.trim())).map(|(d, _)| *d).collect(),
        None => vec![],
    };
    v.retain(|d| {
        let pg = page_of_sym(s, *d);
        pg != 0 && !s.is_principle(pg)
    });
    v.sort();
    v.dedup();
    v
}

/// A link: principle symbol (page, `Sym`) and its electrical devices.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub princ_page: i64,
    pub princ_sym: kxmodel::PlacementId,
    pub elec: Vec<kxmodel::PlacementId>,
}

/// All links of the principle groups.
pub fn links<S: SyncStore + ?Sized>(s: &S, chan: &ChanReport, labels: &[PrincipleLabel]) -> Vec<Link> {
    labels.iter().map(|l| Link { princ_page: l.page, princ_sym: l.sym, elec: elec_syms_of(s, chan, l) }).filter(|k| !k.elec.is_empty()).collect()
}

fn key_of(sym: kxmodel::PlacementId) -> String {
    format!("#SYM{sym}")
}

fn lage_of<S: SyncStore + ?Sized>(s: &S, sym: kxmodel::PlacementId) -> Option<String> {
    s.devices().placement(sym).map(|p| p.location.clone()).filter(|l| !l.is_empty())
}

/// Values of the reference texts at the electrical device: `#SYM<n>` → `verweis.prinzip` ("/3.4", several principle representations "/3.4, /5.1").
pub fn elec_values<S: SyncStore + ?Sized>(s: &S, links: &[Link]) -> HashMap<String, HashMap<String, String>> {
    let mut places: HashMap<kxmodel::PlacementId, Vec<String>> = HashMap::new();
    for k in links {
        let Some(l) = lage_of(s, k.princ_sym) else { continue };
        for d in &k.elec {
            let v = places.entry(*d).or_default();
            if !v.contains(&l) {
                v.push(l.clone());
            }
        }
    }
    places
        .into_iter()
        .map(|(d, mut v)| {
            v.sort();
            let mut m = HashMap::new();
            m.insert("verweis.prinzip".to_string(), place_refs(&v));
            (key_of(d), m)
        })
        .collect()
}

/// Where the reference text stands at the device: below the lowest line of the device texts (tag, type …), aligned with the
/// tag; without texts right below the symbol. Returns the symbol's origin, the position relative to it (0.1 pt) and the
/// font size: four fifths of the tag (height of its frame), so the reference reads well on paper.
fn place_for<S: SyncStore + ?Sized>(s: &S, page: i64, sym: kxmodel::PlacementId) -> Option<([f64; 2], [i64; 2], f64)> {
    let (origin, rect) = symb_geometry(s, page, sym)?;
    let m = view::model(s, page)?;
    let rects = view::text_rects(s, page);
    // Rahmen, ob Kennzeichen, ob rechtsbündig (`tjust 2`)
    let texts: Vec<([f64; 4], bool, bool)> = m
        .texts_of(sym)
        .filter(|t| t.field != kxmodel::Field::Pin && t.field != kxmodel::Field::Label && !t.text.trim().is_empty())
        .filter_map(|t| rects.get(&t.id).map(|r| (*r, t.field == kxmodel::Field::Tag, t.align == Some(kxmodel::Align::Right))))
        .collect();
    let size = texts.iter().find(|t| t.1).map(|t| (t.0[3] * 0.8).round().clamp(SIZE, 18.0)).unwrap_or(SIZE);
    // eine Zeile tiefer: so viel, wie die Schrift hoch ist, mindestens die gewohnte Zeilenhöhe
    let step = LINE_H.max(size + 1.0);
    let at = if texts.is_empty() {
        [rect[0] + rect[2] + 4.0, rect[1] - step]
    } else {
        // bündig mit dem Kennzeichen; steht es rechtsbündig am Symbol, endet auch der Verweis dort (gemessen an
        // einem üblichen Verweis „/100.10“), sonst ragte er ins Symbol
        let x = match texts.iter().find(|t| t.1) {
            Some((r, _, true)) => r[0] + r[2] - kxmodel::text_width("/100.10", size),
            Some((r, _, false)) => r[0],
            None => texts.iter().map(|t| t.0[0]).fold(f64::INFINITY, f64::min),
        };
        let low = texts.iter().map(|t| t.0[1]).fold(f64::INFINITY, f64::min);
        [x, low - step]
    };
    Some((origin, [dp(at[0] - origin[0]), dp(at[1] - origin[1])], size))
}

/// One record per linked electrical device (the text itself is made in [`crate::principle::label::follow`]). A device that
/// moved to another page gets a new record. Records of devices no longer linked stay:
/// their text is not deleted silently (check "Verweise"). Returns the number of new records.
pub fn sync_elec<S: SyncStore + ?Sized>(s: &S, links: &[Link], recs: &mut Vec<PrincipleLabel>) -> usize {
    let mut n = 0;
    let mut wanted: Vec<kxmodel::PlacementId> = links.iter().flat_map(|k| k.elec.iter().copied()).collect();
    wanted.sort();
    wanted.dedup();
    for d in wanted {
        let page = page_of_sym(s, d);
        if page == 0 {
            continue;
        }
        recs.retain(|r| !(r.sym == d && r.page != page));
        if recs.iter().any(|r| r.sym == d && r.page == page) {
            continue;
        }
        let Some((origin, rel, size)) = place_for(s, page, d) else { continue };
        recs.push(PrincipleLabel {
            page,
            sym: d,
            aks: key_of(d),
            ken: None,
            native: false,
            template: ELEC_TEMPLATE.into(),
            at: [dp(origin[0]), dp(origin[1])],
            lines: vec![LineRec { text: String::new(), prev: String::new(), rel, size: dp(size) }],
        });
        n += 1;
    }
    n
}

/// Is the line of a record at object `idx` (free text, lower left corner at the remembered spot)?
fn line_at<S: SyncStore + ?Sized>(s: &S, l: &PrincipleLabel, id: kxmodel::ElementId) -> bool {
    let Some(m) = view::model(s, l.page) else { return false };
    let kxmodel::What::Text(k) = m.what(id) else { return false };
    let Some(t) = m.texts.get(*k) else { return false };
    let r = t.at;
    let Some((origin, _)) = symb_geometry(s, l.page, l.sym) else { return false };
    let text = t.text.clone();
    l.lines.iter().filter(|x| !x.text.is_empty()).any(|x| {
        let p = [origin[0] + pt(x.rel[0]), origin[1] + pt(x.rel[1])];
        (r[0] - p[0]).abs() <= TOL && (r[1] - p[1]).abs() <= TOL && is_place_text(&text)
    })
}

/// A reference text: contains "/<digit>" (e.g. "/12.3" or "-B7 /12.3").
pub fn is_place_text(t: &str) -> bool {
    let b = t.as_bytes();
    b.windows(2).any(|w| w[0] == b'/' && w[1].is_ascii_digit())
}

/// Where the text `idx` on page `page` points (click, PDF link): page and `Sym` of the other side. Empty if it is not a
/// reference text of a link.
pub fn text_targets<S: SyncStore + ?Sized>(s: &S, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel], page: i64, id: kxmodel::ElementId) -> Vec<(i64, kxmodel::PlacementId)> {
    if let Some(l) = labels.iter().find(|l| l.page == page && line_at(s, l, id)) {
        return elec_syms_of(s, chan, l).into_iter().map(|d| (page_of_sym(s, d), d)).collect();
    }
    if let Some(r) = elec.iter().find(|r| r.page == page && line_at(s, r, id)) {
        return links(s, chan, labels).into_iter().filter(|k| k.elec.contains(&r.sym)).map(|k| (k.princ_page, k.princ_sym)).collect();
    }
    vec![]
}

/// A link depends on its local geometry and on the first destination of its label.
#[derive(Clone, PartialEq, Default)]
pub struct PageTargets(Vec<(PrincipleLabel, Option<(i64, kxmodel::PlacementId)>)>);

pub fn page_targets<S: SyncStore + ?Sized>(s: &S, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel]) -> std::collections::HashMap<i64, PageTargets> {
    let mut pages = std::collections::HashMap::<i64, PageTargets>::new();
    let mut reverse = std::collections::HashMap::new();
    for label in labels {
        let symbols = elec_syms_of(s, chan, label);
        let first = symbols.first().map(|&id| (page_of_sym(s, id), id));
        pages.entry(label.page).or_default().0.push((label.clone(), first));
        for id in symbols {
            reverse.entry(id).or_insert((label.page, label.sym));
        }
    }
    for label in elec {
        pages.entry(label.page).or_default().0.push((label.clone(), reverse.get(&label.sym).copied()));
    }
    pages
}

impl PageTargets {
    pub fn texts<S: SyncStore + ?Sized>(&self, s: &S, page: i64) -> Vec<(kxmodel::ElementId, (i64, kxmodel::PlacementId))> {
        if self.0.is_empty() {
            return vec![];
        }
        let Some(m) = view::model(s, page) else { return vec![] };
        m.texts
            .iter()
            .filter(|t| is_place_text(&t.text))
            .filter_map(|t| {
                let (_, target) = self.0.iter().find(|(l, _)| line_at(s, l, t.id))?;
                Some((t.id, (*target)?))
            })
            .collect()
    }
}

/// All reference texts of a page with a target (for the PDF links): object and (page, `Sym`) of the first target.
pub fn page_texts<S: SyncStore + ?Sized>(s: &S, chan: &ChanReport, labels: &[PrincipleLabel], elec: &[PrincipleLabel], page: i64) -> Vec<(kxmodel::ElementId, (i64, kxmodel::PlacementId))> {
    let Some(m) = view::model(s, page) else { return vec![] };
    let cand: Vec<kxmodel::ElementId> = m.texts.iter().filter(|t| is_place_text(&t.text)).map(|t| t.id).collect();
    let mut out = Vec::new();
    for i in cand {
        if let Some(t) = text_targets(s, chan, labels, elec, page, i).into_iter().next() {
            out.push((i, t));
        }
    }
    out
}

/// What the check "Verweise" finds.
#[derive(Clone, Debug, PartialEq)]
pub enum XrefKind {
    /// a reference text was overwritten by hand
    TypedOver,
    /// reference text at a device whose principle link no longer exists
    Orphan,
    /// the linked electrical device no longer exists
    DeviceGone,
    /// a principle symbol without a link, next to which the tag of a device stands
    Suggest,
}

impl XrefKind {
    /// The rule that finds it.
    pub fn rule(&self) -> kxmodel::norm::RuleId {
        use kxmodel::norm::RuleId;
        match self {
            XrefKind::TypedOver => RuleId::RefTypedOver,
            XrefKind::Orphan => RuleId::RefOrphan,
            XrefKind::DeviceGone => RuleId::RefDeviceGone,
            XrefKind::Suggest => RuleId::RefSuggest,
        }
    }
}

/// Korrektur eines Befunds.
#[derive(Clone, Debug, PartialEq)]
pub enum XrefFix {
    SetText {
        page: i64,
        obj: kxmodel::ElementId,
        text: String,
    },
    Delete {
        page: i64,
        obj: kxmodel::ElementId,
    },
    /// link the principle symbol (`page`, `sym`) with the device `ken`
    Link {
        page: i64,
        sym: kxmodel::PlacementId,
        ken: kxmodel::DeviceId,
    },
}

impl XrefFix {
    /// The label of the repair button.
    pub fn label(&self) -> &'static str {
        match self {
            XrefFix::SetText { .. } => "Verweis zurücksetzen",
            XrefFix::Delete { .. } => "Verweistext löschen",
            XrefFix::Link { .. } => "Verknüpfen",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct XrefFinding {
    pub kind: XrefKind,
    pub page: i64,
    pub objs: Vec<kxmodel::ElementId>,
    pub at: Option<[f64; 2]>,
    pub text: String,
    pub fix: Option<XrefFix>,
}

impl XrefFinding {
    /// The finding of the catalogue, with the label of its repair.
    pub fn finding(&self) -> kxmodel::norm::Finding {
        let f = kxmodel::norm::Finding::new(self.kind.rule(), self.page, self.objs.clone(), self.at, self.text.clone());
        match &self.fix {
            Some(x) => f.with_fix(x.label()),
            None => f,
        }
    }
}

fn text_at<S: SyncStore + ?Sized>(s: &S, page: i64, p: [f64; 2]) -> Option<kxmodel::ElementId> {
    let m = view::model(s, page)?;
    m.texts.iter().find(|t| t.placement.is_none() && (t.at[0] - p[0]).abs() <= TOL && (t.at[1] - p[1]).abs() <= TOL).map(|t| t.id)
}

/// Checks the reference texts. `pvals`: values of the principle groups ([`crate::principle::label::collect_values`]).
pub fn findings<S: SyncStore + ?Sized>(
    s: &S,
    chan: &ChanReport,
    labels: &[PrincipleLabel],
    elec: &[PrincipleLabel],
    pvals: &HashMap<String, HashMap<String, String>>,
    ptpls: &[PrincipleTemplate],
) -> Vec<XrefFinding> {
    let mut out = Vec::new();
    let lk = links(s, chan, labels);
    let evals = elec_values(s, &lk);
    let etpl = elec_template();
    // überschriebene Verweistexte (am Gerät und in der Prinzip-Gruppe), Verweise ohne Gegenstück
    let check = |l: &PrincipleLabel, tpl: &PrincipleTemplate, vals: Option<&HashMap<String, String>>, orphan: bool, out: &mut Vec<XrefFinding>| {
        let Some((origin, _)) = symb_geometry(s, l.page, l.sym) else { return };
        for (i, rec) in l.lines.iter().enumerate() {
            let pattern = tpl.lines.get(i).map(String::as_str).unwrap_or("");
            if rec.text.is_empty() || !pattern.contains("{verweis.") {
                continue;
            }
            let p = [origin[0] + pt(rec.rel[0]), origin[1] + pt(rec.rel[1])];
            let Some(obj) = text_at(s, l.page, p) else { continue };
            let cur = view::model(s, l.page).and_then(|m| m.texts.iter().find(|t| t.id == obj).map(|t| t.text.clone())).unwrap_or_default();
            let wanted = vals.map(|v| crate::symbols::labels::render(pattern, v)).unwrap_or_default();
            if orphan && is_place_text(&cur) {
                out.push(XrefFinding {
                    kind: XrefKind::Orphan,
                    page: l.page,
                    objs: vec![obj],
                    at: Some(p),
                    text: format!("Verweis „{cur}“ ohne Gegenstück im Prinzipschema"),
                    fix: Some(XrefFix::Delete { page: l.page, obj }),
                });
            } else if !wanted.is_empty() && cur != wanted && cur != rec.text && cur != rec.prev {
                out.push(XrefFinding {
                    kind: XrefKind::TypedOver,
                    page: l.page,
                    objs: vec![obj],
                    at: Some(p),
                    text: format!("Verweis von Hand geändert: „{cur}“, richtig wäre „{wanted}“"),
                    fix: Some(XrefFix::SetText { page: l.page, obj, text: wanted }),
                });
            }
        }
    };
    let linked: Vec<kxmodel::PlacementId> = lk.iter().flat_map(|k| k.elec.iter().copied()).collect();
    for r in elec {
        check(r, &etpl, evals.get(&r.aks), !linked.contains(&r.sym), &mut out);
    }
    for l in labels {
        let tpl = ptpls.iter().find(|t| t.name == l.template).or_else(|| ptpls.first());
        if let Some(tpl) = tpl {
            check(l, tpl, pvals.get(&crate::principle::label::label_key(l)), false, &mut out);
        }
        let gone = if l.native {
            s.devices().placement(l.sym).and_then(|p| p.master).and_then(|m| s.devices().placement(m).map(|_| ())).is_none()
        } else {
            l.ken.is_some_and(|k| syms_of_ken(s, k).is_empty())
        };
        {
            if gone {
                let at = symb_geometry(s, l.page, l.sym).map(|g| g.0);
                out.push(XrefFinding {
                    kind: XrefKind::DeviceGone,
                    page: l.page,
                    objs: vec![],
                    at,
                    text: "Das verknüpfte Elektro-Gerät gibt es nicht mehr (gelöscht?): neu verknüpfen oder Verknüpfung lösen".into(),
                    fix: None,
                });
            }
        }
    }
    let pages: Vec<(i64, Arc<Sheet>, bool)> = s.sheets().into_iter().filter_map(|i| Some((i.number, view::model(s, i.number)?, s.is_principle(i.number)))).collect();
    out.extend(suggestions(&s.devices(), &pages, labels));
    out
}

/// Suggestions to link: a principle symbol without a link, next to which a free text names the tag of a device that stands
/// on an electrical sheet ("B7", "-B7"). `pages`: number, model and whether the sheet is a principle diagram. It reads the
/// model only, so every store gives the same.
pub fn suggestions(devs: &kxmodel::Devices, pages: &[(i64, Arc<Sheet>, bool)], labels: &[PrincipleLabel]) -> Vec<XrefFinding> {
    let principle = |page: i64| pages.iter().any(|(n, _, p)| *n == page && *p);
    let mut tags: HashMap<String, Vec<kxmodel::DeviceId>> = HashMap::new();
    for k in devs.devices() {
        let txt = k.tag.to_ascii_uppercase();
        if txt.is_empty() {
            continue;
        }
        let all: Vec<&kxmodel::PlacementInfo> = devs.placements_of(k.id).collect();
        let main = all.iter().any(|p| p.role == kxmodel::Role::Main);
        if all.iter().filter(|p| !main || p.role == kxmodel::Role::Main).any(|p| !principle(p.page)) {
            tags.entry(txt).or_default().push(k.id);
        }
    }
    let mut out = Vec::new();
    for (page, m, _) in pages.iter().filter(|(_, _, p)| *p) {
        for d in &m.devices {
            let Some(sym) = d.placement else { continue };
            if labels.iter().any(|l| l.page == *page && l.sym == sym) || devs.placement(sym).is_some_and(|p| p.master.is_some()) {
                continue;
            }
            let c = m.extent(d.symbol).map(|r| [(r[0] + r[2]) / 2.0, (r[1] + r[3]) / 2.0]).unwrap_or(d.at);
            let near = m.texts.iter().filter_map(|t| {
                let tc = [t.at[0] + kxmodel::fitted_width(&t.text, t.size) / 2.0, t.at[1] + t.size / 2.0];
                let dist = ((tc[0] - c[0]).powi(2) + (tc[1] - c[1]).powi(2)).sqrt();
                (dist <= 80.0).then(|| (dist, t.text.clone()))
            });
            let best = near
                .filter_map(|(dist, txt)| {
                    let key = txt.trim().trim_start_matches('-').to_ascii_uppercase();
                    let kens = tags.get(&key)?;
                    (kens.len() == 1).then(|| (dist, txt.trim().to_string(), kens[0]))
                })
                .min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, txt, ken)) = best {
                out.push(XrefFinding {
                    kind: XrefKind::Suggest,
                    page: *page,
                    objs: vec![],
                    at: Some(d.at),
                    text: format!("Prinzip-Symbol mit „{txt}“ daneben: wahrscheinlich das Gerät {txt} im Stromlaufplan, verknüpfen?"),
                    fix: Some(XrefFix::Link { page: *page, sym, ken }),
                });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_text_is_found_only_with_a_digit_after_the_slash() {
        assert!(is_place_text("/12.3"));
        assert!(is_place_text("-B7 /12.3"));
        assert!(!is_place_text("L01/TF"));
        assert!(!is_place_text("24 V AC"));
    }
}
