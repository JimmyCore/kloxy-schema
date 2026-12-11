//! The texts of every placement of a project, and the first symbol of every placement: what the channel report and the
//! labels read, the same from any store.

use crate::{ElementId, Field, PlacementId, Sheet};
use std::collections::HashMap;

/// A text at a placement (tag, description, type, texts 1 to 4, note …).
#[derive(Clone, Debug, PartialEq)]
pub struct SymText {
    pub page: i64,
    pub obj: ElementId,
    pub field: Field,
    pub text: String,
}

/// Symbols and texts of a whole project by placement, from the sheets in project order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SymTexts {
    /// the first symbol of a placement: (sheet, element, insertion point)
    pub symb: HashMap<PlacementId, (i64, ElementId, Option<[f64; 2]>)>,
    /// all texts of a placement in sheet and drawing order
    pub texts: HashMap<PlacementId, Vec<SymText>>,
}

impl SymTexts {
    /// The texts of a placement.
    pub fn of(&self, p: PlacementId) -> &[SymText] {
        self.texts.get(&p).map(|v| v.as_slice()).unwrap_or(&[])
    }

    /// The first text of a field at placement `p`.
    pub fn text(&self, p: PlacementId, field: &Field) -> Option<&str> {
        self.of(p).iter().find(|t| t.field == *field).map(|t| t.text.as_str())
    }

    /// Reads the sheets (number, model) in project order: the symbols and texts of every placement, locked ones too.
    pub fn of_sheets<'a>(sheets: impl IntoIterator<Item = (i64, &'a Sheet)>) -> SymTexts {
        let mut out = SymTexts::default();
        for (page, sheet) in sheets {
            let mut found: Vec<(Option<usize>, PlacementId, SymText)> = Vec::new();
            for p in sheet.devices.iter().chain(&sheet.locked_devices) {
                let Some(id) = p.placement else { continue };
                out.symb.entry(id).or_insert((page, p.symbol, Some(p.at)));
                found.extend(p.texts.iter().map(|t| (sheet.pos_of(t.id), id, SymText { page, obj: t.id, field: t.field.clone(), text: t.text.clone() })));
            }
            found.extend(sheet.loose_texts.iter().filter_map(|t| Some((sheet.pos_of(t.id), t.placement?, SymText { page, obj: t.id, field: t.field.clone(), text: t.text.clone() }))));
            found.sort_by_key(|f| f.0);
            for (_, id, t) in found {
                out.texts.entry(id).or_default().push(t);
            }
        }
        out
    }
}
