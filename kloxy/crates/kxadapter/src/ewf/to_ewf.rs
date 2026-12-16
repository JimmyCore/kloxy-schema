//! Converting a kloxy schematic into an EWF project: a new project with one sheet per kloxy sheet, every element written
//! through model operations. The form (frame, title block) comes from the company form; what EWF cannot hold is named
//! in the report.

use super::Losses;
use crate::Report;
use kxewf::session::Session;
use kxkxp::file::{self, Item, Part, ProjectData, SheetFile};
use kxkxp::{map, Folder};
use kxmodel::edit::{self, Applied, Edit, Figure, Look, Splice, Store, Symbol, SymbolDef, Turn, Wires};
use kxmodel::{DeviceId, ElementId, Field, Placement, PlacementId, SheetId, P};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

/// Two lengths in pt that are the same point on a sheet.
fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.06
}

fn near_pt(a: P, b: P) -> bool {
    near(a[0], b[0]) && near(a[1], b[1])
}

fn near_rect(a: Option<file::Rect>, b: Option<file::Rect>) -> bool {
    match (a, b) {
        (Some(a), Some(b)) => a.iter().zip(&b).all(|(x, y)| near(*x, *y)),
        (None, None) => true,
        _ => false,
    }
}

/// The pins of a device as the file has them, in the order of the symbol.
fn pins_of(d: &file::Device) -> Vec<&Part> {
    d.parts.iter().filter(|p| matches!(p, Part::Pin { .. })).collect()
}

/// Does the placed device stand like the one in the file: its pins and the frame of its drawing.
fn same_pose(placed: &Placement, d: &file::Device) -> bool {
    let want = pins_of(d);
    want.len() == placed.pins.len() && want.iter().zip(&placed.pins).all(|(w, p)| matches!(w, Part::Pin { at, .. } if near_pt(*at, p.at))) && near_rect(placed.frame, d.frame)
}

/// The records of the register by id, for the lookups while writing: tag, plant and place of every device and cable.
struct Register<'a> {
    placements: HashMap<i64, &'a file::PlacementRec>,
    tags: HashMap<i64, Tagged<'a>>,
}

/// Tag, plant and place of a device or cable record.
struct Tagged<'a> {
    tag: &'a str,
    plant: &'a str,
    place: &'a str,
}

impl<'a> Register<'a> {
    fn of(data: &'a ProjectData) -> Register<'a> {
        Register::from(&data.placements, &data.devices, &data.cables)
    }

    fn from(placements: &'a [file::PlacementRec], devices: &'a [file::DeviceRec], cables: &'a [file::CableRec]) -> Register<'a> {
        let devices = devices.iter().map(|d| (d.id, Tagged { tag: &d.tag, plant: &d.plant, place: &d.place }));
        let cables = cables.iter().map(|c| (c.id, Tagged { tag: &c.tag, plant: &c.plant, place: &c.place }));
        Register { placements: placements.iter().map(|p| (p.id, p)).collect(), tags: devices.chain(cables).collect() }
    }

    /// The device or cable a placement belongs to.
    fn device_of(&self, placement: Option<i64>) -> Option<&Tagged<'a>> {
        let p = self.placements.get(&placement?)?;
        self.tags.get(&p.device.or(p.cable)?)
    }
}

/// A channel row of a PLC card or a box showing a channel.
fn is_channel(p: &file::PlacementRec) -> bool {
    (p.class == file::Class::PlcModule && p.role == file::Role::LinkedPart && p.card.is_some()) || (p.class == file::Class::PlcChannel && p.role == file::Role::Linked)
}

struct Builder<'a> {
    s: Session,
    register: Register<'a>,
    defs: HashMap<&'a str, Arc<SymbolDef>>,
    /// views of a device on another sheet: sheet, the view, the tag of the device
    links: Vec<(SheetId, ElementId, String)>,
    lost: Losses,
    elements: usize,
    devices: usize,
    used: std::collections::BTreeSet<&'a str>,
    /// the symbol of the new project every symbol of the kloxy project became, by id
    placed: HashMap<i64, PlacementId>,
    /// PLC channel rows and boxes: sheet, the element placed and the placement of the data it stands for
    channels: Vec<(SheetId, ElementId, &'a file::PlacementRec)>,
    /// the housings of the cabinet views: they are placed with the views, not with the items of their sheet
    housings: HashSet<i64>,
}

impl<'a> Builder<'a> {
    /// Applies an operation; a refusal is counted as lost under its message.
    fn apply(&mut self, edit: Edit) -> Option<Applied> {
        match self.s.apply(&edit) {
            Ok(a) => Some(a),
            Err(e) => {
                self.lost.add(&e.to_string());
                None
            }
        }
    }

    fn model(&self, num: i64) -> Option<Arc<kxmodel::Sheet>> {
        self.s.model(num)
    }

