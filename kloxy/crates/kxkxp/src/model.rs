//! The model of a kloxy sheet and the device register of the project, built from the files. Devices are the groups of
//! parts, in drawing order; locked groups and locked elements are the form; conductors and nets follow from the
//! geometry by the same rules as for every format (`kxmodel::graph`); potentials and conductor attributes come from the
//! wire pieces that carry them.

use crate::file::{self, Item, Part, ProjectData, SheetFile};
use crate::map;
use kxmodel::{
    DevPart, DevText, Device, DeviceId, Devices, ElementId, FormItem, FormKind, FreeText, Graphic, Junction, Pin, Placement, PlacementId, PlacementInfo, Shape, ShapeKind, Sheet, SheetId, Table, What,
    Wire,
};
use std::collections::HashMap;

fn e(n: u32) -> ElementId {
    ElementId::from_u32(n)
}

fn text_of(look: &file::TextLook, id: u32, field: kxmodel::Field, text: &str, at: Option<file::P>, placement: Option<i64>) -> DevText {
    DevText {
        id: e(id),
        field,
        text: text.to_string(),
        size: look.size_pt,
        bold: look.bold,
        font: look.font.clone(),
        placement: placement.map(PlacementId::from_i64),
        align: look.align.map(map::align),
        at,
    }
}

/// The placement a device group shows on the sheet.
fn placement(d: &file::Device) -> Placement {
    let mut pins = Vec::new();
    let mut texts = Vec::new();
    for p in &d.parts {
        match p {
            Part::Text { id, field, text, at, look, .. } => {
                let field = map::field(field);
                // a contact mirror text belongs to a slot of the coil, not to its placement
                let placement = d.placement.filter(|_| field != kxmodel::Field::Source);
                texts.push(text_of(look, *id, field, text, *at, placement));
            }
            Part::Pin { id, name, at, label, .. } => {
                pins.push(Pin { id: e(*id), name: name.clone(), at: *at });
                if let Some(l) = label {
                    texts.push(text_of(&l.look, *id, kxmodel::Field::Pin, &l.text, l.at, d.placement));
                }
            }
            Part::Port { id, label: Some(l), .. } => texts.push(text_of(&l.look, *id, kxmodel::Field::Point, &l.text, l.at, d.placement)),
            _ => {}
        }
    }
    let symbol = d.parts.iter().find_map(|p| matches!(p, Part::Symbol { .. }).then(|| p.id())).unwrap_or(d.id);
    Placement {
        id: e(d.id),
        members: d.parts.iter().map(|p| e(p.id())).collect(),
        symbol: e(symbol),
        symbol_name: kxmodel::scale::split_name(&d.symbol).0.to_string(),
        scale: kxmodel::scale::split_name(&d.symbol).1,
        article: d.article.clone(),
        class: map::class(d.class),
        role: map::role(d.role),
        family: kxmodel::Family::new(d.family.as_str()),
        at: d.at,
        bbox: d.outline,
        frame: d.frame,
        placement: d.placement.map(PlacementId::from_i64),
        master: d.master.map(PlacementId::from_i64),
        pins,
        texts,
    }
}

/// The text a part shows, as the form lists it.
fn part_text(p: &Part) -> Option<String> {
    match p {
        Part::Text { text, .. } => Some(text.clone()),
        Part::Pin { label: Some(l), .. } | Part::Port { label: Some(l), .. } => Some(l.text.clone()),
        _ => None,
    }
}

/// What a part is in its device.
fn dev_part(p: &Part, symbol: ElementId, first: u32, last: u32) -> DevPart {
    match p {
        _ if e(p.id()) == symbol => DevPart::Symbol,
        Part::Text { field, .. } => DevPart::Text(map::field(field)),
        Part::Pin { label: Some(_), .. } => DevPart::Text(kxmodel::Field::Pin),
        Part::Port { label: Some(_), .. } => DevPart::Text(kxmodel::Field::Point),
        _ if p.id() == first || p.id() == last => DevPart::Frame,
        _ => DevPart::Other,
    }
}

/// The elements the user locked: the item itself, a locked device with all its parts.
fn user_locked(f: &SheetFile) -> std::collections::HashSet<ElementId> {
    let mut out = std::collections::HashSet::new();
    for item in &f.items {
        match item {
            Item::Device(d) if d.user_lock => out.extend(d.parts.iter().map(|p| e(p.id()))),
            Item::Wire { id, user_lock: true, .. }
            | Item::Line { id, user_lock: true, .. }
            | Item::Junction { id, user_lock: true, .. }
            | Item::Text { id, user_lock: true, .. }
            | Item::Shape { id, user_lock: true, .. }
            | Item::Graphic { id, user_lock: true, .. }
            | Item::DeviceText { id, user_lock: true, .. } => {
                out.insert(e(*id));
            }
            _ => {}
        }
    }
    out
}

