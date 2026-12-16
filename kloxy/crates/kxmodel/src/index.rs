//! Projektweiter Index: Wo steht eine Darstellung, was zeigt sie, welches Blatt
//! zeigt einen Schrank. Ein Nachschlagen statt einer Suche über alle Blätter je Gerät.
//!
//! Gebaut aus den Blattmodellen, kennt kein Format: EWF und kloxy haben denselben Index. Wer ihn zwischenspeichert,
//! baut ihn neu, sobald sich ein Blatt geändert hat; das kostet eine Schleife über die Geräte aller Blätter.

use crate::{ElementId, Field, Placement, PlacementId, Sheet};
use std::collections::HashMap;
use std::sync::Arc;

/// Blatt und Platz einer Darstellung: in `Sheet::devices`, gesperrt in `Sheet::locked_devices`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DevAt {
    pub page: i64,
    pub dev: usize,
    pub locked: bool,
}

/// Index über alle Blätter eines Projekts.
#[derive(Clone, Debug, Default)]
pub struct ProjectIndex {
    /// die Blätter in Projektreihenfolge
    sheets: Vec<(i64, Arc<Sheet>)>,
    /// Blattnummer → Platz in `sheets`
    slot: HashMap<i64, usize>,
    /// Darstellung → erste Symbolgruppe, die sie zeigt
    by_placement: HashMap<PlacementId, DevAt>,
    /// Ort → erste Schrankansicht (Blatt, Arbeitsfeld)
    views: HashMap<String, (i64, ElementId)>,
}

impl ProjectIndex {
    /// Aus den Blättern in Projektreihenfolge. Zeigen zwei Symbolgruppen dieselbe Darstellung, gilt die erste: das
    /// frühere Blatt, auf einem Blatt die offene vor der gesperrten.
    pub fn build(sheets: Vec<(i64, Arc<Sheet>)>) -> ProjectIndex {
        let mut ix = ProjectIndex { slot: HashMap::with_capacity(sheets.len()), ..Default::default() };
        for (k, (page, sheet)) in sheets.iter().enumerate() {
            ix.slot.entry(*page).or_insert(k);
            let open = sheet.devices.iter().enumerate().map(|(dev, d)| (d, DevAt { page: *page, dev, locked: false }));
            let locked = sheet.locked_devices.iter().enumerate().map(|(dev, d)| (d, DevAt { page: *page, dev, locked: true }));
            for (d, at) in open.chain(locked) {
                if let Some(p) = d.placement {
                    ix.by_placement.entry(p).or_insert(at);
                }
            }
            for v in sheet.works().filter(|t| !t.place.is_empty()) {
                ix.views.entry(v.place.clone()).or_insert((*page, v.id));
            }
        }
        ix.sheets = sheets;
        ix
    }

    /// Das Blatt mit der Nummer `page`.
    pub fn sheet(&self, page: i64) -> Option<&Sheet> {
        self.slot.get(&page).map(|k| &*self.sheets[*k].1)
    }

    /// Alle Blätter in Projektreihenfolge.
    pub fn sheets(&self) -> impl Iterator<Item = (i64, &Sheet)> {
        self.sheets.iter().map(|(p, s)| (*p, &**s))
    }

    /// Wo die Darstellung `p` steht.
    pub fn locate(&self, p: PlacementId) -> Option<DevAt> {
        self.by_placement.get(&p).copied()
    }

    /// Blatt der Darstellung `p`.
    pub fn page_of(&self, p: PlacementId) -> Option<i64> {
        self.locate(p).map(|a| a.page)
    }

    /// Die Symbolgruppe der Darstellung `p` und ihr Blatt.
    pub fn device(&self, p: PlacementId) -> Option<(i64, &Placement)> {
        let at = self.locate(p)?;
        let s = self.sheet(at.page)?;
        if at.locked { s.locked_devices.get(at.dev) } else { s.devices.get(at.dev) }.map(|d| (at.page, d))
    }

    /// Text einer Art an der Darstellung `p` (der erste, wenn es mehrere gibt).
    pub fn text(&self, p: PlacementId, field: &Field) -> Option<&str> {
        self.device(p).and_then(|(_, d)| d.text(field)).map(|t| t.text.as_str())
    }

    /// Die erste Schrankansicht, die den Ort `place` zeigt: Blatt und Arbeitsfeld.
    pub fn cabinet_view(&self, place: &str) -> Option<(i64, ElementId)> {
        self.views.get(place).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class, DevText, Role, Table, TableKind};

    fn e(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn dev(first: u32, p: i64, typ: &str) -> Placement {
        let texts =
            vec![DevText { id: e(first + 2), field: Field::Type, text: typ.into(), size: 10.0, bold: false, font: String::new(), placement: Some(PlacementId::from_i64(p)), align: None, at: None }];
        Placement {
            id: e(first),
            members: (first..=first + 3).map(e).collect(),
            symbol: e(first + 1),
            symbol_name: String::new(),
            scale: 100,
            article: String::new(),
            class: Class::Equipment,
            role: Role::Main,
            family: Default::default(),
            at: [0.0, 0.0],
            bbox: None,
            frame: None,
            placement: Some(PlacementId::from_i64(p)),
            master: None,
            pins: vec![],
            texts,
        }
    }

    #[test]
    fn finds_devices_texts_and_views_by_placement() {
        let p = PlacementId::from_i64;
        let a = Sheet { devices: vec![dev(0, 7, "A1"), dev(4, 9, "B1")], ..Default::default() };
        let view = Table { id: e(8), kind: TableKind::Work, first: 1, rows: 0, filled: 0, place: "+S1".into() };
        let b = Sheet { devices: vec![dev(0, 7, "A2"), dev(4, 11, "C1")], locked_devices: vec![dev(12, 13, "D1")], tables: vec![view], ..Default::default() };
        let ix = ProjectIndex::build(vec![(20, Arc::new(a)), (10, Arc::new(b))]);
        // das erste Blatt in Projektreihenfolge gewinnt, nicht die kleinere Nummer
        assert_eq!(ix.page_of(p(7)), Some(20));
        assert_eq!(ix.text(p(7), &Field::Type), Some("A1"));
        assert_eq!(ix.locate(p(11)), Some(DevAt { page: 10, dev: 1, locked: false }));
        // gesperrte Gruppen (Unterbrechungsstellen im Formular) findet der Index auch
        assert_eq!((ix.locate(p(13)), ix.text(p(13), &Field::Type)), (Some(DevAt { page: 10, dev: 0, locked: true }), Some("D1")));
        assert_eq!(ix.device(p(9)).map(|(pg, d)| (pg, d.id)), Some((20, e(4))));
        assert_eq!((ix.page_of(p(5)), ix.text(p(9), &Field::Desc)), (None, None));
        assert_eq!((ix.cabinet_view("+S1"), ix.cabinet_view("+S2")), (Some((10, e(8))), None));
        assert_eq!(ix.sheets().map(|(pg, _)| pg).collect::<Vec<_>>(), vec![20, 10]);
        assert_eq!(ix.sheet(10).map(|s| s.devices.len()), Some(2));
    }
}
