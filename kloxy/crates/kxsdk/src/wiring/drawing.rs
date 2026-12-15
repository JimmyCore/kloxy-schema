//! Places a kept drawing on a sheet through the operations of the model, so that it lands the same on every store.
//!
//! The elements come in drawing order. A device is placed from the definition of its symbol, then turned and given its
//! texts. A tag already used in the sheet's plant and place by another device is renewed for a device of its own;
//! terminals, cables and break points keep theirs (a terminal joins its strip and is numbered on, a break point takes
//! the tag of its counterpart).

use crate::geom::P;
use kxkxp::drawing::Drawing;
use kxkxp::file::{self, Device, Item, Part};
use kxkxp::map;
use kxmodel::breaks;
use kxmodel::edit::{Edit, Figure, Look, Schematic, SheetEdit, Splice, Symbol, Turn};
use kxmodel::{ElementId, Field, SheetId};
use std::collections::HashMap;
use std::sync::Arc;

/// What placing a drawing did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawingPlaced {
    /// the new elements in drawing order
    pub objects: Vec<ElementId>,
    /// devices that got a tag of their own because theirs was taken
    pub renewed: usize,
    /// what could not be placed, one German line each
    pub left_out: Vec<String>,
}

fn shifted(p: P, by: P) -> P {
    [p[0] + by[0], p[1] + by[1]]
}

/// The tag a device shows, as the sheet had it.
fn shown_tag(d: &Device) -> Option<String> {
    d.parts.iter().find_map(|p| match p {
        Part::Text { field, text, .. } if field == "tag" && !text.trim().is_empty() => Some(text.trim().to_string()),
        _ => None,
    })
}

/// Do devices keep their tag when placed again (they join the device of that tag), instead of getting a new one?
fn keeps_tag(class: kxmodel::Class) -> bool {
    matches!(class, kxmodel::Class::Terminal | kxmodel::Class::Cable | kxmodel::Class::Break | kxmodel::Class::PlcChannel)
}

struct Ctx<'a, S: Schematic + ?Sized> {
    s: &'a mut S,
    sheet: SheetId,
    drawing: &'a Drawing,
    by: P,
    out: DrawingPlaced,
    symbols: HashMap<&'a str, Symbol>,
    /// tags of main devices that were renewed: old tag → new tag
    renewed: HashMap<String, String>,
    /// plant and place of the sheet
    plant: (String, String),
}