/// The model of a sheet file.
pub fn sheet(f: &SheetFile, data: &ProjectData) -> Sheet {
    let mut s = layout(f);
    crate::nets::apply(&mut s, f, data);
    infer(s)
}

pub(crate) fn infer(mut s: Sheet) -> Sheet {
    // estimated values follow the drawing, as when read from EWF; set or stored ones stay
    if s.kind.origin == kxmodel::Origin::Estimated {
        s.kind = s.estimated_kind();
    }
    if s.terminal_line.is_none_or(|k| k.origin == kxmodel::Origin::Estimated) {
        s.terminal_line = s.estimated_terminal_line();
    }
    if s.bands.as_ref().is_none_or(|k| k.origin == kxmodel::Origin::Estimated) {
        s.bands = s.estimated_bands();
    }
    s
}

/// Geometry and placement information before connectivity and inferred layout are derived.
pub(crate) fn layout(f: &SheetFile) -> Sheet {
    let h = &f.head;
    let order: Vec<ElementId> = h.order.iter().map(|i| e(*i)).collect();
    let mut s = Sheet {
        id: SheetId::from_u32(h.id),
        next_id: e(h.next_id),
        header: map::header(&h.header),
        kind: map::known(&h.kind, |k| map::sheet_kind(*k)),
        terminal_line: h.terminal_line_pt.as_ref().map(|k| map::known(k, |x| *x)),
        bands: h.bands.as_ref().map(|k| map::known(k, map::bands)),
        wire_origin: map::origin(h.wire_origin),
        what: vec![What::Other; order.len()],
        ..Default::default()
    };
    s.set_order(order.clone());
    let pos = |id: u32| s.pos_of(e(id));

    // device groups in drawing order of their first part
    let mut groups: Vec<&file::Device> = f.items.iter().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }).collect();
    groups.sort_by_key(|d| (pos(d.id), d.id));
    // owner of every part: the group and the part
    let mut part_of: HashMap<u32, (&file::Device, &Part)> = HashMap::new();
    for d in &groups {
        for p in &d.parts {
            part_of.insert(p.id(), (d, p));
        }
    }
    let mut whats: Vec<(ElementId, What)> = Vec::new();
    for d in &groups {
        let pl = placement(d);
        if d.locked {
            s.locked_devices.push(pl);
            continue;
        }
        let dev = s.devices.len();
        let (first, last) = (d.parts.first().map(Part::id).unwrap_or(d.id), d.parts.last().map(Part::id).unwrap_or(d.id));
        for p in &d.parts {
            whats.push((e(p.id()), What::Device { dev, part: dev_part(p, pl.symbol, first, last) }));
        }
        s.devices.push(pl);
    }

    let items: HashMap<u32, &Item> = f.items.iter().filter(|i| !matches!(i, Item::Device(_))).map(|i| (i.id(), i)).collect();
    for id in &h.order {
        if let Some((d, p)) = part_of.get(id) {
            if d.locked {
                s.form.push(e(*id));
                if let Some(b) = p.outline() {
                    s.form_boxes.push(b);
                }
                s.form_items.push(FormItem { id: e(*id), kind: FormKind::Other, text: part_text(p), bbox: p.outline() });
                whats.push((e(*id), What::Form));
            }
            continue;
        }
        let Some(item) = items.get(id) else { continue };
        let what = match item {
            Item::Form { form, text, outline, .. } => {
                s.form.push(e(*id));
                if let Some(b) = outline {
                    s.form_boxes.push(*b);
                }
                s.form_items.push(FormItem { id: e(*id), kind: map::form_kind(form), text: text.clone(), bbox: *outline });
                What::Form
            }
            Item::Table { table, first, rows, filled, place, locked, outline, .. } => {
                s.tables.push(Table { id: e(*id), kind: map::table_kind(*table), first: *first, rows: *rows, filled: *filled, place: place.clone() });
                if *locked {
                    s.form.push(e(*id));
                    if let Some(b) = outline {
                        s.form_boxes.push(*b);
                    }
                    s.form_items.push(FormItem { id: e(*id), kind: FormKind::Other, text: None, bbox: *outline });
                    What::Form
                } else {
                    What::Table
                }
            }
            Item::Wire { a, b, stroke, .. } => {
                s.wires.push(Wire { id: e(*id), a: *a, b: *b, width: stroke.width_pt });
                What::Wire(s.wires.len() - 1)
            }
            Item::Line { a, b, outline, .. } => {
                s.shapes.push(Shape { id: e(*id), kind: ShapeKind::Line, bbox: *outline, ends: Some((*a, *b)), points: vec![], filled: false });
                What::Line(s.shapes.len() - 1)
            }
            Item::Junction { at, .. } => {
                s.junctions.push(Junction { id: e(*id), at: *at });
                What::Junction(s.junctions.len() - 1)
            }
            Item::Text { at, text, look, placement, .. } => {
                s.texts.push(FreeText { id: e(*id), text: text.clone(), at: *at, size: look.size_pt, bold: look.bold, font: look.font.clone(), placement: placement.map(PlacementId::from_i64) });
                What::Text(s.texts.len() - 1)
            }
            Item::DeviceText { field, text, at, look, placement, .. } => {
                s.loose_texts.push(text_of(look, *id, map::field(field), text, *at, *placement));
                What::Loose(s.loose_texts.len() - 1)
            }
            Item::Shape { figure, fill, outline, .. } => {
                let filled = *fill != file::Fill::None;
                let (kind, ends, points) = match figure {
                    file::Figure::Rect { .. } => (ShapeKind::Rect, None, vec![]),
                    file::Figure::RoundRect { .. } => (ShapeKind::RoundRect, None, vec![]),
                    file::Figure::Oval { .. } => (ShapeKind::Oval, None, vec![]),
                    file::Figure::Arc { .. } => (ShapeKind::Arc, None, vec![]),
                    file::Figure::Polygon { points } => (ShapeKind::Poly, None, points.clone()),
                    file::Figure::Arrow { from, to } => (ShapeKind::Arrow, Some((*from, *to)), vec![]),
                };
                s.shapes.push(Shape { id: e(*id), kind, bbox: *outline, ends, points, filled });
                What::Shape(s.shapes.len() - 1)
            }
            Item::Graphic { symbol, at, frame, .. } => {
                s.graphics.push(Graphic { id: e(*id), symbol_name: symbol.clone(), at: *at, frame: *frame });
                What::Graphic(s.graphics.len() - 1)
            }
            Item::Device(_) | Item::Other { .. } => What::Other,
        };
        whats.push((e(*id), what));
    }
    for (id, what) in whats {
        if let Some(p) = s.pos_of(id) {
            s.what[p] = what;
        }
    }
    s.user_locked = user_locked(f);
    s.form.sort();
    s
}

