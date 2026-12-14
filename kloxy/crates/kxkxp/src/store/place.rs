//! Placing a symbol: the store decides tag, main symbol and terminal number by the rules of the model
//! (`kxmodel::placing`), a symbol reader plugged in by the layer that knows the symbol's format makes the device, and the
//! store keeps the sheet, the cut wires and the register. A contact goes to the coil of its tag, a view to the device of
//! its tag.

use super::text::{put_part_text, refresh_outline, shown_tag};
use super::{location, refused, Register};
use crate::file::{self, Device, Item, Part, PlacementRec, SheetFile};
use kxmodel::draw::Prim;
use kxmodel::edit::{EditError, Splice, Symbol, SymbolDef, Turn};
use kxmodel::graph::plan_break_wires;
use kxmodel::placing::{self, MainSymbol, SymbolKind};
use kxmodel::{DeviceId, Devices, PlacementId, Role, Sheet, P};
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
    /// the device on the sheet; none for a cabinet housing, which the sheet keeps as a work field
    pub device: Option<file::Device>,
    /// the items of the symbol that belong to no device (the work field of a housing and its tag), numbered from 1
    pub loose: Vec<Item>,
    pub placement: file::PlacementRec,
    pub symbol: file::SymbolRec,
}

/// The graphic a symbol without a device makes where it is placed: the outline of its drawing as the library draws it
/// and the definition the project keeps so it reads without libraries.
#[derive(Clone, Debug, PartialEq)]
pub struct MadeGraphic {
    pub frame: Option<file::Rect>,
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
    /// The graphic `def` makes at `at`; refused by a reader that places devices only.
    fn graphic(&self, _def: &SymbolDef, _at: P) -> Result<MadeGraphic, EditError> {
        Err(refused("Grafiksymbole setzen"))
    }
    /// The pin names of every contact slot of the library symbol `name`, in slot order; empty when it is not found.
    fn slot_pins(&self, name: &str) -> Vec<Vec<String>>;
    /// The drawing of `def` with its insertion point at `at`, mirrored when `mirror`, then turned `turn` quarter turns
    /// counter-clockwise.
    fn drawing(&self, def: &SymbolDef, at: P, turn: u8, mirror: bool) -> Vec<Prim>;
    /// How the drawing of `drawn` stands against that of `def` (two definitions of one symbol) as `(turn, mirror)`;
    /// `None` when no turn makes one the other.
    fn pose(&self, def: &SymbolDef, drawn: &SymbolDef) -> Option<(u8, bool)>;
}

/// What placing reads beside the sheet file: the model of the sheet and the register as they were before.
pub(super) struct Before<'a> {
    pub model: &'a Sheet,
    pub devices: &'a Devices,
    pub terminal_insert: placing::TerminalInsert,
}

/// The tag a device of `symbol` gets when it is placed without one; `None` for a graphic symbol.
pub(super) fn tag_of(before: &Before, reader: &dyn SymbolReader, symbol: &Symbol, rule: file::TagRule) -> Option<String> {
    let def = match symbol {
        Symbol::Named(n) => reader.find(n)?,
        Symbol::Defined(d) => d.clone(),
    };
    let kind = reader.kind(&def).ok().filter(|k| k.device)?;
    default_tag(&kind, before, rule)
}

/// The tag of a new device: a main device the next number of its letters, everything else the last tag of its letter on
/// the sheet.
fn default_tag(kind: &SymbolKind, before: &Before, rule: file::TagRule) -> Option<String> {
    if kind.role == Role::Main {
        let letters = kind.letters.as_deref()?;
        let n = placing::next_tag_number(before.devices.tagged().map(|t| t.tag()), letters);
        Some(if rule.prefix { format!("-{letters}{n}") } else { format!("{letters}{n}") })
    } else {
        placing::last_tag(before.model, kind.letter?).map(str::to_string)
    }
}

/// The number the pins of a new terminal at `at` take on the strip of its main symbol, or of the device of its tag, by the
/// company rule; the first of a strip is 1.
fn terminal_number(before: &Before, main: Option<MainSymbol>, part: bool, tag: Option<&str>, at: P) -> String {
    let strip = if part { main.and_then(|m| m.device) } else { tag.and_then(|t| before.devices.by_tag(t)).map(|d| d.id) };
    strip.map_or_else(|| "1".to_string(), |s| placing::new_terminal_number(before.model, before.devices, s, at, before.terminal_insert))
}

