//! Operations: what a change to the schematic did, as a record instead of a snapshot.
//!
//! An operation names the element by its stable id, what it is in the model (device with tag and class, wire with
//! ends …) and what happened (new, deleted, moved, text changed). `diff` derives the operations from two states of a
//! sheet; because the ids are stable, a moved device stays the same device and does not appear as deleted and new. They
//! feed the agents' log, the count of an AI proposal and undo without a snapshot.

mod diff;
mod text;

pub use diff::{diff, elem_of};
pub use text::{lines, summary};

use crate::{Class, ElementId, P};
use std::collections::HashMap;

/// What the element is in the model, with what a person needs to recognise it.
#[derive(Clone, Debug, PartialEq)]
pub enum Elem {
    /// device (the whole symbol group: symbol, texts, pins)
    Device {
        tag: String,
        class: Class,
    },
    Wire {
        a: P,
        b: P,
    },
    Junction {
        at: P,
    },
    /// free text or a device text outside a group
    Text {
        text: String,
    },
    /// graphic without electrical meaning (thin line, rectangle, arrow …)
    Shape,
    /// part of the form (frame, title block)
    Form,
    Other,
}

/// What happened to the element.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    Add,
    Remove,
    /// moved as a whole, by `by`
    Move {
        by: P,
    },
    /// text changed; for a device the tag
    SetText {
        from: String,
        to: String,
    },
    /// changed otherwise: shape, font, pins, one end of a wire
    Change,
    /// only the drawing order (to front, to back)
    Reorder,
}

/// One operation on an element of a sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Op {
    pub id: ElementId,
    pub elem: Elem,
    pub act: Act,
}

/// A change to the project: a page added, deleted or renamed, or operations on a page.
#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    AddPage {
        page: i64,
        title: String,
    },
    RemovePage {
        page: i64,
        title: String,
    },
    RenamePage {
        page: i64,
        from: String,
        to: String,
    },
    Page {
        page: i64,
        ops: Vec<Op>,
    },
    /// A cable of the register that no sheet shows came, went or changed; `tag` without sign.
    Cable {
        tag: String,
        act: CableAct,
    },
}

/// What happened to a cable of the register.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CableAct {
    Added,
    Removed,
    Changed,
}

/// Counted by elements (a device counts once); form parts do not count (the program keeps fields like the page count
/// up to date itself).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Count {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    /// pages added or deleted
    pub pages: usize,
}

impl Count {
    pub fn is_empty(&self) -> bool {
        *self == Count::default()
    }
}

