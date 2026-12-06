//! Projektweiter Index (Tempo-Plan P1, `docs/tempo-plan.md`): Wo steht ein Gerät, was zeigt es, welches Blatt zeigt
//! einen Schrank. Ein Nachschlagen statt einer Suche über alle Blätter je Gerät.
//!
//! Gebaut aus den Blattmodellen, kennt kein Format: EWF und kloxy haben denselben Index. Wer ihn zwischenspeichert,
//! baut ihn neu, sobald sich ein Blatt geändert hat; das kostet eine Schleife über die Geräte aller Blätter.

use crate::{Device, Field, Sheet};
use std::collections::HashMap;
use std::sync::Arc;

/// Blatt und Platz eines Geräts: in `Sheet::devices`, gesperrt in `Sheet::locked_devices`.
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
    /// Verweis (Symboldatensatz) → erstes Gerät mit diesem Verweis
    by_sym: HashMap<i64, DevAt>,
    /// Ort → erste Schrankansicht (Blatt, Objekt)
    views: HashMap<String, (i64, usize)>,
}

impl ProjectIndex {
    /// Aus den Blättern in Projektreihenfolge. Zeigen zwei Geräte denselben Verweis, gilt das erste: das frühere Blatt,
    /// auf einem Blatt das offene vor dem gesperrten.
    pub fn build(sheets: Vec<(i64, Arc<Sheet>)>) -> ProjectIndex {
        let mut ix = ProjectIndex { slot: HashMap::with_capacity(sheets.len()), ..Default::default() };
        for (k, (page, sheet)) in sheets.iter().enumerate() {
            ix.slot.entry(*page).or_insert(k);
            let open = sheet.devices.iter().enumerate().map(|(dev, d)| (d, DevAt { page: *page, dev, locked: false }));
            let locked = sheet.locked_devices.iter().enumerate().map(|(dev, d)| (d, DevAt { page: *page, dev, locked: true }));
            for (d, at) in open.chain(locked) {
                if let Some(sym) = d.sym {
                    ix.by_sym.entry(sym).or_insert(at);
                }
            }
            for v in &sheet.cabinet_views {
                ix.views.entry(v.place.clone()).or_insert((*page, v.obj));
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

    /// Wo das Gerät mit dem Verweis `sym` steht.
    pub fn locate(&self, sym: i64) -> Option<DevAt> {
        self.by_sym.get(&sym).copied()
    }

    /// Blatt des Geräts mit dem Verweis `sym`.
    pub fn page_of(&self, sym: i64) -> Option<i64> {
        self.locate(sym).map(|a| a.page)
    }

    /// Das Gerät mit dem Verweis `sym` und sein Blatt.
    pub fn device(&self, sym: i64) -> Option<(i64, &Device)> {
        let at = self.locate(sym)?;
        let s = self.sheet(at.page)?;
        if at.locked { s.locked_devices.get(at.dev) } else { s.devices.get(at.dev) }.map(|d| (at.page, d))
    }

    /// Text einer Art am Gerät mit dem Verweis `sym` (der erste, wenn es mehrere gibt).
    pub fn text(&self, sym: i64, field: &Field) -> Option<&str> {
        self.device(sym).and_then(|(_, d)| d.text(field)).map(|t| t.text.as_str())
    }

    /// Die erste Schrankansicht, die den Ort `place` zeigt: Blatt und Objekt.
    pub fn cabinet_view(&self, place: &str) -> Option<(i64, usize)> {
        self.views.get(place).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CabinetView, Class, DevText, KindCode};

    fn dev(first: usize, sym: i64, typ: &str) -> Device {
        let code = KindCode::parse("MGer_M");
        let texts = vec![DevText { obj: first + 2, field: Field::Type, text: typ.into(), size: 10.0, bold: false, font: String::new() }];
        Device { first, last: first + 3, symbol: first + 1, class: Class::of(&code), code, at: [0.0, 0.0], bound: None, bbox: None, sym: Some(sym), ext: None, pins: vec![], texts }
    }

    #[test]
    fn finds_devices_texts_and_views_by_reference() {
        let a = Sheet { devices: vec![dev(0, 7, "A1"), dev(4, 9, "B1")], ..Default::default() };
        let b =
            Sheet { devices: vec![dev(0, 7, "A2"), dev(4, 11, "C1")], locked_devices: vec![dev(12, 13, "D1")], cabinet_views: vec![CabinetView { obj: 8, place: "+S1".into() }], ..Default::default() };
        let ix = ProjectIndex::build(vec![(20, Arc::new(a)), (10, Arc::new(b))]);
        // das erste Blatt in Projektreihenfolge gewinnt, nicht die kleinere Nummer
        assert_eq!(ix.page_of(7), Some(20));
        assert_eq!(ix.text(7, &Field::Type), Some("A1"));
        assert_eq!(ix.locate(11), Some(DevAt { page: 10, dev: 1, locked: false }));
        // gesperrte Geräte (Unterbrechungsstellen im Formular) findet der Index auch
        assert_eq!((ix.locate(13), ix.text(13, &Field::Type)), (Some(DevAt { page: 10, dev: 0, locked: true }), Some("D1")));
        assert_eq!(ix.device(9).map(|(p, d)| (p, d.first)), Some((20, 4)));
        assert_eq!((ix.page_of(5), ix.text(9, &Field::Desc)), (None, None));
        assert_eq!((ix.cabinet_view("+S1"), ix.cabinet_view("+S2")), (Some((10, 8)), None));
        assert_eq!(ix.sheets().map(|(p, _)| p).collect::<Vec<_>>(), vec![20, 10]);
        assert_eq!(ix.sheet(10).map(|s| s.devices.len()), Some(2));
    }
}
