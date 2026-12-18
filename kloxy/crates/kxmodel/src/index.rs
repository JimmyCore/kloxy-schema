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
    entries: Vec<Arc<SheetEntries>>,
    /// die Blätter in Projektreihenfolge
    sheets: Vec<(i64, Arc<Sheet>)>,
    /// Blattnummer → Platz in `sheets`
    slot: HashMap<i64, usize>,
    /// Darstellung → erste Symbolgruppe, die sie zeigt
    by_placement: HashMap<PlacementId, DevAt>,
    /// Ort → erste Schrankansicht (Blatt, Arbeitsfeld)
    views: HashMap<String, (i64, ElementId)>,
}

#[derive(Debug, Default)]
struct SheetEntries {
    placements: Vec<(PlacementId, DevAt)>,
    views: Vec<(String, ElementId)>,
}

impl SheetEntries {
    fn read(page: i64, sheet: &Sheet) -> Self {
        let mut entries = Self::default();
        for (devices, locked) in [(&sheet.devices, false), (&sheet.locked_devices, true)] {
            for (dev, d) in devices.iter().enumerate() {
                if let Some(id) = d.placement {
                    entries.placements.push((id, DevAt { page, dev, locked }));
                }
            }
        }
        entries.views = sheet.works().filter(|v| !v.place.is_empty()).map(|v| (v.place.clone(), v.id)).collect();
        entries
    }
}

impl ProjectIndex {
    /// Aus den Blättern in Projektreihenfolge. Zeigen zwei Symbolgruppen dieselbe Darstellung, gilt die erste: das
    /// frühere Blatt, auf einem Blatt die offene vor der gesperrten.
    pub fn build(sheets: Vec<(i64, Arc<Sheet>)>) -> ProjectIndex {
        let mut index = Self::default();
        index.refresh(sheets);
        index
    }

    /// Reuse the page facts of unchanged models. Merge in book order so moving a sheet,
    /// removing it or exposing the second occurrence of a placement preserves first-wins lookup.
    pub fn refresh(&mut self, sheets: Vec<(i64, Arc<Sheet>)>) {
        if let Some(next) = self.updated(sheets) {
            *self = next;
        }
    }

    /// Keep the existing shared index on a cache hit. On a miss, borrow its facts without
    /// cloning all placement and view maps while another reader still holds the old revision.
    pub fn snapshot(self: &Arc<Self>, sheets: Vec<(i64, Arc<Sheet>)>) -> Arc<Self> {
        self.updated(sheets).map(Arc::new).unwrap_or_else(|| self.clone())
    }

    fn updated(&self, sheets: Vec<(i64, Arc<Sheet>)>) -> Option<Self> {
        if self.sheets.len() == sheets.len() && self.sheets.iter().zip(&sheets).all(|((a, x), (b, y))| a == b && Arc::ptr_eq(x, y)) {
            return None;
        }
        let mut ix = Self::default();
        for (k, (page, sheet)) in sheets.iter().enumerate() {
            ix.slot.entry(*page).or_insert(k);
            let entries =
                self.slot.get(page).filter(|&&pos| Arc::ptr_eq(&self.sheets[pos].1, sheet)).map(|&pos| self.entries[pos].clone()).unwrap_or_else(|| Arc::new(SheetEntries::read(*page, sheet)));
            for &(id, at) in &entries.placements {
                ix.by_placement.entry(id).or_insert(at);
            }
            for (place, id) in &entries.views {
                ix.views.entry(place.clone()).or_insert((*page, *id));
            }
            ix.entries.push(entries);
        }
        ix.sheets = sheets;
        Some(ix)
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
    fn concurrent_index_readers_keep_their_snapshot() {
        let stable = Arc::new(Sheet::default());
        let initial = vec![(1, stable.clone()), (2, Arc::new(Sheet::default()))];
        let index = Arc::new(ProjectIndex::build(initial.clone()));
        assert!(Arc::ptr_eq(&index, &index.snapshot(initial)));
        let next = index.snapshot(vec![(1, stable), (2, Arc::new(Sheet::default()))]);
        assert!(Arc::ptr_eq(&index.entries[0], &next.entries[0]));
        assert!(!Arc::ptr_eq(&index.entries[1], &next.entries[1]));
        assert!(!Arc::ptr_eq(&index.sheets[1].1, &next.sheets[1].1));
    }

    #[test]
    fn refreshed_index_reuses_only_unchanged_pages() {
        let first = Arc::new(Sheet::default());
        let second = Arc::new(Sheet::default());
        let mut index = ProjectIndex::build(vec![(1, first.clone()), (2, second)]);
        let before = index.entries.clone();
        index.refresh(vec![(2, Arc::new(Sheet::default())), (1, first)]);
        assert!(Arc::ptr_eq(&before[0], &index.entries[1]));
        assert!(!Arc::ptr_eq(&before[1], &index.entries[0]));
        index.refresh(vec![]);
        assert!(index.sheet(1).is_none());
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