/// Counts changes: each element at most once, added and deleted before changed.
pub fn count(changes: &[Change]) -> Count {
    let mut c = Count::default();
    for ch in changes {
        match ch {
            Change::AddPage { .. } | Change::RemovePage { .. } => c.pages += 1,
            Change::RenamePage { .. } => {}
            Change::Cable { act, .. } => match act {
                CableAct::Added => c.added += 1,
                CableAct::Removed => c.removed += 1,
                CableAct::Changed => c.changed += 1,
            },
            Change::Page { ops, .. } => {
                let mut seen: HashMap<ElementId, u8> = HashMap::new();
                for op in ops.iter().filter(|o| o.elem != Elem::Form) {
                    let rank = match op.act {
                        Act::Add => 2,
                        Act::Remove => 1,
                        _ => 0,
                    };
                    let e = seen.entry(op.id).or_insert(rank);
                    *e = (*e).max(rank);
                }
                for r in seen.values() {
                    match r {
                        2 => c.added += 1,
                        1 => c.removed += 1,
                        _ => c.changed += 1,
                    }
                }
            }
        }
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DevText, Field, FreeText, Junction, Placement, Role, Sheet, Wire};

    fn dev(id: u32, tag: &str, at: P) -> Placement {
        Placement {
            id: ElementId::from_u32(id),
            members: vec![ElementId::from_u32(id), ElementId::from_u32(id + 1)],
            symbol: ElementId::from_u32(id),
            symbol_name: "S".into(),
            scale: 100,
            article: String::new(),
            class: Class::Coil,
            role: Role::Main,
            family: Default::default(),
            at,
            bbox: None,
            frame: None,
            placement: None,
            master: None,
            pins: vec![],
            texts: vec![DevText { id: ElementId::from_u32(id + 1), field: Field::Tag, text: tag.into(), size: 10.0, bold: false, font: String::new(), placement: None, align: None, at: Some(at) }],
        }
    }

    fn sheet(devices: Vec<Placement>, wires: Vec<Wire>, texts: Vec<FreeText>, junctions: Vec<Junction>) -> Sheet {
        let mut s = Sheet { devices, wires, texts, junctions, ..Default::default() };
        let mut order: Vec<ElementId> = s.devices.iter().flat_map(|d| d.members.clone()).collect();
        order.extend(s.wires.iter().map(|w| w.id));
        order.extend(s.texts.iter().map(|t| t.id));
        order.extend(s.junctions.iter().map(|j| j.id));
        s.set_order(order);
        s
    }

    fn wire(id: u32, a: P, b: P) -> Wire {
        Wire { id: ElementId::from_u32(id), a, b, width: 1.0 }
    }

    #[test]
    fn a_moved_device_stays_one_device_and_a_new_wire_is_new() {
        let before = sheet(vec![dev(1, "-K1", [100.0, 200.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![], vec![]);
        let mut moved = dev(1, "-K1", [120.0, 200.0]);
        moved.texts[0].at = Some([120.0, 200.0]);
        let after = sheet(vec![moved], vec![wire(5, [0.0, 0.0], [0.0, 50.0]), wire(9, [10.0, 0.0], [10.0, 50.0])], vec![], vec![]);
        let ops = diff(&before, &after);
        assert_eq!(
            ops,
            vec![
                Op { id: ElementId::from_u32(1), elem: Elem::Device { tag: "-K1".into(), class: Class::Coil }, act: Act::Move { by: [20.0, 0.0] } },
                Op { id: ElementId::from_u32(9), elem: Elem::Wire { a: [10.0, 0.0], b: [10.0, 50.0] }, act: Act::Add },
            ]
        );
        assert_eq!(ops[0].to_string(), "verschoben um (20, 0): Gerät -K1 (Spule) [1]");
        assert_eq!(ops[1].to_string(), "neu: Leitung (10, 0)–(10, 50) [9]");
        assert_eq!(count(&[Change::Page { page: 1, ops }]), Count { added: 1, removed: 0, changed: 1, pages: 0 });
    }

    #[test]
    fn a_new_tag_is_a_text_change_of_the_device_and_deletions_are_listed() {
        let t = FreeText { id: ElementId::from_u32(7), text: "alt".into(), at: [0.0, 0.0], size: 10.0, bold: false, font: String::new(), placement: None };
        let j = Junction { id: ElementId::from_u32(8), at: [5.0, 5.0] };
        let before = sheet(vec![dev(1, "-K1", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![t.clone()], vec![j]);
        let after = sheet(vec![dev(1, "-K2", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 80.0])], vec![FreeText { text: "neu".into(), ..t }], vec![]);
        let lines: Vec<String> = diff(&before, &after).iter().map(|o| o.to_string()).collect();
        assert_eq!(lines, vec!["„-K1“ → „-K2“: Gerät -K2 (Spule) [1]", "geändert: Leitung (0, 0)–(0, 80) [5]", "gelöscht: Verbindungspunkt (5, 5) [8]", "„alt“ → „neu“: Text „neu“ [7]",]);
    }

    #[test]
    fn same_sheet_has_no_ops_and_only_the_order_is_a_reorder() {
        let s = sheet(vec![dev(1, "-K1", [0.0, 0.0])], vec![wire(5, [0.0, 0.0], [0.0, 50.0])], vec![], vec![]);
        assert!(diff(&s, &s).is_empty());
        let mut back = s.clone();
        let mut order = back.order.clone();
        order.rotate_right(1);
        back.set_order(order);
        let ops = diff(&s, &back);
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].act, Act::Reorder);
    }

    #[test]
    fn the_summary_names_one_operation_or_counts() {
        let mv = Op { id: ElementId::from_u32(1), elem: Elem::Device { tag: "-K1".into(), class: Class::Coil }, act: Act::Move { by: [20.0, 0.0] } };
        assert_eq!(summary(&[Change::Page { page: 3, ops: vec![mv.clone()] }]), "Gerät -K1 (Spule) verschoben");
        let add = Op { id: ElementId::from_u32(9), elem: Elem::Junction { at: [0.0, 0.0] }, act: Act::Add };
        assert_eq!(summary(&[Change::Page { page: 3, ops: vec![mv, add] }]), "1 neu, 1 geändert");
        assert_eq!(summary(&[]), "");
    }

    #[test]
    fn lines_are_capped_and_name_the_page_when_there_are_several() {
        let ops: Vec<Op> = (1..=5).map(|i| Op { id: ElementId::from_u32(i), elem: Elem::Junction { at: [0.0, i as f64] }, act: Act::Add }).collect();
        let l = lines(&[Change::AddPage { page: 12, title: "H12 Lüftung".into() }, Change::Page { page: 12, ops }], 3);
        assert_eq!(l, vec!["neues Blatt 12 „H12 Lüftung“", "Blatt 12, neu: Verbindungspunkt (0, 1) [1]", "Blatt 12, neu: Verbindungspunkt (0, 2) [2]", "… und 3 weitere"]);
    }
}
