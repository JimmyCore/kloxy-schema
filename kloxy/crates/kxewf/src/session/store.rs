//! The EWF session as a store of model operations ([`kxmodel::edit`]).
//!
//! Each operation maps to the session's write paths. What EWF keeps beside the drawing (the tag record of a device, the
//! pin names in its symbol record, the contacts of a coil, the article count) these paths keep up already.
//! EWF tells a wire from a drawn line only by its look (at least 1 pt and not dashed `5_3`, see
//! [`crate::estimate::is_wire`]): a wire thinner than that, or a drawn line that thick, is refused.

use super::{default_line_style, Session, Transform};
use crate::library::SymbolFile;
use crate::style::{Attr, Style};
use kxmodel::edit::{plain_follow, Applied, Edit, EditError, Figure, Fill, Look, Rgb, Store, Stroke, Symbol, SymbolBody, SymbolDef, Turn, Wires};
use kxmodel::{Align, DevPart, ElementId, Field, Sheet, SheetId, What, P};
use std::sync::Arc;

/// EWF colour value: `0` for black, `&00RRGGBB` otherwise.
fn color_code(Rgb(r, g, b): Rgb) -> String {
    if (r, g, b) == (0, 0, 0) {
        "0".to_string()
    } else {
        format!("&00{r:02X}{g:02X}{b:02X}")
    }
}

/// EWF line kind: `0` for solid, the dash lengths joined by `_` otherwise.
fn dash_code(dash: &[f64]) -> String {
    if dash.is_empty() {
        "0".to_string()
    } else {
        dash.iter().map(|d| crate::num::fmt_num(*d)).collect::<Vec<_>>().join("_")
    }
}

/// EWF style of a stroke (the defaults of new drawing objects otherwise).
pub fn style_of_stroke(s: &Stroke) -> Style {
    let mut st = default_line_style();
    st.set(Attr::Lsize, &crate::num::fmt_num(s.width));
    st.set(Attr::Lcolor, &color_code(s.color));
    st.set(Attr::Lkind, &dash_code(&s.dash));
    st
}

/// Sets the fill of a style: kind 0 none, 8 paper, 1 colour.
fn set_fill(st: &mut Style, fill: Fill) {
    match fill {
        Fill::None => st.set(Attr::Fkind, "0"),
        Fill::Paper => st.set(Attr::Fkind, "8"),
        Fill::Color(c) => {
            st.set(Attr::Fkind, "1");
            st.set(Attr::Fcolor, &color_code(c));
        }
    }
}

/// EWF kind and points of a figure.
fn figure(f: &Figure) -> (&'static str, Vec<P>) {
    match f {
        Figure::Rect { a, b } => ("Rect", vec![*a, *b]),
        Figure::RoundRect { a, b } => ("RRect", vec![*a, *b]),
        Figure::Oval { a, b } => ("Oval", vec![*a, *b]),
        Figure::Arc { from, to } => ("Arc", vec![*from, *to]),
        Figure::Polygon(pts) => ("Poly", pts.clone()),
        Figure::Arrow { from, to } => ("Line_arr", vec![*from, *to]),
    }
}

/// The style values a look sets on an object with style `st`: a bold or italic flag keeps the other face bits.
fn look_values(look: &Look, st: &Style) -> Vec<(Attr, String)> {
    let face = |bit: i32, on: bool| (Attr::Tface, (if on { st.tface() | bit } else { st.tface() & !bit }).to_string());
    match look {
        Look::LineWidth(w) => vec![(Attr::Lsize, crate::num::fmt_num(*w))],
        Look::LineColor(c) => vec![(Attr::Lcolor, color_code(*c))],
        Look::Dash(d) => vec![(Attr::Lkind, dash_code(d))],
        Look::Fill(f) => {
            let mut s = Style::default();
            set_fill(&mut s, *f);
            [Attr::Fkind, Attr::Fcolor].into_iter().filter_map(|a| s.get(a).map(|v| (a, v.to_string()))).collect()
        }
        Look::FillColor(c) => vec![(Attr::Fcolor, color_code(*c))],
        Look::FillOwnColor => vec![(Attr::Fkind, "1".to_string())],
        Look::TextSize(z) => vec![(Attr::Tsize, crate::num::fmt_num(*z))],
        Look::TextColor(c) => vec![(Attr::Tcolor, color_code(*c))],
        Look::Font(f) => vec![(Attr::Tfont, f.clone())],
        Look::Bold(on) => vec![face(1, *on)],
        Look::Italic(on) => vec![face(2, *on)],
        Look::Align(a) => vec![(
            Attr::Tjust,
            match a {
                Align::Left => "0",
                Align::Center => "1",
                Align::Right => "2",
            }
            .to_string(),
        )],
    }
}

