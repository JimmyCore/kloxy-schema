//! Conversions between the id of an element, its place in the object list and the handle the AI and the UI carry.

use crate::doc::{Doc, Obj};
use kxmodel::{ElementId, Sheet};

/// Id of an object of the file: in EWF a number per object, given on loading and on inserting (`Obj::id`).
pub fn element_id(o: &Obj) -> ElementId {
    ElementId::from_u32(o.id)
}

/// Place of element `id` in the object list of the sheet.
pub fn slot_of(doc: &Doc, id: ElementId) -> Option<usize> {
    doc.slot_of(id.as_u32())
}

/// Id the AI and the UI see as the handle of an element (a number).
pub fn handle(id: ElementId) -> u64 {
    id.as_u32() as u64
}

/// Element of a handle of the AI or the UI (counterpart of `handle`).
pub fn from_handle(h: u64) -> Option<ElementId> {
    u32::try_from(h).ok().filter(|h| *h != 0).map(ElementId::from_u32)
}

/// Place in the object list for a handle; `None` if the element does not exist (any more).
pub fn slot_of_handle(doc: &Doc, h: u64) -> Option<usize> {
    from_handle(h).and_then(|id| slot_of(doc, id))
}

/// Handle of the object at place `slot` of the object list.
pub fn handle_at(doc: &Doc, slot: usize) -> Option<u64> {
    doc.ids().get(slot).map(|i| *i as u64)
}

/// Conversion between handle (list place, as tools, selection and UI carry it) and id on the model of the sheet:
/// `h.eid(&m)`, `id.slot_in(&m)`. Only while tools carry list places; every use is one to move to ids
/// (`tests/it/architektur/rohzugriffe.rs` counts them).
pub trait Slot: Copy {
    /// id of the element (one that does not exist when the place is empty)
    fn eid(self, m: &Sheet) -> ElementId;
    /// place in the object list of the sheet (`usize::MAX` when the element does not exist)
    fn slot_in(self, m: &Sheet) -> usize;
}

impl Slot for usize {
    fn eid(self, m: &Sheet) -> ElementId {
        m.at_pos(self).unwrap_or_default()
    }
    fn slot_in(self, _: &Sheet) -> usize {
        self
    }
}

impl Slot for ElementId {
    fn eid(self, _: &Sheet) -> ElementId {
        self
    }
    fn slot_in(self, m: &Sheet) -> usize {
        m.pos_of(self).unwrap_or(usize::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_stay_with_their_objects_when_others_are_removed_or_copied() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = crate::session::Session::open(&p).expect("Beispielprojekt");
        s.ensure_loaded(102).unwrap();
        let m = s.model(102).unwrap();
        let q = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("-102Q2").clone();
        let first = m.devices.iter().find(|d| d.id != q.id && m.pos_of(d.id) < m.pos_of(q.id)).expect("ein Gerät davor").clone();
        let before = m.pos_of(q.id).unwrap();
        // delete a device before it: -102Q2 moves forward but keeps its id
        let (a, b) = (m.pos_of(first.id).unwrap(), m.pos_of(first.last()).unwrap());
        s.doc_mut(102).unwrap().objects.drain(a..=b);
        let m = s.model(102).unwrap();
        let q2 = m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap();
        assert_eq!((q2.id, q2.symbol), (q.id, q.symbol));
        assert_eq!(m.pos_of(q.id), Some(before - (b - a + 1)));
        assert!(!m.has(first.id), "die Kennung des gelöschten Geräts gibt es nicht mehr");
        assert_eq!(slot_of(s.doc(102).unwrap(), q.symbol), m.pos_of(q.symbol));
        // a copy gets a new id, already before the sheet is changed the next time
        let copy = s.doc(102).unwrap().objects[m.pos_of(q.symbol).unwrap()].clone();
        s.doc_mut(102).unwrap().objects.push(copy);
        let doc = s.doc(102).unwrap();
        let ids = doc.ids();
        let mut seen = ids.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), ids.len(), "jede Kennung einmal");
        let new = ElementId::from_u32(*ids.last().unwrap());
        assert!(new != q.symbol && slot_of(doc, new) == Some(doc.objects.len() - 1));
        assert_eq!(handle_at(doc, doc.objects.len() - 1), Some(handle(new)));
        assert_eq!(slot_of_handle(doc, handle(q.symbol)), slot_of(doc, q.symbol));
        // the next change fixes the ids, the same ones
        s.doc_mut(102).unwrap();
        assert_eq!(s.doc(102).unwrap().objects.iter().map(|o| o.id).collect::<Vec<_>>(), ids);
    }
}