    /// Sets the properties of the look of a text that differ from what it has.
    fn restyle_text(&mut self, num: i64, sheet: SheetId, id: ElementId, want: &file::TextLook) {
        let want = map::text_look(want);
        let have = self.s.appearance(num, id).and_then(|a| a.text).unwrap_or(edit::TextLook {
            size: 0.0,
            font: String::new(),
            bold: false,
            italic: false,
            color: edit::Rgb::default(),
            align: None,
            turn: 0.0,
            line: 1.0,
            spacing: 0.0,
        });
        if !near(have.turn, want.turn) || !near(have.line, want.line) || !near(have.spacing, want.spacing) {
            self.lost.add("Drehung, Zeilen- oder Zeichenabstand eines Texts");
        }
        let mut looks = Vec::new();
        if !near(have.size, want.size) {
            looks.push(Look::TextSize(want.size));
        }
        if !want.font.is_empty() && have.font != want.font {
            looks.push(Look::Font(want.font.clone()));
        }
        if have.bold != want.bold {
            looks.push(Look::Bold(want.bold));
        }
        if have.italic != want.italic {
            looks.push(Look::Italic(want.italic));
        }
        if have.color != want.color {
            looks.push(Look::TextColor(want.color));
        }
        if want.align.is_some() && have.align != want.align {
            looks.extend(want.align.map(Look::Align));
        }
        for look in looks {
            self.apply(Edit::Restyle { sheet, ids: vec![id], look });
        }
    }

    /// Turns the placed device until it stands like the one in the file: the four turns, then the same mirrored.
    fn pose(&mut self, num: i64, sheet: SheetId, first: ElementId, d: &file::Device) {
        let stands = |b: &Builder| b.model(num).and_then(|m| m.device_of(first).map(|p| same_pose(p, d))).unwrap_or(false);
        if stands(self) {
            return;
        }
        for mirrored in [false, true] {
            if mirrored {
                self.apply(Edit::Turn { sheet, ids: vec![first], turn: Turn::MirrorX });
                if stands(self) {
                    return;
                }
            }
            for _ in 0..3 {
                self.apply(Edit::Turn { sheet, ids: vec![first], turn: Turn::Left });
                if stands(self) {
                    return;
                }
            }
            self.apply(Edit::Turn { sheet, ids: vec![first], turn: Turn::Left });
        }
        // no turn fits: back to the symbol as drawn
        self.apply(Edit::Turn { sheet, ids: vec![first], turn: Turn::MirrorX });
        self.lost.add("Lage eines Geräts, die EWF nicht nachbildet");
    }

    /// Seats the channel rows at their cards and links the boxes with their rows, now that every placement is there.
    fn link_channels(&mut self) {
        for (sheet, view, rec) in std::mem::take(&mut self.channels) {
            if rec.class == file::Class::PlcChannel {
                let row = rec.master.and_then(|m| self.placed.get(&m)).copied();
                if row.is_some() {
                    self.apply(Edit::LinkChannel { sheet, view, row });
                }
            } else if let Some(card) = rec.card.and_then(|c| self.placed.get(&c)).copied() {
                let address = rec.channel.as_ref().and_then(|c| c.address.as_ref()).map(|a| a.value.trim().to_string()).unwrap_or_default();
                let index = address.chars().rev().take_while(|c| c.is_ascii_digit()).collect::<String>().chars().rev().collect::<String>().parse().unwrap_or(0);
                self.apply(Edit::SeatChannel { sheet, row: view, card, index, address, pins: rec.pins.clone() });
            }
        }
    }

    /// The tag of the device whose main symbol a placement is a view of.
    fn tag_of_master(&self, d: &file::Device) -> Option<String> {
        self.register.device_of(d.master).map(|x| x.tag.to_string())
    }

    /// Makes the views of devices and cables views, now that every main symbol is there.
    fn link_views(&mut self) {
        for (sheet, view, tag) in std::mem::take(&mut self.links) {
            let to = self.s.devices().tagged().find(|d| d.tag() == tag).map(|d| d.id());
            match to {
                Some(to) => {
                    self.apply(Edit::Link { sheet, view, to });
                }
                None => self.lost.add("Darstellung eines Geräts, dessen Hauptsymbol fehlt"),
            }
        }
    }