impl<S: Schematic + ?Sized> Ctx<'_, S> {
    fn apply(&mut self, edit: Edit) -> Option<Vec<ElementId>> {
        match self.s.apply(&edit) {
            Ok(done) => {
                self.out.objects.extend(&done.new);
                Some(done.new)
            }
            Err(e) => {
                self.out.left_out.push(e.to_string());
                None
            }
        }
    }

    /// A graphic with the pose it had in the drawing.
    fn graphic(&mut self, name: &str, at: P, turn: u8, mirror: bool) {
        let Some(symbol) = self.symbols.get(name).cloned() else {
            self.out.left_out.push(format!("Symbol „{name}“ ohne Zeichnung"));
            return;
        };
        let turn: Vec<Turn> = mirror.then_some(Turn::MirrorX).into_iter().chain((0..turn % 4).map(|_| Turn::Left)).collect();
        self.apply(Edit::Place { sheet: self.sheet, symbol, at: shifted(at, self.by), tag: None, turn, splice: Splice::default() });
    }

    fn device(&mut self, d: &Device) {
        let Some(rec) = d.placement.and_then(|p| self.drawing.placements.iter().find(|r| r.id == p)) else {
            self.out.left_out.push("Gerät ohne Eintrag in der Geräteliste".into());
            return;
        };
        let Some(symbol) = self.symbols.get(d.symbol.as_str()).cloned() else {
            self.out.left_out.push(format!("Symbol „{}“ ohne Zeichnung", d.symbol));
            return;
        };
        let register = self.drawing.devices.iter().find(|x| Some(x.id) == rec.device);
        let old = register.map(|x| x.tag.clone()).unwrap_or_default();
        let shown = shown_tag(d);
        let class = map::class(d.class);
        // a main device whose tag is taken here gets a new one; its parts follow it
        let taken = !old.is_empty() && !keeps_tag(class) && self.tag_taken(&old);
        let tag = if d.role == file::Role::Main && taken {
            self.out.renewed += 1;
            None
        } else if let Some(new) = self.renewed.get(&old).filter(|_| d.role != file::Role::Main) {
            Some(new.clone())
        } else if class == kxmodel::Class::Break {
            self.counterpart_tag(d)
        } else {
            shown.clone()
        };
        let at = shifted(d.at, self.by);
        let turn: Vec<Turn> = d.mirror.then_some(Turn::MirrorX).into_iter().chain((0..d.turn % 4).map(|_| Turn::Left)).collect();
        let Some(new) = self.apply(Edit::Place { sheet: self.sheet, symbol, at, tag, turn, splice: Splice::default() }) else { return };
        let Some(first) = new.first().copied() else { return };
        if d.role == file::Role::Main && taken {
            let now = self.s.sheet(self.sheet).and_then(|m| m.device_of(first).map(|p| p.tag()));
            if let Some(now) = now.filter(|t| !t.is_empty()) {
                self.renewed.insert(old, now);
            }
        }
        self.texts(first, d, rec, class);
    }

    /// Is a device of this tag in the plant and place of the sheet already?
    fn tag_taken(&self, tag: &str) -> bool {
        self.s.devices().devices().iter().any(|x| x.tag == tag && x.plant == self.plant.0 && x.place == self.plant.1)
    }

    /// The tag of the break point on the neighbour sheet that this one pairs with, else its own.
    fn counterpart_tag(&self, d: &Device) -> Option<String> {
        let page = self.s.sheet(self.sheet)?.header.number.trim().parse::<i64>().ok()?;
        let onward = breaks::direction(&kxmodel::Family::new(d.family.as_str()), map::role(d.role))?;
        let potential = d.parts.iter().find_map(|p| if let Part::Pin { name, .. } = p { Some(name.trim().to_string()) } else { None }).unwrap_or_default();
        let points = self.s.break_points();
        breaks::tag_source(&points, page, &potential, onward).map(|p| p.tag.clone()).filter(|t| !t.is_empty()).or_else(|| shown_tag(d))
    }

    /// The article, the numbered texts, the free fields and the pin names of the device as the drawing had them.
    fn texts(&mut self, first: ElementId, d: &Device, rec: &file::PlacementRec, class: kxmodel::Class) {
        let sheet = self.sheet;
        let Some(m) = self.s.sheet(sheet) else { return };
        let Some(now) = m.device_of(first) else { return };
        let mut edits = Vec::new();
        if let Some(t) = now.text(&Field::Type).filter(|t| t.text.trim() != rec.article.trim()) {
            let _ = t;
            edits.push(Edit::SetArticle { sheet, device: first, article: rec.article.clone() });
        }
        for t in &rec.texts {
            edits.push(Edit::SetNumberedText { sheet, device: first, number: t.number, text: t.text.clone() });
        }
        for p in &d.parts {
            if let Part::Text { field, text, .. } = p {
                let f = map::field(field);
                if matches!(f, Field::Tag | Field::Type | Field::Pin | Field::Location) {
                    continue;
                }
                if now.text(&f).is_some_and(|t| t.text != *text) {
                    edits.push(Edit::SetDeviceText { sheet, device: first, field: f, text: text.clone() });
                }
            }
        }
        // a terminal is numbered by where it stands in its strip, anything else keeps its pin names
        if class != kxmodel::Class::Terminal {
            let names: Vec<&str> = d.parts.iter().filter_map(|p| if let Part::Pin { name, .. } = p { Some(name.as_str()) } else { None }).collect();
            for (pin, name) in now.pins.iter().zip(names) {
                if pin.name != name {
                    edits.push(Edit::SetPinName { sheet, pin: pin.id, name: name.to_string() });
                }
            }
        }
        for e in edits {
            let _ = self.s.apply(&e);
        }
    }
}

