//! What an EWF project cannot keep of the kloxy twin: the things the sync left over or the EWF project refused.

use kxmodel::{ElementId, SheetId};
use kxsdk::api::sync::{DifferenceKind, Report};
use serde::Serialize;

/// Why something is not in the EWF project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LossKind {
    /// a value only kloxy holds (terminal kind, cable, channel, potential, conductor data)
    Attribute,
    /// the EWF project reads differently after the sync
    Differs,
    /// the EWF project refused an operation
    Refused,
}

/// One thing the EWF project does not keep.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Loss {
    /// number of the sheet in the kloxy project
    pub sheet: Option<i64>,
    /// the element on that sheet that holds it, to select it
    pub element: Option<ElementId>,
    pub kind: LossKind,
    /// German, what exactly
    pub text: String,
}

/// Everything the EWF project does not keep, by sheet, kind and element.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct LossList {
    pub entries: Vec<Loss>,
}

impl LossList {
    /// The list of a sync of the twin into an EWF project; `number` tells the number of a sheet of the EWF project.
    pub fn of(report: &Report, number: impl Fn(SheetId) -> Option<i64>) -> LossList {
        let mut entries: Vec<Loss> = report
            .remaining
            .iter()
            .map(|d| Loss { sheet: d.sheet, element: d.element, kind: if d.kind == DifferenceKind::Attribute { LossKind::Attribute } else { LossKind::Differs }, text: d.detail.clone() })
            .collect();
        entries.extend(report.refused.iter().map(|r| Loss { sheet: r.sheet.and_then(&number), element: None, kind: LossKind::Refused, text: format!("{}: {}", r.edit, r.error) }));
        entries.sort_by_key(|l| (l.sheet, l.kind, l.element));
        LossList { entries }
    }

    /// Adds entries; the list stays in its order.
    pub fn extend(&mut self, more: Vec<Loss>) {
        self.entries.extend(more);
        self.entries.sort_by_key(|l| (l.sheet, l.kind, l.element));
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// The entries of each sheet, in the order of the list.
    pub fn by_sheet(&self) -> Vec<(Option<i64>, Vec<&Loss>)> {
        let mut out: Vec<(Option<i64>, Vec<&Loss>)> = Vec::new();
        for l in &self.entries {
            match out.last_mut() {
                Some((s, v)) if *s == l.sheet => v.push(l),
                _ => out.push((l.sheet, vec![l])),
            }
        }
        out
    }

    /// One German line per entry.
    pub fn lines(&self) -> Vec<String> {
        self.entries.iter().map(|l| l.sheet.map_or_else(|| l.text.clone(), |s| format!("Blatt {s}: {}", l.text))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxsdk::api::sync::Difference;

    fn diff(sheet: i64, id: u32, kind: DifferenceKind) -> Difference {
        Difference { sheet: Some(sheet), element: Some(ElementId::from_u32(id)), kind, detail: format!("d{id}") }
    }

    #[test]
    fn the_list_is_ordered_by_sheet_and_kind_and_grouped_by_sheet() {
        let report = Report {
            remaining: vec![diff(104, 3, DifferenceKind::Attribute), diff(102, 9, DifferenceKind::Geometry), diff(102, 5, DifferenceKind::Attribute), diff(102, 2, DifferenceKind::Attribute)],
            ..Report::default()
        };
        let list = LossList::of(&report, |_| None);
        let order: Vec<(Option<i64>, LossKind, u32)> = list.entries.iter().map(|l| (l.sheet, l.kind, l.element.unwrap().as_u32())).collect();
        assert_eq!(order, vec![(Some(102), LossKind::Attribute, 2), (Some(102), LossKind::Attribute, 5), (Some(102), LossKind::Differs, 9), (Some(104), LossKind::Attribute, 3)]);
        let groups = list.by_sheet();
        assert_eq!(groups.iter().map(|(s, v)| (*s, v.len())).collect::<Vec<_>>(), vec![(Some(102), 3), (Some(104), 1)]);
        assert_eq!(list.lines()[0], "Blatt 102: d2");
        assert!(LossList::default().is_empty());
    }
}