    /// The definition `drawn` of a symbol at `percent` as plain size: the one the project keeps under `base`, else the drawn
    /// one scaled back. A symbol that cannot be scaled back is placed as drawn (the size is lost).
    fn plain_of(&mut self, base: &str, drawn: &Arc<SymbolDef>, percent: u32) -> Arc<SymbolDef> {
        let plain = self.defs.get(base).cloned().or_else(|| match &drawn.body {
            edit::SymbolBody::Own(own) => Some(Arc::new(SymbolDef {
                name: base.to_string(),
                library: drawn.library.clone(),
                body: edit::SymbolBody::Own(Arc::new(kxmodel::scale::scaled(own, 1.0 / kxmodel::scale::factor(percent)))),
            })),
            edit::SymbolBody::Ewf(_) => None,
        });
        match plain.and_then(|p| kxewf::session::store::read_symbol(&p).ok().map(|f| (p, f))) {
            Some((p, file)) => {
                self.s.learn_symbol(base, &file);
                self.s.learn_symbol(&file.id(), &file);
                p
            }
            None => {
                self.lost.add("Grösse eines Geräts, die EWF nicht nachbildet");
                drawn.clone()
            }
        }
    }

    /// Places a device with its tag, article, texts and the pose it has in the file.
    fn device(&mut self, num: i64, sheet: SheetId, d: &'a file::Device) -> Option<ElementId> {
        let Some(drawn) = self.defs.get(d.symbol.as_str()).cloned() else {
            self.lost.add("Gerät ohne Symbolzeichnung");
            return None;
        };
        // a symbol drawn at another size is placed plain and then scaled
        let (base, percent) = kxmodel::scale::split_name(&d.symbol);
        let def = if percent == 100 { drawn.clone() } else { self.plain_of(base, &drawn, percent) };
        let scale_after = def.name != drawn.name;
        let tag = d.parts.iter().find_map(|p| match p {
            Part::Text { field, text, .. } if field == "tag" && !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        });
        let placed = self.apply(Edit::Place { sheet, symbol: Symbol::Defined(def), at: d.at, tag, turn: vec![], splice: Splice::default() })?;
        let first = placed.new.first().copied()?;
        self.devices += 1;
        self.used.insert(d.symbol.as_str());
        let record = d.placement.and_then(|p| self.register.placements.get(&p).copied());
        if let Some(rec) = record.filter(|r| is_channel(r)) {
            self.channels.push((sheet, first, rec));
        }
        if let (file::Role::Linked, Some(tag), false) = (d.role, self.tag_of_master(d), record.is_some_and(is_channel)) {
            self.links.push((sheet, first, tag));
        }
        if scale_after {
            let scale = Edit::Scale { sheet, device: first, percent };
            self.apply(scale);
        }
        self.pose(num, sheet, first, d);

        // texts by field in order of appearance, pins and their names by position
        let m = self.model(num)?;
        let Some(now) = m.device_of(first) else {
            self.lost.add("Gerät, das nach dem Setzen nicht mehr da ist");
            return None;
        };
        if let (Some(from), Some(to)) = (d.placement, now.placement) {
            self.placed.insert(from, to);
        }
        let had_master = record.is_some_and(|p| p.master.is_some());
        if !had_master && now.placement.and_then(|p| self.s.devices().placement(p).and_then(|i| i.master)).is_some() {
            self.lost.add("Teilsymbol ohne Hauptsymbol (EWF hängt es beim Setzen an das nächste Hauptsymbol links)");
        }
        let mut seen: HashMap<String, usize> = HashMap::new();
        let mut pin_no = 0;
        let mut moves: Vec<(ElementId, P, Option<file::Rect>, Option<file::Align>)> = Vec::new();
        for part in &d.parts {
            match part {
                Part::Text { field, text, at, look, outline, .. } => {
                    let k = seen.entry(field.clone()).or_default();
                    let f = map::field(field);
                    let Some(t) = now.texts.iter().filter(|t| t.field == f).nth(*k) else {
                        self.lost.add("Text eines Geräts, den das Symbol nicht hat");
                        continue;
                    };
                    // tag and article name the first text of their field, a second one is an ordinary text
                    let first_of_field = *k == 0;
                    *k += 1;
                    let id = t.id;
                    if t.text != *text {
                        let e = match f {
                            Field::Tag if first_of_field => Edit::SetTag { sheet, device: first, tag: text.clone() },
                            Field::Type if first_of_field => Edit::SetArticle { sheet, device: first, article: text.clone() },
                            _ => Edit::SetText { sheet, text: id, to: text.clone() },
                        };
                        self.apply(e);
                    }
                    self.restyle_text(num, sheet, id, look);
                    if let Some(to) = at {
                        moves.push((id, *to, *outline, look.align));
                    }
                }
                Part::Pin { name, label, .. } => {
                    let Some(pin) = now.pins.get(pin_no) else {
                        self.lost.add("Anschluss, den das Symbol nicht hat");
                        continue;
                    };
                    pin_no += 1;
                    let wanted = label.as_ref().map(|l| l.text.as_str()).unwrap_or(name);
                    if pin.name != wanted {
                        self.apply(Edit::SetPinName { sheet, pin: pin.id, name: wanted.to_string() });
                    }
                    if let Some(l) = label {
                        self.restyle_text(num, sheet, pin.id, &l.look);
                    }
                }
                Part::Port { label: Some(l), .. } => {
                    let k = seen.entry("point".into()).or_default();
                    if let Some(t) = now.texts.iter().filter(|t| t.field == Field::Point).nth(*k) {
                        let id = t.id;
                        if t.text != l.text {
                            self.apply(Edit::SetText { sheet, text: id, to: l.text.clone() });
                        }
                        self.restyle_text(num, sheet, id, &l.look);
                    }
                    *k += 1;
                }
                _ => {}
            }
        }
        // the numbered texts the project keeps for the device
        for t in record.map(|p| p.texts.as_slice()).unwrap_or_default() {
            self.apply(Edit::SetNumberedText { sheet, device: first, number: t.number, text: t.text.clone() });
        }
        // text positions after the texts are set: setting a text fits its frame
        let current: HashMap<ElementId, P> = self.model(num).and_then(|m| m.device_of(first).map(|p| p.texts.iter().filter_map(|t| t.at.map(|a| (t.id, a))).collect())).unwrap_or_default();
        for (id, to, outline, align) in moves {
            let Some(from) = current.get(&id) else { continue };
            let mut by = [to[0] - from[0], to[1] - from[1]];
            // EWF fits the box to the text: a justified text keeps the edge it is set on, not its corner
            let have = self.s.appearance(num, id).and_then(|a| a.text_box);
            if let (Some(o), Some(b)) = (outline, have) {
                match align {
                    Some(file::Align::Right) => by[0] = o[2] - b[2],
                    Some(file::Align::Center) => by[0] = (o[0] + o[2]) / 2.0 - (b[0] + b[2]) / 2.0,
                    _ => {}
                }
            }
            if !near_pt(by, [0.0, 0.0]) {
                self.apply(Edit::MoveParts { sheet, ids: vec![id], by, wires: Wires::Stay });
            }
        }
        Some(first)
    }