/// Places `drawing` on `sheet`, moved by `by`. The caller makes the undo step.
pub fn place_drawing<S: Schematic + ?Sized>(s: &mut S, sheet: SheetId, drawing: &Drawing, by: P) -> DrawingPlaced {
    let head = s.head(sheet).unwrap_or_default();
    let symbols: HashMap<&str, Symbol> = drawing.symbols.iter().filter_map(|r| Some((r.name.as_str(), Symbol::Defined(Arc::new(r.definition()?))))).collect();
    let mut c = Ctx { s, sheet, drawing, by, out: DrawingPlaced::default(), symbols, renewed: HashMap::new(), plant: (head.plant, head.place) };
    let mut wires: Vec<(P, P)> = Vec::new();
    let flush = |c: &mut Ctx<S>, wires: &mut Vec<(P, P)>| {
        if !wires.is_empty() {
            c.apply(Edit::AddWires { sheet, pieces: std::mem::take(wires), stroke: None, junctions: false });
        }
    };
    for item in &drawing.items {
        if let Item::Wire { a, b, .. } = item {
            wires.push((shifted(*a, by), shifted(*b, by)));
            continue;
        }
        flush(&mut c, &mut wires);
        match item {
            Item::Junction { at, .. } => {
                c.apply(Edit::AddJunction { sheet, at: shifted(*at, by) });
            }
            Item::Line { a, b, stroke, .. } => {
                c.apply(Edit::AddLine { sheet, from: shifted(*a, by), to: shifted(*b, by), stroke: map::stroke(stroke) });
            }
            Item::Shape { figure, stroke, fill, .. } => {
                let f = shift_figure(&map::figure(figure), by);
                c.apply(Edit::AddShape { sheet, figure: f, stroke: map::stroke(stroke), fill: map::fill(fill) });
            }
            Item::Text { at, text, look, .. } => {
                let l = map::text_look(look);
                if let Some(new) = c.apply(Edit::AddText { sheet, at: shifted(*at, by), text: text.clone(), size: l.size }) {
                    let looks = vec![Look::Font(l.font), Look::Bold(l.bold), Look::Italic(l.italic), Look::TextColor(l.color)];
                    for look in looks.into_iter().chain(l.align.map(Look::Align)) {
                        let _ = c.s.apply(&Edit::Restyle { sheet, ids: new.clone(), look });
                    }
                }
            }
            Item::Device(d) => c.device(d),
            Item::Graphic { symbol, at, turn, mirror, .. } => c.graphic(symbol, *at, *turn, *mirror),
            Item::Wire { .. } => {}
            Item::DeviceText { .. } => c.out.left_out.push("Text eines Geräts ausserhalb seiner Gruppe".into()),
            Item::Form { .. } | Item::Table { .. } | Item::Other { .. } => c.out.left_out.push("Formular, Liste oder Element ohne Typ".into()),
        }
    }
    flush(&mut c, &mut wires);
    // the break points pair with their counterparts on the other sheets
    if drawing.items.iter().any(|i| matches!(i, Item::Device(d) if map::class(d.class) == kxmodel::Class::Break)) {
        let _ = c.s.apply_sheet(&SheetEdit::LinkBreaks);
    }
    c.out
}

fn shift_figure(f: &Figure, by: P) -> Figure {
    let m = |p: &P| shifted(*p, by);
    match f {
        Figure::Rect { a, b } => Figure::Rect { a: m(a), b: m(b) },
        Figure::RoundRect { a, b } => Figure::RoundRect { a: m(a), b: m(b) },
        Figure::Oval { a, b } => Figure::Oval { a: m(a), b: m(b) },
        Figure::Arc { from, to } => Figure::Arc { from: m(from), to: m(to) },
        Figure::Polygon(v) => Figure::Polygon(v.iter().map(m).collect()),
        Figure::Arrow { from, to } => Figure::Arrow { from: m(from), to: m(to) },
    }
}