/// The device register of the project: devices and placements, each placement on the sheet number its sheet has now.
pub fn devices(data: &ProjectData) -> Devices {
    let numbers: HashMap<u32, i64> = data.project.sheets.iter().map(|s| (s.id, s.number)).collect();
    register(&numbers, &data.devices, &data.cables, &data.placements)
}

/// The device register of `devices`, `cables` and `placements`; `numbers` gives the sheet number of a sheet id.
pub(crate) fn register(numbers: &HashMap<u32, i64>, devices: &[crate::file::DeviceRec], cables: &[crate::file::CableRec], placements: &[crate::file::PlacementRec]) -> Devices {
    let devices = devices
        .iter()
        .map(|d| Device { id: DeviceId::from_i64(d.id), tag: d.tag.clone(), class: map::class(d.class), plant: d.plant.clone(), place: d.place.clone(), placements: Vec::new() })
        .collect();
    let placements = placements
        .iter()
        .map(|p| PlacementInfo {
            id: PlacementId::from_i64(p.id),
            device: p.device.map(DeviceId::from_i64),
            cable: p.cable.map(kxmodel::CableId::from_i64),
            page: numbers.get(&p.sheet).copied().unwrap_or(0),
            location: p.location.clone(),
            class: map::class(p.class),
            role: map::role(p.role),
            letter: p.letter.clone(),
            symbol: p.symbol.clone(),
            name: p.title.clone(),
            article: p.article.clone(),
            pins: p.pins.clone(),
            master: p.master.map(PlacementId::from_i64),
            partner: p.partner.map(PlacementId::from_i64),
            slots: p.slots.iter().map(|s| (s.kind.clone(), s.placement.map(PlacementId::from_i64))).collect(),
            texts: p.texts.iter().map(|t| (t.number, t.text.clone())).collect(),
            card: p.card.map(PlacementId::from_i64),
            terminal: p.terminal.as_ref().map(|k| map::known(k, |t| map::terminal(*t))),
            channel: p.channel.as_ref().map(map::channel),
        })
        .collect();
    let cables = cables
        .iter()
        .map(|c| kxmodel::Cable {
            id: kxmodel::CableId::from_i64(c.id),
            tag: c.tag.clone(),
            plant: c.plant.clone(),
            place: c.place.clone(),
            attrs: map::cable_attrs(c),
            cores: map::cores(c),
            placements: Vec::new(),
        })
        .collect();
    Devices::new(devices, cables, placements)
}
