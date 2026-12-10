//! Placing a symbol: the store decides tag, main symbol and terminal number by the rules of the model
//! (`kxmodel::placing`), a symbol reader plugged in by the layer that knows the symbol's format makes the device, and the
//! store keeps the sheet, the cut wires and the register.

use super::{location, refused, Register};
use crate::file::{self, Item, Part, SheetFile};
use kxmodel::edit::{EditError, Symbol, SymbolDef};
use kxmodel::graph::plan_break_wires;
use kxmodel::placing::{self, MainSymbol, SymbolKind};
use kxmodel::{Devices, Role, Sheet, P};
use std::sync::Arc;

/// What placing writes into the symbol (`None` keeps the definition's).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Written {
    pub tag: Option<String>,
    pub pins: Option<String>,
}

/// The device a symbol makes where it is placed: the device with its parts (ids from 1 in drawing order), what the
/// register keeps of it (without sheet, location, device and main symbol, which the store decides), and the definition
/// the project keeps so it reads without libraries.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    pub device: file::Device,
    pub placement: file::PlacementRec,
    pub symbol: file::SymbolRec,
}

/// Reads symbol definitions for placing; the layer that knows their format plugs it into the store.
pub trait SymbolReader: Send + Sync {
    /// The definition named `name` in the libraries.
    fn find(&self, name: &str) -> Option<Arc<SymbolDef>>;
    /// What the symbol of `def` is.
    fn kind(&self, def: &SymbolDef) -> Result<SymbolKind, EditError>;
    /// The device `def` makes at `at` as placement `placement`, with `written` written in.
    fn make(&self, def: &SymbolDef, at: P, placement: i64, written: &Written) -> Result<Made, EditError>;
}

/// What placing reads beside the sheet file: the model of the sheet and the register as they were before.
pub(super) struct Before<'a> {
    pub model: &'a Sheet,
    pub devices: &'a Devices,
}

/// The tag of a new device: a main device the next number of its letters, everything else the last tag of its letter on
/// the sheet.
fn default_tag(kind: &SymbolKind, before: &Before, rule: file::TagRule) -> Option<String> {
    if kind.role == Role::Main {
        let letters = kind.letters.as_deref()?;
        let n = placing::next_tag_number(before.devices.devices().iter().map(|d| d.tag.as_str()), letters);
        Some(if rule.prefix { format!("-{letters}{n}") } else { format!("{letters}{n}") })
    } else {
        placing::last_tag(before.model, kind.letter?).map(str::to_string)
    }
}

/// The number the pins of a new terminal take: the next on the strip of its main symbol, or of the device of its tag.
fn terminal_number(before: &Before, main: Option<MainSymbol>, part: bool, tag: Option<&str>) -> i64 {
    let strip = if part { main.and_then(|m| m.device) } else { tag.and_then(|t| before.devices.by_tag(t)).map(|d| d.id) };
    strip.map_or(1, |s| placing::next_terminal_number(before.devices, s))
}

/// The device with its ids counted on from `next`: its own, its parts' and the links between its ports.
fn renumbered(mut d: file::Device, next: u32) -> file::Device {
    let at = |id: u32| id - 1 + next;
    d.id = at(d.id);
    for p in d.parts.iter_mut() {
        match p {
            Part::Frame { id, .. } | Part::Symbol { id, .. } | Part::Text { id, .. } | Part::Pin { id, .. } | Part::Other { id, .. } => *id = at(*id),
            Part::Port { id, link, .. } => {
                *id = at(*id);
                *link = link.map(at);
            }
        }
    }
    d
}

/// Cuts the wires and lines two pins of the new device lie inside: the first part stays the element, the second is new.
fn cut_wires(f: &mut SheetFile, pins: &[P]) {
    let index: std::collections::HashMap<u32, usize> = f.items.iter().enumerate().map(|(k, i)| (i.id(), k)).collect();
    let lines: Vec<(usize, [f64; 4])> = f
        .head
        .order
        .iter()
        .filter_map(|id| index.get(id))
        .filter_map(|k| match &f.items[*k] {
            Item::Wire { a, b, .. } | Item::Line { a, b, .. } => Some((*k, [a[0], a[1], b[0], b[1]])),
            _ => None,
        })
        .collect();
    for cut in plan_break_wires(lines, pins) {
        let ends = |v: [f64; 4]| ([v[0], v[1]], [v[2], v[3]]);
        let mut second = f.items[cut.idx].clone();
        for (item, (a2, b2)) in [(&mut f.items[cut.idx], ends(cut.first)), (&mut second, ends(cut.second))] {
            match item {
                Item::Wire { a, b, .. } => (*a, *b) = (a2, b2),
                Item::Line { a, b, outline, .. } => {
                    (*a, *b) = (a2, b2);
                    *outline = Some(super::corners(a2, b2));
                }
                _ => {}
            }
        }
        super::add(f, |id| {
            match &mut second {
                Item::Wire { id: x, .. } | Item::Line { id: x, .. } => *x = id,
                _ => {}
            }
            second
        });
    }
}

