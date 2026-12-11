//! Which element of one store is which element of the other: the ids of sheets, of the elements on them and of the
//! placements of the register, in pairs. Kept with the twin of a project so the next sync still knows what is what.

use kxmodel::edit::Book;
use kxmodel::{ElementId, PlacementId, SheetId};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::hash::Hash;

/// Ids in pairs, one of each store: every id is in at most one pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pairs<K: Copy + Eq + Hash + Ord> {
    forward: HashMap<K, K>,
    back: HashMap<K, K>,
}

impl<K: Copy + Eq + Hash + Ord> Default for Pairs<K> {
    fn default() -> Self {
        Pairs { forward: HashMap::new(), back: HashMap::new() }
    }
}

impl<K: Copy + Eq + Hash + Ord> Pairs<K> {
    /// Pairs `source` with `target`; a pair either of them was in before is dissolved.
    pub fn insert(&mut self, source: K, target: K) {
        self.remove_source(source);
        self.remove_target(target);
        self.forward.insert(source, target);
        self.back.insert(target, source);
    }

    /// The target id of a source id.
    pub fn to_target(&self, source: K) -> Option<K> {
        self.forward.get(&source).copied()
    }

    /// The source id of a target id.
    pub fn to_source(&self, target: K) -> Option<K> {
        self.back.get(&target).copied()
    }

    pub fn remove_source(&mut self, source: K) {
        if let Some(t) = self.forward.remove(&source) {
            self.back.remove(&t);
        }
    }

    pub fn remove_target(&mut self, target: K) {
        if let Some(s) = self.back.remove(&target) {
            self.forward.remove(&s);
        }
    }

    /// Keeps the pairs whose source and target id `keep` accepts.
    pub fn retain(&mut self, keep: impl Fn(K, K) -> bool) {
        let gone: Vec<K> = self.forward.iter().filter(|(s, t)| !keep(**s, **t)).map(|(s, _)| *s).collect();
        gone.into_iter().for_each(|s| self.remove_source(s));
    }

    pub fn len(&self) -> usize {
        self.forward.len()
    }

    pub fn is_empty(&self) -> bool {
        self.forward.is_empty()
    }

    /// The pairs as (source, target), sorted.
    pub fn pairs(&self) -> Vec<(K, K)> {
        let mut v: Vec<(K, K)> = self.forward.iter().map(|(s, t)| (*s, *t)).collect();
        v.sort();
        v
    }

    /// The same pairs the other way round.
    pub fn flipped(&self) -> Pairs<K> {
        Pairs { forward: self.back.clone(), back: self.forward.clone() }
    }
}

impl<K: Copy + Eq + Hash + Ord> FromIterator<(K, K)> for Pairs<K> {
    fn from_iter<I: IntoIterator<Item = (K, K)>>(iter: I) -> Self {
        let mut p = Pairs::default();
        iter.into_iter().for_each(|(s, t)| p.insert(s, t));
        p
    }
}

impl<K: Copy + Eq + Hash + Ord + Serialize> Serialize for Pairs<K> {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.pairs().serialize(s)
    }
}

impl<'de, K: Copy + Eq + Hash + Ord + Deserialize<'de>> Deserialize<'de> for Pairs<K> {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(Vec::<(K, K)>::deserialize(d)?.into_iter().collect())
    }
}

/// A sheet of the source and the sheet of the target it is, with the elements of the two.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SheetLink {
    pub source: SheetId,
    pub target: SheetId,
    pub elements: Pairs<ElementId>,
}

/// The ids of two stores of one project in pairs. Element ids are unique on their sheet only, so they are paired per
/// sheet; placements are unique in the project.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct IdMap {
    pub sheets: Vec<SheetLink>,
    pub placements: Pairs<PlacementId>,
}