/// The device with its ids counted on from `next` in their order: its own, its parts' and the links between its ports.
pub(super) fn renumbered(mut d: file::Device, next: u32) -> file::Device {
    let mut ids: Vec<u32> = d.parts.iter().map(Part::id).chain([d.id]).collect();
    ids.sort_unstable();
    ids.dedup();
    let map: std::collections::HashMap<u32, u32> = ids.iter().enumerate().map(|(k, id)| (*id, next + k as u32)).collect();
    let at = |id: u32| map.get(&id).copied().unwrap_or(id);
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
fn cut_wires(f: &mut SheetFile, pins: &[P], keep: &[kxmodel::ElementId]) {
    let index: std::collections::HashMap<u32, usize> = f.items.iter().enumerate().map(|(k, i)| (i.id(), k)).collect();
    let lines: Vec<(usize, [f64; 4])> = f
        .head
        .order
        .iter()
        .filter_map(|id| index.get(id))
        .filter_map(|k| match &f.items[*k] {
            Item::Wire { id, a, b, .. } | Item::Line { id, a, b, .. } if !keep.contains(&kxmodel::ElementId::from_u32(*id)) => Some((*k, [a[0], a[1], b[0], b[1]])),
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

/// The parts of a device that show a pin name, in drawing order.
fn pin_texts(d: &mut Device) -> impl Iterator<Item = &mut Part> {
    d.parts.iter_mut().filter(|p| matches!(p, Part::Pin { label: Some(_), .. }) || matches!(p, Part::Text { field, .. } if field == "pin"))
}

/// Sets the text of every part of `field` without refitting its box, as a cross reference is written.
fn put_field(d: &mut Device, field: &str, text: &str) {
    for p in d.parts.iter_mut() {
        if let Part::Text { field: f, text: t, .. } = p {
            if f == field {
                *t = text.to_string();
            }
        }
    }
}

/// A new contact goes to the first coil of its tag with free slots of its type: the coil keeps it in those slots, the
/// contact takes the pin names of the slots from the coil's library symbol and shows where the coil is. Gives whether it
/// found a coil. `devices` is the register as the coils have their slots now.
pub(super) fn assign_contact(d: &mut Device, rec: &mut PlacementRec, reg: &mut Register, devices: &Devices, reader: &dyn SymbolReader, ctype: &str) -> bool {
    let Some(device) = rec.device else { return false };
    let Some((coil, taken)) = placing::coil_for(devices, PlacementId::from_i64(rec.id), DeviceId::from_i64(device), ctype, None) else { return false };
    let Some(c) = reg.placements.iter_mut().find(|p| p.id == coil.as_i64()) else { return false };
    for i in &taken {
        c.slots[*i].placement = Some(rec.id);
    }
    let lib = reader.slot_pins(&c.symbol);
    let pins: Vec<String> = taken.iter().flat_map(|i| lib.get(*i).cloned().unwrap_or_default()).collect();
    rec.master = Some(c.id);
    d.master = Some(c.id);
    for (p, n) in rec.pins.iter_mut().zip(&pins) {
        *p = n.trim().to_string();
    }
    for (p, n) in pin_texts(d).zip(&pins) {
        put_part_text(p, n);
    }
    put_field(d, "location", &format!("/{}", c.location));
    refresh_outline(d);
    true
}

/// The contacts in `reg.reassign` took another tag: each goes to a coil of its new device, as a new contact does.
pub(super) fn reassign_contacts(f: &mut SheetFile, reg: &mut Register, reader: Option<&dyn SymbolReader>) {
    for pid in std::mem::take(&mut reg.reassign) {
        reg.mirror = true;
        let Some(reader) = reader else { continue };
        let Some(Item::Device(d)) = f.items.iter_mut().find(|i| matches!(i, Item::Device(d) if d.placement == Some(pid))) else { continue };
        let Some(at) = reg.placements.iter().position(|p| p.id == pid) else { continue };
        let family = kxmodel::Family::new(d.family.clone());
        let Some(ctype) = placing::contact_type(&family) else { continue };
        let mut rec = reg.placements.remove(at);
        let devices = reg.devices();
        assign_contact(d, &mut rec, reg, &devices, reader, ctype);
        reg.placements.insert(at, rec);
    }
}

/// A new view goes to the main symbol of the device of its tag: it takes the texts 1 to 3 of it and shows its tag,
/// location and article.
pub(super) fn link_view(d: &mut Device, rec: &mut PlacementRec, reg: &Register, before: &Before, page: (&str, &str)) {
    let Some(device) = rec.device else { return };
    let Some(main) = before.devices.placements_of(DeviceId::from_i64(device)).find(|p| p.role == Role::Main && p.id.as_i64() != rec.id) else { return };
    show_main(d, rec, reg, main, page);
}

/// The view `rec` shows the main symbol `main` of its device: it takes the texts 1 to 3 of it and shows the tag, the
/// location and the article.
pub(super) fn show_main(d: &mut Device, rec: &mut PlacementRec, reg: &Register, main: &kxmodel::PlacementInfo, page: (&str, &str)) {
    let Some(device) = rec.device else { return };
    rec.master = Some(main.id.as_i64());
    d.master = rec.master;
    rec.texts.retain(|t| t.number > 3);
    rec.texts.extend((1..=3u8).map(|n| file::NumberedText { number: n, text: main.text(n).trim().to_string() }).filter(|t| !t.text.is_empty()));
    rec.texts.sort_by_key(|t| t.number);
    let tag = reg.devices.iter().find(|x| x.id == device).map(|x| shown_tag(reg.rule, &x.tag, &x.plant, &x.place, page.0, page.1).replace('\n', "")).unwrap_or_default();
    let at = if main.location.is_empty() { String::new() } else { format!("/{}", main.location) };
    let text = |n: u8| rec.texts.iter().find(|t| t.number == n).map(|t| t.text.clone()).unwrap_or_default();
    let mut article_done = false;
    for p in d.parts.iter_mut() {
        let Part::Text { field, text: t, .. } = p else { continue };
        let want = match field.as_str() {
            "tag" => tag.clone(),
            "location" => at.clone(),
            // the first type text shows the article, a further one something else
            "type" if !article_done => {
                article_done = true;
                main.article.clone()
            }
            "text1" => text(1),
            "text2" => text(2),
            "text3" => text(3),
            _ => continue,
        };
        if *t == want {
            continue;
        }
        // an emptied field keeps its box
        if want.is_empty() {
            t.clear();
            continue;
        }
        put_part_text(p, &want);
    }
    refresh_outline(d);
}

/// Writes the contact mirror of every coil on its sheet, as the register says (see [`placing::mirror_texts`]); gives how
/// many texts changed.
pub(super) fn refresh_mirrors(folder: &mut crate::Folder) -> usize {
    let devices = crate::model::devices(&folder.data);
    let coils: Vec<(u32, i64, Vec<String>)> =
        folder.data.placements.iter().filter(|p| !p.slots.is_empty()).map(|p| (p.sheet, p.id, placing::mirror_texts(&devices, PlacementId::from_i64(p.id)))).collect();
    let mut changed = 0;
    for (sheet, id, texts) in coils {
        let Ok(f) = folder.sheet(sheet) else { continue };
        for item in f.items.iter_mut() {
            let Item::Device(d) = item else { continue };
            if d.placement != Some(id) {
                continue;
            }
            let sources = d.parts.iter_mut().filter_map(|p| match p {
                Part::Text { field, text, .. } if field == "source" => Some(text),
                _ => None,
            });
            for (t, want) in sources.zip(&texts) {
                if t != want {
                    t.clone_from(want);
                    changed += 1;
                }
            }
        }
    }
    changed
}

/// The device to place, as [`Edit::Place`](kxmodel::edit::Edit::Place) names it.
pub(super) struct New<'a> {
    pub symbol: &'a Symbol,
    pub at: P,
    /// `None`: the tag by the rules
    pub tag: Option<&'a str>,
    pub turn: &'a [Turn],
    pub splice: &'a Splice,
}

/// Places a device: tag, terminal number and links by the rules, turned, then cut into the wires its pins lie on.
pub(super) fn place(f: &mut SheetFile, reg: &mut Register, before: &Before, reader: &dyn SymbolReader, wanted: &New) -> Result<(), EditError> {
    let New { symbol, at, tag, turn, splice } = *wanted;
    let def = match symbol {
        Symbol::Named(n) => reader.find(n).ok_or_else(|| EditError::NoSymbol(n.clone()))?,
        Symbol::Defined(d) => d.clone(),
    };
    let kind = reader.kind(&def)?;
    if !kind.device {
        return place_graphic(f, reg, reader, &def, at, turn);
    }
    let tag = tag.map(str::to_string).or_else(|| default_tag(&kind, before, reg.rule));
    let part = kind.role == Role::Part;
    let main = if part { placing::main_symbol(before.model, before.devices, &kind.family, at) } else { None };
    let number = kind.numbered.then(|| terminal_number(before, main, part, tag.as_deref(), at));
    // as in EWF: one above the highest placement of the project
    let id = reg.placements.iter().map(|p| p.id).max().unwrap_or(0) + 1;
    let made = reader.make(&def, at, id, &Written { tag: tag.clone(), pins: number })?;

    let mut device = made.device.map(|d| renumbered(d, f.head.next_id));
    // the definition the project keeps may be drawn turned: the new device stands against it as the library's drawing
    if let (Some(device), Some((kept, new))) = (device.as_mut(), reg.symbols.iter().find(|s| s.name == made.symbol.name).and_then(|k| k.definition().zip(made.symbol.definition()))) {
        (device.turn, device.mirror) = reader.pose(&kept, &new).unwrap_or((0, false));
    }
    for t in turn {
        if let Some(device) = device.as_mut() {
            super::turn::turn_alone(device, *t);
        }
    }
    let parts: Vec<u32> = device.iter().flat_map(|d| d.parts.iter().map(Part::id)).collect();
    let pins: Vec<P> = device.iter().flat_map(|d| d.parts.iter()).filter_map(|p| if let Part::Pin { at, .. } = p { Some(*at) } else { None }).collect();
    let (class, plant, place) = (device.as_ref().map_or(made.placement.class, |d| d.class), f.head.plant.clone(), f.head.place.clone());
    let mut next = parts.iter().chain(device.as_ref().map(|d| &d.id)).max().map_or(f.head.next_id, |m| m + 1);
    f.head.order.extend(&parts);
    // what is not part of a device follows the numbers of the device
    let mut loose = made.loose;
    let placement_id = id;
    for item in &mut loose {
        match item {
            Item::Table { id, .. } => *id = next,
            Item::DeviceText { id, placement, .. } => (*id, *placement) = (next, Some(placement_id)),
            _ => continue,
        }
        f.head.order.push(next);
        next += 1;
    }
    f.head.next_id = next;

    let mut rec = made.placement;
    rec.id = id;
    rec.sheet = f.head.id;
    rec.location = location(f, at[0]);
    rec.master = main.map(|m| m.placement.as_i64());
    let owner = match (main, &tag) {
        (Some(m), _) => m.device.map(|d| d.as_i64()).or(m.cable.map(|c| c.as_i64())),
        (None, Some(t)) => Some(super::text::device_for(reg, t.trim_start_matches(['-', '=', '+']), &plant, &place, class)),
        (None, None) => None,
    };
    super::set_owner(&mut rec, owner);
    // as in EWF: a linked symbol of a contact kind goes to its coil, of a device kind to the device
    if let (Role::Linked, Some(device)) = (kind.role, device.as_mut()) {
        if let Some(ctype) = placing::contact_type(&kind.family) {
            reg.mirror |= assign_contact(device, &mut rec, reg, before.devices, reader, ctype);
        } else if kind.family.as_str().contains("Ger") {
            link_view(device, &mut rec, reg, before, (&plant, &place));
        }
    }
    f.items.extend(device.map(Item::Device));
    f.items.extend(loose);
    if let Splice::Cut { keep } = splice {
        cut_wires(f, &pins, keep);
    }
    reg.placements.push(rec);
    reg.placements.sort_by_key(|p| p.id);
    reg.next_placement = reg.next_placement.max(id + 1);
    if !reg.symbols.iter().any(|s| s.name == made.symbol.name) {
        reg.symbols.push(made.symbol);
        reg.symbols.sort_by(|a, b| a.name.cmp(&b.name));
    }
    Ok(())
}

/// Places a symbol that is no device: a graphic with the pose it has against the definition the project keeps, turned.
fn place_graphic(f: &mut SheetFile, reg: &mut Register, reader: &dyn SymbolReader, def: &SymbolDef, at: P, turn: &[Turn]) -> Result<(), EditError> {
    let made = reader.graphic(def, at)?;
    // the definition the project keeps may be drawn turned: the new graphic stands against it as the library's drawing
    let (mut quarter, mut mirror) =
        reg.symbols.iter().find(|s| s.name == made.symbol.name).and_then(|k| k.definition().zip(made.symbol.definition())).and_then(|(kept, new)| reader.pose(&kept, &new)).unwrap_or((0, false));
    let mut frame = made.frame;
    for t in turn {
        super::turn::turn_graphic(at, &mut quarter, &mut mirror, &mut frame, *t);
    }
    let symbol = made.symbol.name.clone();
    super::add(f, |id| Item::Graphic { id, symbol, at, turn: quarter, mirror, frame, user_lock: false });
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
            user_lock: false,
        };
        let r = renumbered(d, 40);
        assert_eq!(r.id, 40);
        assert_eq!(r.parts.iter().map(Part::id).collect::<Vec<_>>(), vec![40, 41, 42, 43]);
        assert!(matches!(r.parts[2], Part::Port { link: Some(43), .. }) && matches!(r.parts[3], Part::Port { link: Some(42), .. }));
    }
}
