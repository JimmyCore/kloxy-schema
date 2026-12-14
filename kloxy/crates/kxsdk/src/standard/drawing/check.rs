//! Checking pages and the project against the standard.

use super::config::{text_kind_name, texts_by_kind, Standard, TEXT_KINDS};
use super::findings::{StdFinding, StdFix, StdRule};
use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::session::designation::DesignationIssue;
use kxewf::session::Session;
use kxmodel::edit::{Look, Looks, Schematic};
use kxmodel::{Class, Devices, ElementId, Field, Placement, Sheet};
use std::collections::BTreeMap;

fn num(v: f64) -> String {
    kxewf::num::fmt_num(v)
}

/// Tag of a device, if it has one.
fn tag_text(d: &Placement) -> Option<String> {
    d.text(&Field::Tag).map(|t| t.text.trim().to_string()).filter(|t| !t.is_empty())
}

/// Reference point of a device: the first pin.
pub(super) fn ref_point(d: &Placement) -> Option<[f64; 2]> {
    d.pins.first().map(|p| p.at)
}

/// How the sheet shows the tag of placement `sym`, in one line; `Sym n` when it shows none.
fn tag_on_sheet(m: &Sheet, sym: kxmodel::PlacementId) -> String {
    m.devices.iter().find(|d| d.placement == Some(sym)).and_then(tag_text).map(|t| t.replace('\n', "")).unwrap_or_else(|| format!("Sym {}", sym.as_i64()))
}

