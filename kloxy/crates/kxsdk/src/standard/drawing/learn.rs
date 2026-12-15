//! Deriving a standard from existing schematics.

use super::config::{texts_by_kind, Standard, TEXT_KINDS};
use kxmodel::Sheet;
use std::collections::BTreeMap;

/// [`learn`] over the models of the sheets (with whether each is a principle diagram), from either store.
pub fn learn_models(base: &Standard, sheets: &[(std::sync::Arc<Sheet>, bool)]) -> Standard {
    let mut out = learn_sheets(base, sheets);
    // sheet layout: at which height rails, protection, terminals, cables and field devices sit (from two circuit sheets)
    let models: Vec<&Sheet> = sheets.iter().map(|(m, _)| &**m).collect();
    let layout = crate::standard::sheet_layout::learn_sheets(&models, None, 200);
    if layout.sheets >= 2 {
        out.bands = layout.bands();
        out.layout = Some(layout);
    }
    out
}

/// The text styles and the line width the sheets have most often (a principle diagram has no wires): the rules of
/// `base` with these values.
pub fn learn_sheets(base: &Standard, sheets: &[(std::sync::Arc<Sheet>, bool)]) -> Standard {
    let mut out = base.clone();
    let mut texts: BTreeMap<String, BTreeMap<(i64, String, bool), usize>> = BTreeMap::new();
    let mut wires: BTreeMap<i64, usize> = BTreeMap::new();
    for (m, principle) in sheets {
        for (t, kind) in texts_by_kind(m) {
            if !m.is_form(t.id) && TEXT_KINDS.iter().any(|k| k.0 == kind) && !t.text.trim().is_empty() {
                let key = ((t.size * 100.0).round() as i64, t.font.trim().to_string(), t.bold);
                *texts.entry(kind).or_default().entry(key).or_default() += 1;
            }
        }
        for w in m.wires.iter().filter(|w| !*principle && !m.is_form(w.id)) {
            *wires.entry((w.width * 100.0).round() as i64).or_default() += 1;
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