impl IdMap {
    /// The map of a store and a copy made from it by a conversion that keeps ids: every sheet, element and placement
    /// of `store` is paired with the one of the same id. Reads every sheet of `store`.
    pub fn identity(store: &mut (impl kxmodel::edit::Store + Book)) -> IdMap {
        let mut map = IdMap::default();
        for info in store.sheets() {
            let Some(id) = store.open_sheet(info.number) else { continue };
            let Some(m) = store.sheet(id) else { continue };
            map.sheets.push(SheetLink { source: id, target: id, elements: m.order.iter().map(|e| (*e, *e)).collect() });
        }
        map.placements = store.devices().placements().iter().map(|p| (p.id, p.id)).collect();
        map
    }

    /// The map seen from the other store: what was the source is the target.
    pub fn flipped(&self) -> IdMap {
        IdMap { sheets: self.sheets.iter().map(|l| SheetLink { source: l.target, target: l.source, elements: l.elements.flipped() }).collect(), placements: self.placements.flipped() }
    }

    /// The link of a source sheet.
    pub fn sheet(&self, source: SheetId) -> Option<&SheetLink> {
        self.sheets.iter().find(|l| l.source == source)
    }

    /// The link of a source sheet, made when there is none yet (`target` is then the sheet it is paired with).
    pub fn sheet_mut(&mut self, source: SheetId, target: SheetId) -> &mut SheetLink {
        let at = match self.sheets.iter().position(|l| l.source == source) {
            Some(i) => i,
            None => {
                self.sheets.push(SheetLink { source, target, elements: Pairs::default() });
                self.sheets.len() - 1
            }
        };
        &mut self.sheets[at]
    }

    /// The target sheet of a source sheet.
    pub fn target_of(&self, source: SheetId) -> Option<SheetId> {
        self.sheet(source).map(|l| l.target)
    }

    /// The source sheet of a target sheet.
    pub fn source_of(&self, target: SheetId) -> Option<SheetId> {
        self.sheets.iter().find(|l| l.target == target).map(|l| l.source)
    }

    /// The target element of a source element on a source sheet.
    pub fn element(&self, sheet: SheetId, source: ElementId) -> Option<ElementId> {
        self.sheet(sheet)?.elements.to_target(source)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    #[test]
    fn a_pair_is_dissolved_when_one_of_its_ids_is_paired_again() {
        let mut p = Pairs::default();
        p.insert(e(1), e(10));
        p.insert(e(2), e(20));
        p.insert(e(1), e(20));
        assert_eq!((p.to_target(e(1)), p.to_target(e(2)), p.to_source(e(10))), (Some(e(20)), None, None));
        assert_eq!(p.len(), 1);
    }

    #[test]
    fn retain_and_flip_keep_both_directions_in_step() {
        let mut p: Pairs<ElementId> = [(e(1), e(10)), (e(2), e(20)), (e(3), e(30))].into_iter().collect();
        p.retain(|_, t| t != e(20));
        assert_eq!(p.pairs(), vec![(e(1), e(10)), (e(3), e(30))]);
        let f = p.flipped();
        assert_eq!((f.to_target(e(10)), f.to_source(e(1))), (Some(e(1)), Some(e(10))));
    }

    #[test]
    fn the_map_reads_back_what_it_was_stored_as() {
        let mut m = IdMap::default();
        let l = m.sheet_mut(SheetId::from_u32(5), SheetId::from_u32(9));
        l.elements.insert(e(1), e(4));
        m.placements.insert(PlacementId::from_i64(7), PlacementId::from_i64(8));
        let text = serde_json::to_string(&m).unwrap();
        let back: IdMap = serde_json::from_str(&text).unwrap();
        assert_eq!(back, m);
        assert_eq!(back.element(SheetId::from_u32(5), e(1)), Some(e(4)));
        let f = m.flipped();
        assert_eq!((f.target_of(SheetId::from_u32(9)), f.source_of(SheetId::from_u32(5))), (Some(SheetId::from_u32(5)), Some(SheetId::from_u32(9))));
    }
}