    /// The elements of one sheet in drawing order.
    fn sheet(&mut self, num: i64, sheet: SheetId, f: &'a SheetFile) {
        self.items(num, sheet, &f.items, &f.head.order);
    }

    /// `all` in the drawing order `order` (ids of the items and of the parts of devices).
    fn items(&mut self, num: i64, sheet: SheetId, all: &'a [Item], order: &[u32]) {
        let items: HashMap<u32, &Item> = all.iter().map(|i| (i.id(), i)).collect();
        let parts: std::collections::HashSet<u32> = all.iter().filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None }).flat_map(|d| d.parts.iter().map(Part::id)).collect();
        let mut order_items: Vec<&'a Item> = Vec::new();
        for id in order {
            match items.get(id) {
                Some(item) => order_items.push(item),
                None if !parts.contains(id) => self.lost.add("Element ohne Inhalt"),
                None => {}
            }
        }
        // devices first: turning a device drags the wires on its pins along, so the wires come after the turns
        let mut written: Vec<(usize, ElementId)> = Vec::new();
        for pass in [true, false] {
            for (at, item) in order_items.iter().enumerate() {
                if matches!(item, Item::Device(d) if !d.locked) == pass {
                    if let Some(id) = self.item(num, sheet, item) {
                        written.push((at, id));
                    }
                }
            }
        }
        // back to the drawing order of the file, where the passes changed it
        if written.windows(2).any(|w| w[0].0 > w[1].0) {
            written.sort_by_key(|(at, _)| *at);
            for (_, id) in written {
                self.apply(Edit::Order { sheet, ids: vec![id], front: true });
            }
        }
    }

    /// Writes one item of a sheet; the id of what it made, where it made something that draws.
    fn item(&mut self, num: i64, sheet: SheetId, item: &'a Item) -> Option<ElementId> {
        self.elements += 1;
        match item {
            Item::Wire { a, b, stroke, .. } => self.apply(Edit::AddWires { sheet, pieces: vec![(*a, *b)], stroke: Some(map::stroke(stroke)), junctions: false }).and_then(|a| a.new.first().copied()),
            Item::Line { a, b, stroke, .. } => self.apply(Edit::AddLine { sheet, from: *a, to: *b, stroke: map::stroke(stroke) }).and_then(|a| a.new.first().copied()),
            Item::Junction { at, .. } => self.apply(Edit::AddJunction { sheet, at: *at }).and_then(|a| a.new.first().copied()),
            Item::Text { at, text, look, .. } => {
                let new = self.apply(Edit::AddText { sheet, at: *at, text: text.clone(), size: look.size_pt })?.new;
                for id in &new {
                    self.restyle_text(num, sheet, *id, look);
                }
                new.first().copied()
            }
            Item::Shape { figure, stroke, fill, .. } => {
                let figure: Figure = map::figure(figure);
                self.apply(Edit::AddShape { sheet, figure, stroke: map::stroke(stroke), fill: map::fill(fill) }).and_then(|a| a.new.first().copied())
            }
            Item::Device(d) if d.locked => {
                self.lost.add("Gesperrtes Gerät des Formulars");
                None
            }
            Item::Device(d) => self.device(num, sheet, d),
            Item::Graphic { symbol, at, turn, mirror, .. } => {
                let Some(def) = self.defs.get(symbol.as_str()).cloned() else {
                    self.lost.add("Grafik ohne Symbolzeichnung");
                    return None;
                };
                let turn: Vec<Turn> = mirror.then_some(Turn::MirrorX).into_iter().chain((0..turn % 4).map(|_| Turn::Left)).collect();
                self.used.insert(symbol.as_str());
                self.apply(Edit::Place { sheet, symbol: Symbol::Defined(def), at: *at, tag: None, turn, splice: Splice::default() }).and_then(|a| a.new.first().copied())
            }
            Item::DeviceText { placement: Some(p), .. } if self.housings.contains(p) => {
                self.elements -= 1;
                None
            }
            Item::DeviceText { .. } => {
                self.lost.add("Gerätetext ohne Gerät");
                None
            }
            Item::Form { .. } | Item::Table { locked: true, .. } => {
                self.elements -= 1;
                None
            }
            Item::Table { table: file::TableKind::Work, .. } if !self.housings.is_empty() => {
                self.elements -= 1;
                None
            }
            Item::Table { .. } => {
                self.lost.add("Liste oder Arbeitsfeld");
                None
            }
            Item::Other { .. } => {
                self.lost.add("Element ohne Typ");
                None
            }
        }
    }
}