/// Places `symbol` at `at` with tag `tag` (`None`: the tag by the rules).
pub(super) fn place(f: &mut SheetFile, reg: &mut Register, before: &Before, reader: &dyn SymbolReader, symbol: &Symbol, at: P, tag: Option<&str>) -> Result<(), EditError> {
    let def = match symbol {
        Symbol::Named(n) => reader.find(n).ok_or_else(|| EditError::NoSymbol(n.clone()))?,
        Symbol::Defined(d) => d.clone(),
    };
    let kind = reader.kind(&def)?;
    if !kind.device {
        return Err(refused("Grafiksymbole setzen"));
    }
    if matches!(kind.role, Role::Linked | Role::LinkedPart) {
        return Err(refused("Kontakte und Ansichten setzen"));
    }
    let tag = tag.map(str::to_string).or_else(|| default_tag(&kind, before, reg.rule));
    let part = kind.role == Role::Part;
    let main = if part { placing::main_symbol(before.model, before.devices, &kind.family, at) } else { None };
    let number = kind.numbered.then(|| terminal_number(before, main, part, tag.as_deref()));
    // as in EWF: one above the highest placement of the project
    let id = reg.placements.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let made = reader.make(&def, at, id, &Written { tag: tag.clone(), pins: number.map(|n| n.to_string()) })?;

    let device = renumbered(made.device, f.head.next_id);
    let parts: Vec<u32> = device.parts.iter().map(Part::id).collect();
    let pins: Vec<P> = device.parts.iter().filter_map(|p| if let Part::Pin { at, .. } = p { Some(*at) } else { None }).collect();
    let (class, plant, place) = (device.class, f.head.plant.clone(), f.head.place.clone());
    f.head.next_id = parts.iter().chain([&device.id]).max().map_or(f.head.next_id, |m| m + 1);
    f.head.order.extend(&parts);
    f.items.push(Item::Device(device));
    cut_wires(f, &pins);

    let mut rec = made.placement;
    rec.id = id;
    rec.sheet = f.head.id;
    rec.location = location(f, at[0]);
    rec.master = main.map(|m| m.placement.as_i64());
    rec.device = match (main, &tag) {
        (Some(m), _) => m.device.map(|d| d.as_i64()),
        (None, Some(t)) => Some(super::text::device_for(reg, t.trim_start_matches(['-', '=', '+']), &plant, &place, class)),
        (None, None) => None,
    };
    reg.placements.push(rec);
    reg.placements.sort_by_key(|p| p.id);
    reg.next_placement = reg.next_placement.max(id + 1);
    if !reg.symbols.iter().any(|s| s.name == made.symbol.name) {
        reg.symbols.push(made.symbol);
        reg.symbols.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(id: u32) -> Part {
        Part::Text { id, field: "tag".into(), text: "-K1".into(), at: None, look: super::super::text_look(3.5), outline: None }
    }

    #[test]
    fn a_made_device_takes_the_next_ids_of_the_sheet_with_its_links() {
        let d = file::Device {
            id: 1,
            placement: Some(4),
            master: None,
            symbol: "X".into(),
            article: String::new(),
            class: file::Class::Terminal,
            role: file::Role::Main,
            family: "Kle_X".into(),
            at: [0.0, 0.0],
            turn: 0,
            mirror: false,
            outline: None,
            frame: None,
            locked: false,
            parts: vec![
                Part::Frame { id: 1, outline: None },
                text(2),
                Part::Port { id: 3, at: [0.0, 0.0], side: true, link: Some(4), label: None, outline: None },
                Part::Port { id: 4, at: [0.0, 0.0], side: false, link: Some(3), label: None, outline: None },
            ],
        };
        let r = renumbered(d, 40);
        assert_eq!(r.id, 40);
        assert_eq!(r.parts.iter().map(Part::id).collect::<Vec<_>>(), vec![40, 41, 42, 43]);
        assert!(matches!(r.parts[2], Part::Port { link: Some(43), .. }) && matches!(r.parts[3], Part::Port { link: Some(42), .. }));
    }
}
