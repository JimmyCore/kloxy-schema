//! The EWF session as a store of model operations ([`kxmodel::edit`]).
//!
//! Each operation maps to the session's write paths. What EWF keeps beside the drawing (the tag record of a device, the
//! pin names in its symbol record, the contacts of a coil, the article count) these paths keep up already.
//! EWF tells a wire from a drawn line only by its look (at least 1 pt and not dashed `5_3`, see
//! [`crate::estimate::is_wire`]): a wire thinner than that, or a drawn line that thick, is refused.

use super::{default_line_style, Session, Transform};
use crate::style::{Attr, Style};
use kxmodel::edit::{plain_follow, Applied, Edit, EditError, Rgb, Store, Stroke, Turn, Wires};
use kxmodel::{DevPart, ElementId, Field, Sheet, SheetId, What, P};
use std::sync::Arc;

/// EWF style of a stroke (the defaults of new drawing objects otherwise).
pub fn style_of_stroke(s: &Stroke) -> Style {
    let mut st = default_line_style();
    st.set(Attr::Lsize, &crate::num::fmt_num(s.width));
    let Rgb(r, g, b) = s.color;
    st.set(Attr::Lcolor, &if (r, g, b) == (0, 0, 0) { "0".to_string() } else { format!("&00{r:02X}{g:02X}{b:02X}") });
    st.set(Attr::Lkind, &if s.dash.is_empty() { "0".to_string() } else { s.dash.iter().map(|d| crate::num::fmt_num(*d)).collect::<Vec<_>>().join("_") });
    st
}

/// Stroke of an EWF style.
pub fn stroke_of_style(st: &Style) -> Stroke {
    let c = st.get(Attr::Lcolor).map(crate::draw::Color::parse).unwrap_or(crate::draw::Color::BLACK);
    Stroke { width: st.lsize(), color: Rgb(c.0, c.1, c.2), dash: crate::draw::dash_of(st.lkind()) }
}

/// Would EWF read a line of this look as a wire?
fn reads_as_wire(st: &Style) -> bool {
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

    fn moved(&mut self, num: i64, sheet: SheetId, ids: &[ElementId], by: P, wires: Wires) -> Result<(), EditError> {
        self.all_there(num, ids)?;
        let all = self.expand_groups(num, ids);
        match wires {
            Wires::Stay => {
                let follow = self.follow_wires;
                self.follow_wires = false;
                self.move_objects(num, &all, by[0], by[1]);
                self.follow_wires = follow;
            }
            Wires::Follow => {
                let m = self.model_of(num, sheet)?;
                let grid = self.doc(num).map(|d| d.header().grid).filter(|g| *g > 0.0).unwrap_or(10.0);
                match self.router.clone() {
                    Some(r) => {
                        let route = r.follow(&m, &all, by, grid);
                        self.move_with_wires(num, &all, by, &*route, true);
                    }
                    None => self.move_with_wires(num, &all, by, &plain_follow, true),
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
            Edit::AddWire { from: a, to: b, stroke, .. } => {
                let st = stroke.as_ref().map(style_of_stroke).unwrap_or_else(default_line_style);
                if !reads_as_wire(&st) {
                    return Err(EditError::Refused("Eine Leitung ist in EWF mindestens 1 pt breit und nicht gestrichelt (5_3); dünner wäre sie nur eine Linie.".into()));
                }
                let id = self.add_line(num, *a, *b, &st).ok_or(EditError::NoSheet(sheet))?;
                self.auto_junctions(num, &[id]);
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
                let file = self.symbol_lookup.as_ref().and_then(|f| f(symbol)).ok_or_else(|| EditError::NoSymbol(symbol.clone()))?;
                self.place_symbol(num, &file, *at, tag.as_deref()).ok_or_else(|| EditError::Refused(format!("Das Symbol «{symbol}» liess sich nicht setzen.")))?;
            }
            Edit::Move { ids, by, wires, .. } => self.moved(num, sheet, ids, *by, *wires)?,
            Edit::Turn { ids, turn, .. } => {
                self.all_there(num, ids)?;
                self.rotate_symbols(num, ids, transform(*turn));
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
        }
        Ok(Applied { new: self.added_since(num, from) })
    }

    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        self.model(self.sheet_num(sheet)?)
    }
}