/// Plant and place of a sheet: as its head names them, else those of most of its devices. EWF gives a device the plant
/// and place of its sheet.
fn plant_and_place(register: &Register, f: &SheetFile) -> (String, String) {
    if !f.head.plant.is_empty() || !f.head.place.is_empty() {
        return (f.head.plant.clone(), f.head.place.clone());
    }
    let mut count: HashMap<(&str, &str), usize> = HashMap::new();
    for i in &f.items {
        let Item::Device(d) = i else { continue };
        let Some(device) = register.device_of(d.placement) else { continue };
        *count.entry((device.plant, device.place)).or_default() += 1;
    }
    count.into_iter().max_by_key(|(k, n)| (*n, k.0.len() + k.1.len())).map(|((a, o), _)| (a.to_string(), o.to_string())).unwrap_or_default()
}

/// The sheets in the order they are written: a sheet with views of devices after the sheets with their main symbols,
/// because EWF takes the kind of a device from the symbol that names it first.
fn placing_order<'a>(register: &Register, book: &[&'a SheetFile]) -> Vec<&'a SheetFile> {
    let sheet_of = |placement: i64| register.placements.get(&placement).map(|p| p.sheet);
    let needs = |f: &SheetFile| -> Vec<u32> {
        f.items
            .iter()
            .filter_map(|i| if let Item::Device(d) = i { Some(d) } else { None })
            .filter(|d| d.role == file::Role::Linked)
            .filter_map(|d| d.master.and_then(sheet_of))
            .filter(|s| *s != f.head.id)
            .collect()
    };
    fn visit<'a>(f: &'a SheetFile, book: &[&'a SheetFile], needs: &dyn Fn(&SheetFile) -> Vec<u32>, done: &mut Vec<u32>, out: &mut Vec<&'a SheetFile>) {
        if done.contains(&f.head.id) {
            return;
        }
        done.push(f.head.id);
        for id in needs(f) {
            if let Some(g) = book.iter().find(|g| g.head.id == id) {
                visit(g, book, needs, done, out);
            }
        }
        out.push(f);
    }
    let (mut out, mut done) = (Vec::new(), Vec::new());
    for f in book {
        visit(f, book, &needs, &mut done, &mut out);
    }
    out
}

