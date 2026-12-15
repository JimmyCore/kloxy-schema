//! Drawing a placed device with another symbol of its kind where it stands: the device keeps its placement, strip, tag,
//! article, texts and pin names; the frame, the drawing and the places of the texts come from the new symbol, and its
//! parts get new ids, as in EWF. Wires stay joined because the pins have to lie where they lay.

use super::place::{SymbolReader, Written};
use super::text::{put_part_text, refresh_outline};
use super::{Index, Register};
use crate::file::{Device, Item, Part, SheetFile};
use kxmodel::edit::{EditError, Symbol, Turn};
use kxmodel::{ElementId, P};
use std::collections::{HashMap, HashSet};

/// What kind of part, and for a text which field: parts of the new drawing take the content of the part of the same key
/// and place in the old one.
fn key(p: &Part) -> (u8, String) {
    match p {
        Part::Frame { .. } => (0, String::new()),
        Part::Symbol { .. } => (1, String::new()),
        Part::Text { field, .. } => (2, field.clone()),
        Part::Pin { .. } => (3, String::new()),
        Part::Port { side, .. } => (4, side.to_string()),
        Part::Other { .. } => (5, String::new()),
    }
}

/// What a part shows as text: the text of a text part, the name at a pin or port.
fn shown(p: &Part) -> Option<String> {
    match p {
        Part::Text { text, .. } => Some(text.clone()),
        Part::Pin { name, label, .. } => Some(label.as_ref().map_or_else(|| name.clone(), |l| l.text.clone())),
        Part::Port { label: Some(l), .. } => Some(l.text.clone()),
        _ => None,
    }
}

/// The points the wires end on, pins before ports.
fn ends(d: &Device) -> Vec<P> {
    let pins = d.parts.iter().filter_map(|p| if let Part::Pin { at, .. } = p { Some(*at) } else { None });
    let ports = d.parts.iter().filter_map(|p| if let Part::Port { at, .. } = p { Some(*at) } else { None });
    pins.chain(ports).collect()
}

/// Do both devices have their pins and ports at the same places?
fn same_ends(a: &Device, b: &Device) -> bool {
    let (x, y) = (ends(a), ends(b));
    x.len() == y.len() && x.iter().zip(&y).all(|(p, q)| (p[0] - q[0]).abs() < 0.01 && (p[1] - q[1]).abs() < 0.01)
}

/// `new` as the drawing of `old`: the shown texts and pin names of `old` where `new` has a part of the same key, and what
/// `old` is (placement, strip, article, lock) written over. The parts get the ids from `next` on, in drawing order; the
/// links between ports follow them.
fn drawn_as(old: &Device, mut new: Device, next: &mut u32) -> Device {
    let mut free: HashMap<(u8, String), Vec<&Part>> = HashMap::new();
    for p in old.parts.iter().rev() {
        free.entry(key(p)).or_default().push(p);
    }
    let mut ids: HashMap<u32, u32> = HashMap::new();
    for p in new.parts.iter_mut() {
        let was = free.get_mut(&key(p)).and_then(Vec::pop);
        ids.insert(p.id(), *next);
        *next += 1;
        // the text is set again also when it is the same: its box is fitted to it
        if let Some(text) = was.and_then(shown) {
            put_part_text(p, &text);
        }
        // the name of a pin is its own, also where no text shows it
        if let (Part::Pin { name, .. }, Some(Part::Pin { name: kept, .. })) = (&mut *p, was) {
            name.clone_from(kept);
        }
    }
    let at = |id: u32| ids.get(&id).copied().unwrap_or(id);
    for p in new.parts.iter_mut() {
        match p {
            Part::Frame { id, .. } | Part::Symbol { id, .. } | Part::Text { id, .. } | Part::Pin { id, .. } | Part::Other { id, .. } => *id = at(*id),
            Part::Port { id, link, .. } => {
                *id = at(*id);
                *link = link.map(at);
            }
        }
    }
    new.id = at(new.id);
    (new.placement, new.master, new.class, new.role) = (old.placement, old.master, old.class, old.role);
    new.article.clone_from(&old.article);
    new.locked = old.locked;
    new.user_lock = old.user_lock;
    refresh_outline(&mut new);
    new
}