/// The middle of the box of an element.
fn middle(b: [f64; 4]) -> [f64; 2] {
    [(b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0]
}

/// Checks sheet `m` against the standard (without tagging, which applies to the project). `strip_of` gives the strip
/// (device) of a terminal (representation), `outline` the box of an element for the place of a finding.
pub fn check_page(std: &Standard, page: i64, m: &Sheet, outline: &dyn Fn(ElementId) -> Option<[f64; 4]>, strip_of: &dyn Fn(kxmodel::PlacementId) -> Option<kxmodel::DeviceId>) -> Vec<StdFinding> {
    let mut out = Vec::new();
    // ---- texts, grouped per text kind
    if std.check_texts {
        type TextGroup = (Vec<ElementId>, Vec<(ElementId, Look)>, BTreeMap<String, usize>);
        let mut by_kind: BTreeMap<&str, TextGroup> = BTreeMap::new();
        for (t, kind) in texts_by_kind(m) {
            let i = t.id;
            let Some(want) = std.text(kind.as_str()) else { continue };
            if m.is_form(i) || t.text.trim().is_empty() {
                continue;
            }
            let k = TEXT_KINDS.iter().find(|t| t.0 == kind).map(|t| t.0).unwrap_or("");
            let e = by_kind.entry(k).or_default();
            let mut bad = Vec::new();
            if let Some(sz) = want.size {
                if (t.size - sz).abs() > 0.01 {
                    bad.push((i, Look::TextSize(sz)));
                    *e.2.entry(format!("{} pt statt {} pt", num(t.size), num(sz))).or_default() += 1;
                }
            }
            if let Some(f) = want.font.as_ref().filter(|f| !f.trim().is_empty()) {
                let cur = t.font.trim();
                if !cur.eq_ignore_ascii_case(f.trim()) {
                    bad.push((i, Look::Font(f.trim().to_string())));
                    *e.2.entry(format!("Schrift {} statt {}", if cur.is_empty() { "Standard" } else { cur }, f.trim())).or_default() += 1;
                }
            }
            if let Some(b) = want.bold {
                if t.bold != b {
                    bad.push((i, Look::Bold(b)));
                    *e.2.entry(if b { "nicht fett".to_string() } else { "fett".to_string() }).or_default() += 1;
                }
            }
            if !bad.is_empty() {
                e.0.push(i);
                e.1.extend(bad);
            }
        }
        for (kind, (objs, changes, why)) in by_kind.into_iter().filter(|e| !e.1 .0.is_empty()) {
            let mut why: Vec<(String, usize)> = why.into_iter().collect();
            why.sort_by(|a, b| b.1.cmp(&a.1));
            let detail = why.iter().take(2).map(|w| w.0.clone()).collect::<Vec<_>>().join(", ");
            let n = objs.len();
            let at = outline(objs[0]).map(middle);
            out.push(StdFinding { rule: StdRule::Text, page, objs, at, text: format!("{n} × {}: {detail}", text_kind_name(kind)), fix: Some(StdFix::Styles { page, changes }) });
        }
    }
    // ---- wires
    if std.check_wires && std.wire_width >= 0.99 {
        let mut objs = Vec::new();
        let mut seen: BTreeMap<String, usize> = BTreeMap::new();
        for w in m.wires.iter().filter(|w| (w.width - std.wire_width).abs() > 0.01) {
            objs.push(w.id);
            *seen.entry(num(w.width)).or_default() += 1;
        }
        if !objs.is_empty() {
            let at = outline(objs[0]).map(middle);
            let widths = seen.keys().map(|w| format!("{w} pt")).collect::<Vec<_>>().join(", ");
            let changes = objs.iter().map(|i| (*i, Look::LineWidth(std.wire_width))).collect();
            out.push(StdFinding {
                rule: StdRule::Wire,
                page,
                text: format!("{} Leitungen in {widths} statt {} pt", objs.len(), num(std.wire_width)),
                objs,
                at,
                fix: Some(StdFix::Styles { page, changes }),
            });
        }
    }
    let zero = m.header.zero;
    // ---- grid
    if std.check_grid && std.grid > 0.0 {
        let g = std.grid;
        let snap = |v: f64, z: f64| z + ((v - z) / g).round() * g;
        let mut moves = Vec::new();
        let mut objs = Vec::new();
        let mut moved: Vec<&Placement> = Vec::new();
        for dev in &m.devices {
            // terminals are aligned by the terminal check, references sit at the edge
            if dev.class == Class::Terminal || dev.class.is_reference() || m.is_form(dev.symbol) {
                continue;
            }
            let Some(p) = ref_point(dev) else { continue };
            let d = [snap(p[0], zero[0]) - p[0], snap(p[1], zero[1]) - p[1]];
            if d[0].abs() > 0.05 || d[1].abs() > 0.05 {
                moves.push((dev.id, d));
                objs.push(dev.symbol);
                moved.push(dev);
            }
        }
        if !moves.is_empty() {
            let at = ref_point(moved[0]);
            let names: Vec<String> = moved.iter().take(4).filter_map(|d| tag_text(d)).collect();
            let more = if moves.len() > names.len() && !names.is_empty() { " …" } else { "" };
            let list = if names.is_empty() { String::new() } else { format!(" ({}{more})", names.join(", ")) };
            out.push(StdFinding { rule: StdRule::Grid, page, text: format!("{} Geräte nicht im {}-pt-Raster{list}", moves.len(), num(g)), objs, at, fix: Some(StdFix::Moves { page, moves }) });
        }
    }
    // ---- terminals of a strip on one line
    if std.check_terminals {
        // strip (device; without a device each terminal on its own) → terminals: (group start, symbol, reference point); first
        // representation per strip for the name
        type Strip = Result<kxmodel::DeviceId, ElementId>;
        let mut strips: BTreeMap<Strip, Vec<(ElementId, ElementId, [f64; 2])>> = BTreeMap::new();
        let mut strip_sym: BTreeMap<Strip, kxmodel::PlacementId> = BTreeMap::new();
        for d in m.of_class(Class::Terminal) {
            let si = d.symbol;
            if m.is_form(si) {
                continue;
            }
            let strip = d.placement.and_then(strip_of).ok_or(d.id);
            if let Some(sym) = d.placement {
                strip_sym.entry(strip).or_insert(sym);
            }
            if let Some(p) = ref_point(d) {
                strips.entry(strip).or_default().push((d.id, si, p));
            }
        }
        for (strip, list) in strips.into_iter().filter(|s| s.1.len() >= 3) {
            // line = most frequent height (to 0.1 pt)
            let mut counts: BTreeMap<i64, usize> = BTreeMap::new();
            for t in &list {
                *counts.entry((t.2[1] * 10.0).round() as i64).or_default() += 1;
            }
            let (line_k, n_line) = counts.iter().max_by(|a, b| a.1.cmp(b.1).then(b.0.cmp(a.0))).map(|(k, n)| (*k, *n)).unwrap_or((0, 0));
            if n_line < 2 {
                continue;
            }
            let line = line_k as f64 / 10.0;
            let off: Vec<&(ElementId, ElementId, [f64; 2])> = list.iter().filter(|t| (t.2[1] - line).abs() > 0.05 && (t.2[1] - line).abs() <= std.terminal_tolerance).collect();
            if off.is_empty() {
                continue;
            }
            let tag = strip_sym.get(&strip).map(|p| tag_on_sheet(m, *p)).unwrap_or_default();
            out.push(StdFinding {
                rule: StdRule::Terminal,
                page,
                text: format!("Klemmenleiste {tag}: {} Klemmen neben der Linie (y {} von {} Klemmen)", off.len(), num(line - zero[1]), list.len()),
                objs: off.iter().map(|t| t.1).collect(),
                at: Some(off[0].2),
                fix: Some(StdFix::Moves { page, moves: off.iter().map(|t| (t.0, [0.0, line - t.2[1]])).collect() }),
            });
        }
    }
    // ---- field feeders: cables below the terminal line
    if std.check_bands {
        for f in crate::wiring::feeder::check_bands(m, &std.bands) {
            out.push(StdFinding { rule: StdRule::Band, page, objs: f.objs, at: Some(f.at), text: f.text, fix: Some(StdFix::Moves { page, moves: f.moves }) });
        }
    }
    out
}

/// Checks all loaded pages and the tagging of the project (without symbol style, see
/// [`check_with`]).
pub fn check(std: &Standard, s: &Session) -> Vec<StdFinding> {
    check_with(std, s, &|_| None)
}

/// Symbol style findings of a page: swappable devices as one finding with a fix, the others
/// per reason without a fix.
pub fn symbol_findings(std: &Standard, page: i64, doc: &Doc, find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<StdFinding> {
    let hits = crate::symbols::style::scan_page(doc, page, &std.symbol_map, find);
    let mut out = Vec::new();
    let ok: Vec<&crate::symbols::style::Hit> = hits.iter().filter(|h| h.skip.is_none()).collect();
    if !ok.is_empty() {
        let mut pairs: BTreeMap<(String, String), usize> = BTreeMap::new();
        for h in &ok {
            *pairs.entry((h.from.clone(), h.to.clone())).or_default() += 1;
        }
        let list = pairs.iter().map(|((a, b), n)| format!("{a} → {b}{}", if *n > 1 { format!(" ({n})") } else { String::new() })).collect::<Vec<_>>().join(", ");
        out.push(StdFinding {
            rule: StdRule::Symbol,
            page,
            objs: ok.iter().map(|h| h.obj).collect(),
            at: Some(ok[0].at),
            text: format!("{} Symbole im alten Stil: {list}", ok.len()),
            fix: Some(StdFix::SymbolStyle { page, map: std.symbol_map.clone() }),
        });
    }
    for h in hits.iter().filter(|h| h.skip.is_some()) {
        let who = if h.tag.is_empty() { h.from.clone() } else { h.tag.clone() };
        out.push(StdFinding {
            rule: StdRule::Symbol,
            page,
            objs: vec![h.obj],
            at: Some(h.at),
            text: format!("{who}: {} → {} nicht tauschbar, {}", h.from, h.to, h.skip.as_ref().map(|s| s.text()).unwrap_or_default()),
            fix: None,
        });
    }
    out
}

/// A sheet as the standard check reads it.
pub struct PageInput<'a> {
    pub page: i64,
    pub sheet: &'a Sheet,
    /// the box of an element, for the place of a finding
    pub outline: Box<dyn Fn(ElementId) -> Option<[f64; 4]> + 'a>,
    /// a principle diagram: its pipes are no wires, the wire width does not apply
    pub principle: bool,
}

/// Checks the sheets of a project against the standard, and the tagging by `issues` (the tags that differ from the
/// profile; none without a project). `extra` adds findings of one sheet that need more than the model (symbol style).
pub fn check_pages(std: &Standard, pages: &[PageInput], devices: &Devices, issues: &[DesignationIssue], extra: &dyn Fn(i64) -> Vec<StdFinding>) -> Vec<StdFinding> {
    let mut out = Vec::new();
    let strip_of = |sym: kxmodel::PlacementId| devices.placement(sym).and_then(|p| p.device);
    for p in pages {
        let page_std;
        let std_here = if std.check_wires && p.principle {
            page_std = Standard { check_wires: false, ..std.clone() };
            &page_std
        } else {
            std
        };
        out.extend(check_page(std_here, p.page, p.sheet, &p.outline, &strip_of));
        out.extend(extra(p.page));
    }
    if std.check_tags {
        let prof = std.profile();
        for issue in issues {
            out.push(StdFinding {
                rule: StdRule::Tag,
                page: issue.page,
                objs: Vec::new(),
                at: None,
                text: format!("{} sollte nach {} mit {} beginnen", issue.tag, prof.name(), issue.expected),
                fix: Some(StdFix::TagProfile(prof.id().to_string())),
            });
        }
    }
    out
}

/// Checks every sheet of a store against the standard and the tagging of its project, by the model of the sheets and
/// how the store draws them. `extra` adds findings of one sheet that need more than the model (symbol style).
pub fn check_schematic<S: Schematic + Looks + ?Sized>(std: &Standard, s: &mut S, extra: &dyn Fn(i64) -> Vec<StdFinding>) -> Vec<StdFinding> {
    let nums: Vec<i64> = s.sheets().into_iter().map(|i| i.number).collect();
    let mut read = Vec::new();
    for n in nums {
        let Some(id) = s.open_sheet(n) else { continue };
        let Some(m) = s.sheet(id) else { continue };
        read.push((n, m, s.appearances(id), s.is_principle(n)));
    }
    let pages: Vec<PageInput> = read
        .iter()
        .map(|(n, m, looks, principle)| PageInput { page: *n, sheet: m, outline: Box::new(|id| looks.get(&id).and_then(|a| a.outline).or_else(|| m.extent(id))), principle: *principle })
        .collect();
    let devices = s.devices();
    let issues = if std.check_tags { kxewf::session::designation::check_register(&devices, std.profile()) } else { vec![] };
    check_pages(std, &pages, &devices, &issues, extra)
}

/// Like [`check`], with symbol style: `find` gives a symbol for its id (from the libraries).
pub fn check_with(std: &Standard, s: &Session, find: &dyn Fn(&str) -> Option<SymbolFile>) -> Vec<StdFinding> {
    let sheets: Vec<(i64, std::sync::Arc<Sheet>)> = s.page_list().into_iter().filter_map(|(n, _)| s.doc(n).and(s.model(n)).map(|m| (n, m))).collect();
    let pages: Vec<PageInput> =
        sheets.iter().map(|(n, m)| PageInput { page: *n, sheet: m, outline: Box::new(|id| s.doc(*n).and_then(|d| d.obj(id)).and_then(|o| o.bbox())), principle: s.is_principle_sheet(*n) }).collect();
    let issues = if std.check_tags && s.project().is_some() { s.check_designations(std.profile()) } else { vec![] };
    let symbols = |n: i64| match s.doc(n) {
        Some(doc) if std.check_symbols && s.project().is_some() => symbol_findings(std, n, doc, find),
        _ => vec![],
    };
    check_pages(std, &pages, &s.devices(), &issues, &symbols)
}