/// The title of a sheet as the book lists it; in a file written before it was kept, the text of the title field.
fn title_of(f: &SheetFile) -> String {
    if !f.head.title.is_empty() {
        return f.head.title.clone();
    }
    f.items
        .iter()
        .find_map(|i| match i {
            Item::Form { form: file::FormKind::Field(key), text: Some(t), .. } if kxewf::model::is_title_field(key) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_default()
}

/// Values the format could not take: what the user set in the kloxy schematic has no place in EWF.
fn unstorable(data: &ProjectData, sheets: &[SheetFile], lost: &mut Losses) {
    let set = |o: file::Origin| o == file::Origin::Set;
    // the article of a cable is the type of its cable symbol in EWF; the other type data have no place there, and
    // where a cable runs, how long it is and a cable without a symbol not at all
    let drawn: HashSet<i64> = data.placements.iter().filter_map(|p| p.cable).collect();
    for c in &data.cables {
        if [c.text.as_ref().map(|k| k.origin), c.cores.as_ref().map(|k| k.origin), c.cross_section_mm2.as_ref().map(|k| k.origin), c.shielded.as_ref().map(|k| k.origin)].into_iter().flatten().any(set)
        {
            lost.add("Kabelangabe, die im KXS-Schema gesetzt wurde");
        }
        if c.from.is_some() || c.to.is_some() || c.length_m.is_some() || c.laying.is_some() || c.purpose.is_some() {
            lost.add("Von, Nach, Länge, Verlegeart oder Verwendung eines Kabels");
        }
        if !drawn.contains(&c.id) {
            lost.add("Kabel ohne Symbol auf einem Blatt");
        }
    }
    for p in &data.placements {
        if p.terminal.as_ref().is_some_and(|k| set(k.origin))
            || p.channel.as_ref().is_some_and(|c| [c.address.as_ref().map(|k| k.origin), c.class.as_ref().map(|k| k.origin), c.signal.as_ref().map(|k| k.origin)].into_iter().flatten().any(set))
        {
            lost.add("Klemmen- oder Kanalangabe, die im KXS-Schema gesetzt wurde");
        }
    }
    for f in sheets {
        for i in &f.items {
            if let Item::Wire { conductor: Some(c), .. } = i {
                if c.cross_section_mm2.as_ref().is_some_and(|k| set(k.origin)) || c.color.as_ref().is_some_and(|k| set(k.origin)) {
                    lost.add("Aderquerschnitt oder Aderfarbe, die im KXS-Schema gesetzt wurde");
                }
                if c.core.is_some() {
                    lost.add("Kabelader am Leiter (in EWF ein Adersymbol auf den Leiter zeichnen)");
                }
            }
        }
    }
    if data.potentials.iter().any(|p| set(p.name.origin) || set(p.kind.origin)) {
        lost.add("Potential, das im KXS-Schema gesetzt wurde");
    }
}

/// The definitions of the symbols as operations take them.
fn definitions<'a>(symbols: &'a [file::SymbolRec], lost: &mut Losses) -> HashMap<&'a str, Arc<SymbolDef>> {
    let mut out = HashMap::new();
    for s in symbols {
        match s.definition() {
            Some(def) => {
                out.insert(s.name.as_str(), Arc::new(def));
            }
            None => lost.add("Symbol in einem Format, das EWF nicht liest"),
        }
    }
    out
}

/// The notes of a report: what was lost, one German line each.
fn notes(lost: &Losses, devices: usize) -> Vec<String> {
    let mut notes = vec!["Das Formular (Rahmen, Schriftfeld) kommt aus dem Firmenformular, nicht aus dem KXS-Schema.".to_string()];
    if devices > 0 {
        notes.push("EWF setzt den Rahmen jeder Gerätegruppe und die Breite der Textrahmen beim Setzen neu; eine Textausrichtung, die das Projekt nicht nannte, steht dann als «links» da.".to_string());
    }
    notes.extend(lost.0.iter().map(|(what, n)| format!("{n} × {what}: nicht übernommen")));
    notes
}

