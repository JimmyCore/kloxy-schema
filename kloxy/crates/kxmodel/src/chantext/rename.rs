//! Free texts that name an AKS: they follow when the AKS of a device changes.

use super::{parse_aks, same_prefix, Aks, AksRule, TextFix};
use crate::{Sheet, What};

/// Free texts (not part of a symbol) that name the AKS `old`, alone or as the start of a data point (`L01.TF21`,
/// `L01.TF21.MW01`), rewritten to `new`. Used when the AKS of a device changes: the label in the principle diagram and
/// notes on other sheets follow. `sheets` are the sheets with their numbers.
pub fn aks_text_fixes<'a>(sheets: impl IntoIterator<Item = (i64, &'a Sheet)>, old: &str, new: &str, rule: &AksRule) -> Vec<TextFix> {
    let (Some(o), Some(n)) = (parse_aks(old, rule), parse_aks(new, rule)) else { return vec![] };
    let mut out = Vec::new();
    for (page, sheet) in sheets {
        for t in sheet.texts.iter().filter(|t| t.placement.is_none() && matches!(sheet.what(t.id), What::Text(_))) {
            let mut changed = t.text.clone();
            for tok in t.text.split(|c: char| c.is_whitespace() || c == ',' || c == ';') {
                let tok = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
                let Some(a) = parse_aks(tok, rule) else { continue };
                if a.levels.len() == o.levels.len() && same_prefix(&a.levels, &o.levels) {
                    let repl = Aks { levels: n.levels.clone(), point: a.point.clone() }.text(rule.sep);
                    changed = changed.replacen(tok, &repl, 1);
                }
            }
            if changed != t.text {
                out.push(TextFix { page, obj: t.id, text: changed });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ElementId, FreeText};

    fn text(id: u32, text: &str, placement: Option<i64>) -> FreeText {
        FreeText { id: ElementId::from_u32(id), text: text.into(), at: [0.0, 0.0], size: 2.5, bold: false, font: String::new(), placement: placement.map(crate::PlacementId::from_i64) }
    }

    fn sheet(texts: Vec<FreeText>) -> Sheet {
        let order: Vec<ElementId> = texts.iter().map(|t| t.id).collect();
        let mut s = Sheet { what: (0..texts.len()).map(What::Text).collect(), texts, ..Default::default() };
        s.set_order(order);
        s
    }

    #[test]
    fn a_free_text_naming_the_old_aks_takes_the_new_one_with_its_data_point() {
        let s = sheet(vec![text(1, "Fuehler L01.TF21.MW01, Rest", None), text(2, "L01.TF22", None), text(3, "L01.TF21", Some(7))]);
        let fixes = aks_text_fixes([(5, &s)], "L01.TF21", "L01.TF25", &AksRule::default());
        assert_eq!(fixes, vec![TextFix { page: 5, obj: ElementId::from_u32(1), text: "Fuehler L01.TF25.MW01, Rest".into() }], "the text of a symbol and another device stay");
    }
}