/// Stroke of an EWF style.
pub fn stroke_of_style(st: &Style) -> Stroke {
    let c = st.get(Attr::Lcolor).map(crate::draw::Color::parse).unwrap_or(crate::draw::Color::BLACK);
    Stroke { width: st.lsize(), color: Rgb(c.0, c.1, c.2), dash: crate::draw::dash_of(st.lkind()) }
}

/// The definition of a symbol file, from library `library` (none for one the project made).
pub fn definition(file: &SymbolFile, library: Option<&str>) -> SymbolDef {
    SymbolDef { name: file.id(), library: library.map(str::to_string), body: SymbolBody::Ewf(file.raw.to_bytes()) }
}

/// Would EWF read a line of this look as a wire?
pub fn reads_as_wire(st: &Style) -> bool {
    st.lsize() >= 0.99 && st.lkind().trim() != "5_3"
}

fn transform(t: Turn) -> Transform {
    match t {
        Turn::Left => Transform::Rot90,
        Turn::Half => Transform::Rot180,
        Turn::Right => Transform::Rot270,
        Turn::MirrorX => Transform::FlipH,
        Turn::MirrorY => Transform::FlipV,
    }
}

impl Session {
    /// Number of a loaded sheet.
    fn loaded(&self, sheet: SheetId) -> Result<i64, EditError> {
        self.sheet_num(sheet).filter(|n| self.doc(*n).is_some()).ok_or(EditError::NoSheet(sheet))
    }

    fn model_of(&self, num: i64, sheet: SheetId) -> Result<Arc<Sheet>, EditError> {
        self.model(num).ok_or(EditError::NoSheet(sheet))
    }

    /// The elements, each one there.
    fn all_there(&self, num: i64, ids: &[ElementId]) -> Result<(), EditError> {
        let doc = self.doc(num).ok_or(EditError::Refused("Blatt nicht geladen".into()))?;
        match ids.iter().find(|id| doc.obj(**id).is_none()) {
            Some(id) => Err(EditError::NoElement(*id)),
            None => Ok(()),
        }
    }

    /// The text of field `field` of the device that `device` is part of.
    fn device_text(m: &Sheet, device: ElementId, field: &Field) -> Result<ElementId, EditError> {
        let dev = m.device_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?;
        dev.text(field).map(|t| t.id).ok_or(EditError::WrongElement(device, "ein Gerät ohne dieses Textfeld"))
    }

    /// Wire pieces in order; with `junctions` the dots for all of them after the last.
    fn wires(&mut self, num: i64, sheet: SheetId, pieces: &[(P, P)], stroke: Option<&Stroke>, junctions: bool) -> Result<(), EditError> {
        self.wires_styled(num, sheet, pieces, stroke.map(style_of_stroke).unwrap_or_else(default_line_style), junctions)
    }