/// A kloxy schematic written as a new EWF project at `target`: the header data, logo and settings of `template` (an
/// existing `.ewf` folder), the sheets on `form`. Returns the open project, saved, and what was lost.
pub fn to_ewf(data: &ProjectData, sheets: &[SheetFile], template: &Path, form: &Path, target: &Path) -> Result<(Session, Report), String> {
    let mut lost = Losses::default();
    let defs = definitions(&data.symbols, &mut lost);
    let register = Register::of(data);
    unstorable(data, sheets, &mut lost);
    let book: Vec<&SheetFile> = data.project.sheets.iter().filter_map(|e| sheets.iter().find(|f| f.head.id == e.id)).collect();
    let Some(first) = book.first() else { return Err("Das KXS-Schema hat kein Blatt.".into()) };
    let mut s = Session::new_project(template, target, form, first.head.number, &title_of(first)).map_err(|e| format!("Das EWF-Schema liess sich nicht anlegen: {e}"))?;
    for f in &book[1..] {
        s.add_page(f.head.number, form, &title_of(f)).map_err(|e| format!("Das Blatt {} liess sich nicht anlegen: {e}", f.head.number))?;
    }
    for f in &book {
        let num = f.head.number;
        let (plant, place) = plant_and_place(&register, f);
        if let Some(mut settings) = s.page_settings(num) {
            (settings.anl, settings.ort) = (plant, place);
            if !f.head.index.is_empty() {
                settings.idx = f.head.index.clone();
            }
            s.set_page_settings(num, &settings);
        }
        if !f.head.created.is_empty() {
            s.set_page_created(num, &f.head.created);
        }
    }
    // the project texts the forms show; a file written before they were kept leaves those of the template
    if data.project.texts.iter().any(|x| !x.is_empty()) {
        for (i, text) in data.project.texts.iter().enumerate() {
            s.set_project_header(i, text).map_err(|e| format!("Die Projekttexte liessen sich nicht setzen: {e}"))?;
        }
    }
    let sidecar = super::wide::sidecar_for(&super::wide::Wide::of_data(&data.project, &data.checks, &data.objects), &s);
    if let Some(w) = &sidecar {
        w.set_header(&mut s);
    }
    if let Some(logo) = data.project.logo.as_ref().and_then(super::wide::logo_of) {
        s.set_logo(&logo).map_err(|e| format!("Das Logo liess sich nicht setzen: {e}"))?;
    }
    let mut b = Builder { s, register, defs, links: Vec::new(), lost, elements: 0, devices: 0, used: Default::default(), placed: HashMap::new(), channels: Vec::new(), housings: housings_of(data) };
    for f in placing_order(&b.register, &book) {
        let num = f.head.number;
        let sheet = b.s.sheet_id(num).ok_or_else(|| format!("Das Blatt {num} ist nicht geladen."))?;
        b.sheet(num, sheet, f);
    }
    b.link_views();
    b.link_channels();
    // interruption points pair across the sheets once all of them are there
    b.s.reassign_breaks().map_err(|e| format!("Die Verweise zwischen den Blättern liessen sich nicht setzen: {e}"))?;
    b.cabinets(data);
    b.s.save().map_err(|e| format!("Das EWF-Schema liess sich nicht speichern: {e}"))?;
    let sidecar = super::wide::with_plc_data(sidecar, data, &b.placed, &b.s);
    if let Some(w) = &sidecar {
        w.save()?;
    }
    let mut notes = notes(&b.lost, b.devices);
    notes.extend(plant_in(&b, data, target)?);
    let report = Report { sheets: book.len(), elements: b.elements, devices: b.devices, symbols: b.used.len(), potentials: 0, notes };
    Ok((b.s, report))
}

/// The placements of the housings of the cabinet views of the project.
fn housings_of(data: &ProjectData) -> HashSet<i64> {
    data.project.cabinets.iter().flat_map(|c| &c.views).map(|v| v.housing.as_i64()).collect()
}

impl Builder<'_> {
    /// The cabinet views: the sizes of the types, each housing placed where it stood, the view with its rails and its list
    /// of devices as the new project placed them.
    fn cabinets(&mut self, data: &ProjectData) {
        let Some(cabs) = data.project.cabinets.as_ref() else { return };
        for typ in &cabs.types {
            if let Err(e) = self.s.apply_cabinet(&kxmodel::CabinetEdit::SetType { typ: typ.clone() }) {
                self.lost.add(&e.to_string());
            }
        }
        for view in &cabs.views {
            if let Err(e) = self.cabinet(data, view) {
                self.lost.add(&format!("Schaltschrank-Ansicht +{}: {e}", view.place));
            }
        }
    }

    fn cabinet(&mut self, data: &ProjectData, view: &kxmodel::CabinetRec) -> Result<(), String> {
        let rec = self.register.placements.get(&view.housing.as_i64()).copied().ok_or("das Gehäuse hat keinen Eintrag")?;
        let def = self.defs.get(rec.symbol.as_str()).cloned().ok_or("das Gehäuse hat keine Symbolzeichnung")?;
        let num = data.project.sheets.iter().find(|e| e.id == rec.sheet).map(|e| e.number).ok_or("das Blatt des Gehäuses fehlt")?;
        let sheet = self.s.sheet_id(num).ok_or("das Blatt des Gehäuses ist nicht geladen")?;
        let tag = self.register.device_of(Some(rec.id)).map(|t| t.tag.to_string());
        let known: HashSet<PlacementId> = self.s.devices().placements().iter().map(|p| p.id).collect();
        self.s.apply(&Edit::Place { sheet, symbol: Symbol::Defined(def), at: view.at, tag, turn: vec![], splice: Splice::default() }).map_err(|e| e.to_string())?;
        let housing = self.s.devices().placements().iter().find(|p| p.page == num && !known.contains(&p.id)).map(|p| p.id).ok_or("das Gehäuse wurde nicht gesetzt")?;
        self.placed.insert(rec.id, housing);
        // what is not placed in the new project drops out of the list
        let list = view
            .list
            .iter()
            .filter_map(|slot| match slot {
                kxmodel::CabSlot::Device(p) => self.placed.get(&p.as_i64()).map(|n| kxmodel::CabSlot::Device(*n)),
                kxmodel::CabSlot::Break => Some(kxmodel::CabSlot::Break),
            })
            .collect();
        let new = kxmodel::CabinetRec { housing, list, ..view.clone() };
        self.s.apply_cabinet(&kxmodel::CabinetEdit::Add { rec: new }).map_err(|e| e.to_string())
    }
}

