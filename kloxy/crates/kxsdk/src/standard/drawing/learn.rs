//! Deriving a standard from existing schematics.

use super::config::{texts_by_kind, Standard, TEXT_KINDS};
use kxewf::doc::Doc;
use kxewf::session::nets::is_wire;
use kxewf::session::Session;
use kxewf::style::Attr;
use std::collections::BTreeMap;

/// Takes the values that occur most often in a (good) schematic: text sizes,
/// fonts and bold per text kind, line width of the wires. The switches of the rules stay.
pub fn learn(base: &Standard, s: &Session) -> Standard {
    let mut out = learn_pages(base, s, None);
    // sheet layout: at which height rails, protection, terminals, cables and field devices sit (from two circuit sheets)
    let docs: Vec<&Doc> = s.page_list().iter().filter_map(|(n, _)| s.doc(*n)).collect();
    let layout = crate::standard::sheet_layout::learn_docs(&docs, None, 200);
    if layout.sheets >= 2 {
        out.bands = layout.bands();
        out.layout = Some(layout);
    }
    out
}

/// Like [`learn`], but only text styles and line width, and only from the pages `pages` (`None`: all loaded). For
/// "do it as on page 130": the model is a page, not the whole schematic.
pub fn learn_pages(base: &Standard, s: &Session, pages: Option<&[i64]>) -> Standard {
    let mut out = base.clone();
    let mut texts: BTreeMap<String, BTreeMap<(i64, String, bool), usize>> = BTreeMap::new();
    let mut wires: BTreeMap<i64, usize> = BTreeMap::new();
    for (n, _) in s.page_list() {
        if pages.is_some_and(|p| !p.contains(&n)) {
            continue;
        }
        let (Some(doc), Some(m)) = (s.doc(n), s.model(n)) else { continue };
        let principle = s.is_principle_sheet(n);
        for (t, kind) in texts_by_kind(&m) {
            let Some(o) = doc.obj(t.id) else { continue };
            if !o.is_locked() && TEXT_KINDS.iter().any(|k| k.0 == kind) && !t.text.trim().is_empty() {
                let key = ((o.style.tsize() * 100.0).round() as i64, o.style.get(Attr::Tfont).unwrap_or("").trim().to_string(), o.style.tface() & 1 == 1);
                *texts.entry(kind).or_default().entry(key).or_default() += 1;
            }
        }
        for o in doc.objects.iter().filter(|o| !o.is_locked() && !principle && is_wire(o)) {
            *wires.entry((o.style.lsize() * 100.0).round() as i64).or_default() += 1;
        }
    }
    for t in out.texts.iter_mut() {
        if let Some(((sz, font, bold), _)) = texts.get(&t.kind).and_then(|m| m.iter().max_by(|a, b| a.1.cmp(b.1))) {
            t.size = Some(*sz as f64 / 100.0);
            t.font = if font.is_empty() { None } else { Some(font.clone()) };
            t.bold = Some(*bold);
        }
    }
    if let Some((w, _)) = wires.iter().max_by(|a, b| a.1.cmp(b.1)) {
        out.wire_width = (*w as f64 / 100.0).max(1.0);
    }
    out
}