    /// Wire pieces of style `st`.
    fn wires_styled(&mut self, num: i64, sheet: SheetId, pieces: &[(P, P)], st: Style, junctions: bool) -> Result<(), EditError> {
        if !reads_as_wire(&st) {
            return Err(EditError::Refused("Eine Leitung ist in EWF mindestens 1 pt breit und nicht gestrichelt (5_3); dünner wäre sie nur eine Linie.".into()));
        }
        let mut ids = Vec::with_capacity(pieces.len());
        for (a, b) in pieces {
            ids.push(self.add_line(num, *a, *b, &st).ok_or(EditError::NoSheet(sheet))?);
        }
        if junctions {
            self.auto_junctions(num, &ids);
        }
        Ok(())
    }

    /// Moves `ids`; with `whole` a named part takes its device along.
    fn moved(&mut self, num: i64, sheet: SheetId, ids: &[ElementId], by: P, wires: Wires, whole: bool) -> Result<(), EditError> {
        self.all_there(num, ids)?;
        let all = if whole { self.expand_groups(num, ids) } else { ids.to_vec() };
        let (grid, dots) = match wires {
            Wires::FollowOn { grid, dots } => (Some(grid), dots),
            _ => (None, true),
        };
        match wires {
            Wires::Stay => {
                let follow = self.follow_wires;
                self.follow_wires = false;
                self.move_objects(num, &all, by[0], by[1]);
                self.follow_wires = follow;
            }
            Wires::Follow | Wires::FollowOn { .. } => {
                let m = self.model_of(num, sheet)?;
                let grid = grid.unwrap_or_else(|| self.doc(num).map(|d| d.header().grid).filter(|g| *g > 0.0).unwrap_or(10.0));
                match self.router.clone() {
                    Some(r) => {
                        let route = r.follow(&m, &all, by, grid);
                        self.move_with_wires(num, &all, by, &*route, dots);
                    }
                    None => self.move_with_wires(num, &all, by, &plain_follow, dots),
                }
            }
        }
        Ok(())
    }
}