/// Writes the plant model of the kloxy project into the sidecar of the new project, with the ids of the symbols the new
/// project gave; gives the notes on what it does not keep.
fn plant_in(b: &Builder, data: &ProjectData, target: &Path) -> Result<Vec<String>, String> {
    let theirs = b.s.devices();
    let sym = |p: PlacementId| b.placed.get(&p.as_i64()).copied();
    let device = |d: DeviceId| data.placements.iter().filter(|p| p.device == Some(d.as_i64())).find_map(|p| b.placed.get(&p.id)).and_then(|t| theirs.device_of(*t)).map(|d| d.id);
    let page = |p: PlacementId| theirs.placement(p).map(|i| i.page);
    let (model, left) = super::plant::for_ewf(&data.plant, &super::plant::Ids { sym: &sym, device: &device, page: &page });
    super::plant::save(target, &b.s, model)?;
    Ok(left.into_iter().map(|l| l.text).collect())
}

/// What writing a drawing onto a page of an open project made and could not keep.
pub(super) struct Written {
    pub lost: Losses,
    pub elements: usize,
    pub devices: usize,
    pub symbols: usize,
}

/// `drawing` placed on page `num` of `s`, in its drawing order, without saving.
pub(super) fn write_drawing(s: Session, num: i64, drawing: &kxkxp::drawing::Drawing) -> Result<(Session, Written), String> {
    let mut lost = Losses::default();
    let defs = definitions(&drawing.symbols, &mut lost);
    let register = Register::from(&drawing.placements, &drawing.devices, &drawing.cables);
    let sheet = s.sheet_id(num).ok_or_else(|| format!("Das Blatt {num} ist nicht geladen."))?;
    let mut b = Builder { s, register, defs, links: Vec::new(), lost, elements: 0, devices: 0, used: Default::default(), placed: HashMap::new(), channels: Vec::new(), housings: HashSet::new() };
    let order: Vec<u32> = drawing.items.iter().map(Item::id).collect();
    b.items(num, sheet, &drawing.items, &order);
    b.link_views();
    b.s.reassign_breaks().map_err(|e| format!("Die Verweise zwischen den Blättern liessen sich nicht setzen: {e}"))?;
    let written = Written { lost: b.lost, elements: b.elements, devices: b.devices, symbols: b.used.len() };
    Ok((b.s, written))
}

/// Like [`to_ewf`] for a project folder; every sheet is read.
pub fn folder_to_ewf(folder: &mut Folder, template: &Path, form: &Path, target: &Path) -> Result<(Session, Report), String> {
    let ids: Vec<u32> = folder.data.project.sheets.iter().map(|e| e.id).collect();
    let mut sheets = Vec::new();
    for id in ids {
        sheets.push(folder.sheet(id).map_err(|e| format!("Das Blatt {id} liess sich nicht lesen: {e}"))?.clone());
    }
    to_ewf(&folder.data, &sheets, template, form, target)
}

/// What writing the items of a form did: the session they went into, the ids each item made, in order, and what got
/// lost.
pub(super) struct FormItems {
    pub s: Session,
    pub made: Vec<Vec<ElementId>>,
    pub notes: Vec<String>,
}

/// Writes `items` one by one into page `num` of `s`, a form file being written: lines, shapes and texts as on a sheet,
/// the fields and logos of the form as such.
pub(super) fn write_form_items(s: Session, data: &ProjectData, num: i64, items: &[&Item]) -> Result<FormItems, String> {
    let mut lost = Losses::default();
    let defs = definitions(&data.symbols, &mut lost);
    let mut b = Builder {
        s,
        register: Register::of(data),
        defs,
        links: Vec::new(),
        lost,
        elements: 0,
        devices: 0,
        used: Default::default(),
        placed: HashMap::new(),
        channels: Vec::new(),
        housings: HashSet::new(),
    };
    let sheet = b.s.sheet_id(num).ok_or("Das Formular ist nicht geladen.")?;
    let mut made = Vec::new();
    for item in items {
        let from = b.s.next_id(num);
        match item {
            Item::Form { part: None, form: file::FormKind::Field(key), outline: Some(r), look, .. } => {
                let size = look.as_ref().map(|l| l.size_pt).unwrap_or(9.0);
                if let (Some(id), Some(l)) = (b.s.add_field(num, key, *r, size), look) {
                    b.restyle_text(num, sheet, id, l);
                }
            }
            Item::Form { part: None, form: file::FormKind::Logo, outline: Some(r), .. } => {
                b.s.add_logo(num, *r);
            }
            _ => {
                b.item(num, sheet, item);
            }
        }
        made.push(b.s.added_since(num, from));
    }
    let notes = b.lost.0.iter().map(|(what, n)| format!("{n} × {what}")).collect();
    Ok(FormItems { s: b.s, made, notes })
}