/// [`Edit::Redraw`](kxmodel::edit::Edit::Redraw): the device `device` is part of is drawn with `symbol`. A refused
/// redraw leaves the sheet and the register as they were.
pub(super) fn redraw(f: &mut SheetFile, reg: &mut Register, reader: &dyn SymbolReader, device: ElementId, symbol: &Symbol) -> Result<(), EditError> {
    let def = match symbol {
        Symbol::Named(n) => reader.find(n).ok_or_else(|| EditError::NoSymbol(n.clone()))?,
        Symbol::Defined(d) => d.clone(),
    };
    let kind = reader.kind(&def)?;
    let k = *Index::of(f).items(&[device])?.iter().next().ok_or(EditError::NoElement(device))?;
    let Item::Device(old) = &f.items[k] else { return Err(EditError::WrongElement(device, "kein Teil eines Geräts")) };
    if !kind.device {
        return Err(EditError::Refused(format!("Das Symbol «{}» ergibt kein Gerät.", def.name)));
    }
    // the first of a strip and a following terminal are two kinds, as in EWF
    if old.family.trim() != kind.family.as_str().trim() || crate::map::role(old.role) != kind.role {
        return Err(EditError::Refused(format!("{} kann nicht als {} gezeichnet werden (andere Art).", old.symbol.trim(), def.name.trim())));
    }
    let rec = old.placement.and_then(|id| reg.placements.iter().position(|p| p.id == id));
    let mirror = || EditError::Refused("Geräte mit Kontaktspiegel werden nicht an Ort und Stelle umgestellt.".into());
    if rec.is_some_and(|r| !reg.placements[r].slots.is_empty()) {
        return Err(mirror());
    }
    let made = reader.make(&def, old.at, old.placement.unwrap_or(0), &Written::default())?;
    if !made.placement.slots.is_empty() {
        return Err(mirror());
    }
    // drawn as the library has it, then stood as the old one stands
    let mut new = made.device.ok_or_else(|| EditError::Refused(format!("Das Symbol «{}» ergibt kein Gerät.", def.name)))?;
    if let Some((kept, drawn)) = reg.symbols.iter().find(|s| s.name == made.symbol.name).and_then(|k| k.definition().zip(made.symbol.definition())) {
        (new.turn, new.mirror) = reader.pose(&kept, &drawn).unwrap_or((0, false));
    }
    for t in Turn::pose(old.turn, old.mirror) {
        super::turn::turn_alone(&mut new, t);
    }
    if !same_ends(old, &new) {
        return Err(EditError::Refused(format!("Die Anschlüsse von {} liegen anders als die des gesetzten Geräts.", def.name)));
    }

    let mut next = f.head.next_id;
    let device = drawn_as(old, new, &mut next);
    let (was, now): (HashSet<u32>, Vec<u32>) = (old.parts.iter().map(Part::id).collect(), device.parts.iter().map(Part::id).collect());
    // the new parts stand where the old ones did in the drawing order
    let at = f.head.order.iter().position(|id| was.contains(id)).unwrap_or(f.head.order.len());
    let mut order: Vec<u32> = f.head.order.iter().copied().take(at).filter(|id| !was.contains(id)).collect();
    order.extend(&now);
    order.extend(f.head.order.iter().skip(at).filter(|id| !was.contains(id)));
    f.head.order = order;
    f.head.next_id = next;
    f.items[k] = Item::Device(device);
    if let Some(r) = rec {
        reg.placements[r].symbol = made.placement.symbol;
        reg.placements[r].title = made.placement.title;
    }
    if !reg.symbols.iter().any(|s| s.name == made.symbol.name) {
        reg.symbols.push(made.symbol);
        reg.symbols.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{Class, Role};

    fn device(parts: Vec<Part>) -> Device {
        Device {
            id: parts.first().map_or(1, Part::id),
            placement: Some(7),
            master: Some(3),
            symbol: "OLD".into(),
            article: "A-1".into(),
            class: Class::Terminal,
            role: Role::Part,
            family: "Kle_X".into(),
            at: [10.0, 10.0],
            turn: 0,
            mirror: false,
            outline: None,
            frame: None,
            locked: false,
            parts,
            user_lock: false,
        }
    }

    fn text(id: u32, field: &str, text: &str) -> Part {
        Part::Text { id, field: field.into(), text: text.into(), at: Some([0.0, 0.0]), look: super::super::text_look(3.5), outline: Some([0.0, 0.0, 5.0, 3.5]) }
    }

    fn pin(id: u32, name: &str, at: P) -> Part {
        Part::Pin { id, name: name.into(), at, label: None, outline: None }
    }

    #[test]
    fn a_redrawn_device_keeps_its_texts_and_pin_names_and_takes_new_ids_for_all_parts() {
        let old = device(vec![Part::Frame { id: 5, outline: None }, text(6, "tag", "-X1"), pin(8, "3", [10.0, 20.0])]);
        // the new drawing has a drawing part and a second text, its own texts and pin name differ
        let mut new = device(vec![Part::Frame { id: 1, outline: None }, Part::Symbol { id: 2, outline: None }, text(3, "tag", "-X?"), text(4, "type", "t"), pin(5, "1", [10.0, 20.0])]);
        new.symbol = "NEW".into();
        new.placement = None;
        new.article = String::new();
        let mut next = 40;
        let drawn = drawn_as(&old, new, &mut next);
        let ids: Vec<u32> = drawn.parts.iter().map(Part::id).collect();
        assert_eq!(ids, vec![40, 41, 42, 43, 44], "new ids in drawing order");
        assert_eq!(next, 45);
        assert_eq!((drawn.id, drawn.placement, drawn.master, drawn.article.as_str(), drawn.symbol.as_str()), (40, Some(7), Some(3), "A-1", "NEW"));
        assert!(matches!(&drawn.parts[2], Part::Text { text, .. } if text == "-X1"));
        assert!(matches!(&drawn.parts[3], Part::Text { text, .. } if text == "t"), "a text the old one lacked stays as drawn");
        assert!(matches!(&drawn.parts[4], Part::Pin { name, .. } if name == "3"));
    }

    #[test]
    fn links_between_ports_follow_the_ids() {
        let port = |id: u32, side: bool, link: u32| Part::Port { id, at: [0.0, 0.0], side, link: Some(link), label: None, outline: None };
        let old = device(vec![Part::Frame { id: 10, outline: None }, port(11, true, 12), port(12, false, 11)]);
        let new = device(vec![Part::Frame { id: 1, outline: None }, port(2, true, 3), port(3, false, 2)]);
        let drawn = drawn_as(&old, new, &mut 50);
        assert!(matches!(drawn.parts[1], Part::Port { id: 51, link: Some(52), .. }));
        assert!(matches!(drawn.parts[2], Part::Port { id: 52, link: Some(51), .. }));
    }

    #[test]
    fn pins_count_as_the_same_only_where_they_lie_at_the_same_places() {
        let a = device(vec![pin(1, "1", [10.0, 20.0]), pin(2, "2", [10.0, 0.0])]);
        let b = device(vec![pin(1, "1", [10.004, 20.0]), pin(2, "2", [10.0, 0.0])]);
        let c = device(vec![pin(1, "1", [12.0, 20.0]), pin(2, "2", [10.0, 0.0])]);
        let d = device(vec![pin(1, "1", [10.0, 20.0])]);
        assert!(same_ends(&a, &b));
        assert!(!same_ends(&a, &c) && !same_ends(&a, &d));
    }
}