impl Store for Session {
    fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        let sheet = edit.sheet();
        let num = self.loaded(sheet)?;
        let from = self.next_id(num);
        match edit {
            Edit::AddWire { from: a, to: b, stroke, .. } => self.wires(num, sheet, &[(*a, *b)], stroke.as_ref(), true)?,
            Edit::AddWires { pieces, stroke, junctions, .. } => self.wires(num, sheet, pieces, stroke.as_ref(), *junctions)?,
            Edit::AddWiresLike { pieces, like, junctions, .. } => {
                self.all_there(num, &[*like])?;
                let st = self.doc(num).and_then(|d| d.obj(*like)).filter(|o| o.raw_kind() == "Line").map(|o| o.style.clone()).ok_or(EditError::WrongElement(*like, "keine Leitung"))?;
                self.wires_styled(num, sheet, pieces, st, *junctions)?
            }
            Edit::AddLine { from: a, to: b, stroke, .. } => {
                let st = style_of_stroke(stroke);
                if reads_as_wire(&st) {
                    return Err(EditError::Refused("Eine Linie ab 1 pt Breite ist in EWF eine Leitung. Für eine Zeichenlinie eine dünnere Breite wählen.".into()));
                }
                self.add_line(num, *a, *b, &st).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::AddJunction { at, .. } => {
                self.add_point(num, *at).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::AddText { at, text, size, .. } => {
                self.add_text(num, *at, text, *size).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::Place { symbol, at, tag, .. } => {
                let file = match symbol {
                    Symbol::Named(n) => self.symbol_lookup.as_ref().and_then(|f| f(n)).ok_or_else(|| EditError::NoSymbol(n.clone()))?,
                    Symbol::Defined(d) => match &d.body {
                        SymbolBody::Ewf(bytes) => SymbolFile::parse(bytes).map_err(|e| EditError::Refused(format!("Das Symbol «{}» ist nicht lesbar: {e}", d.name)))?,
                    },
                };
                let name = symbol.name();
                self.place_symbol(num, &file, *at, tag.as_deref()).ok_or_else(|| EditError::Refused(format!("Das Symbol «{name}» liess sich nicht setzen.")))?;
            }
            Edit::Move { ids, by, wires, .. } => self.moved(num, sheet, ids, *by, *wires, true)?,
            Edit::MoveParts { ids, by, wires, .. } => self.moved(num, sheet, ids, *by, *wires, false)?,
            Edit::AddShape { figure: f, stroke, fill, .. } => {
                let (kind, pts) = figure(f);
                let mut st = style_of_stroke(stroke);
                set_fill(&mut st, *fill);
                self.add_shape(num, kind, &pts, &st).ok_or_else(|| EditError::Refused("Die Figur braucht mindestens zwei Punkte.".into()))?;
            }
            Edit::Turn { ids, turn, .. } => {
                self.all_there(num, ids)?;
                let symbols = self.symbol_objects(num, ids);
                let rest: Vec<ElementId> = ids.iter().copied().filter(|i| !symbols.contains(i)).collect();
                self.rotate_symbols(num, ids, transform(*turn));
                self.transform_graphics(num, &rest, transform(*turn));
            }
            Edit::Restyle { ids, look, .. } => {
                self.all_there(num, ids)?;
                let doc = self.doc(num).ok_or(EditError::NoSheet(sheet))?;
                let mut set = Vec::new();
                for id in ids {
                    let o = doc.obj(*id).ok_or(EditError::NoElement(*id))?;
                    let takes = crate::style::relevant(&o.raw_kind());
                    set.extend(look_values(look, &o.style).into_iter().filter(|(a, _)| takes.contains(a)).map(|(a, v)| (*id, a, v)));
                }
                for (id, a, v) in set {
                    self.set_obj_style(num, id, a, &v);
                }
            }
            Edit::Order { ids, front, .. } => {
                self.all_there(num, ids)?;
                self.reorder(num, ids, *front);
            }
            Edit::Delete { ids, .. } => {
                self.all_there(num, ids)?;
                let all = self.expand_groups(num, ids);
                self.delete_objects(num, &all);
            }
            Edit::SetTag { device, tag, .. } => {
                let m = self.model_of(num, sheet)?;
                let t = Self::device_text(&m, *device, &Field::Tag)?;
                self.set_object_text(num, t, tag);
            }
            Edit::SetArticle { device, article, .. } => {
                let m = self.model_of(num, sheet)?;
                let t = Self::device_text(&m, *device, &Field::Type)?;
                self.set_object_text(num, t, article);
            }
            Edit::SetDeviceText { device, field, text, .. } => {
                if matches!(field, Field::Tag | Field::Type | Field::Pin) {
                    return Err(EditError::Refused("Kennzeichen, Artikel und Anschlussnamen haben eigene Operationen.".into()));
                }
                let m = self.model_of(num, sheet)?;
                let t = Self::device_text(&m, *device, field)?;
                self.set_object_text(num, t, text);
            }
            Edit::SetPinName { pin, name, .. } => {
                let m = self.model_of(num, sheet)?;
                self.all_there(num, &[*pin])?;
                if !matches!(m.what(*pin), What::Device { part: DevPart::Text(Field::Pin), .. }) {
                    return Err(EditError::WrongElement(*pin, "kein Anschluss"));
                }
                self.set_object_text(num, *pin, name);
            }
            Edit::SetFreeText { text, to, .. } => {
                let m = self.model_of(num, sheet)?;
                self.all_there(num, &[*text])?;
                if !matches!(m.what(*text), What::Text(_)) {
                    return Err(EditError::WrongElement(*text, "kein freier Text"));
                }
                self.set_object_text(num, *text, to);
            }
            Edit::SetText { text, to, .. } => {
                let m = self.model_of(num, sheet)?;
                self.all_there(num, &[*text])?;
                if matches!(m.what(*text), What::Wire(_) | What::Line(_) | What::Junction(_) | What::Shape(_)) {
                    return Err(EditError::WrongElement(*text, "kein Text"));
                }
                self.set_object_text(num, *text, to);
            }
        }
        Ok(Applied { new: self.added_since(num, from) })
    }

    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        self.model(self.sheet_num(sheet)?)
    }
}
