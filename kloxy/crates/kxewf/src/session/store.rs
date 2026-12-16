//! The EWF session as a store of model operations ([`kxmodel::edit`]).
//!
//! Each operation maps to the session's write paths. What EWF keeps beside the drawing (the tag record of a device, the
//! pin names in its symbol record, the contacts of a coil, the article count) these paths keep up already.
//! EWF tells a wire from a drawn line only by its look (at least 1 pt and not dashed `5_3`, see
//! [`crate::estimate::is_wire`]): a wire thinner than that, or a drawn line that thick, is refused.

use super::{default_line_style, Session, Transform};
use crate::library::SymbolFile;
use crate::style::{Attr, Style};
use kxmodel::edit::{
    plain_follow, Applied, Book, Edit, EditError, Figure, Fill, HeadData, History, Look, RegisterEdit, Rgb, SheetEdit, SheetInfo, Splice, Store, Stroke, Symbol, SymbolBody, SymbolDef, Turn, Undo,
    Wires,
};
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
    let c = st.get(Attr::Lcolor).map(crate::draw::parse_color).unwrap_or(crate::draw::Color::BLACK);
    Stroke { width: st.lsize(), color: Rgb(c.0, c.1, c.2), dash: crate::draw::dash_of(st.lkind()) }
}

/// Fill of an EWF style: kind 0 or none is no fill, 8 the paper, every other kind its colour.
fn fill_of_style(st: &Style) -> Fill {
    match st.get(Attr::Fkind).map(str::trim) {
        None | Some("") | Some("0") => Fill::None,
        Some("8") => Fill::Paper,
        Some(_) => {
            let c = st.get(Attr::Fcolor).map(crate::draw::parse_color).unwrap_or(crate::draw::Color::BLACK);
            Fill::Color(Rgb(c.0, c.1, c.2))
        }
    }
}

/// The figure of a drawn object: the counterpart of [`figure`]. An arc is a figure only as the quarter circle the
/// operations draw; other arcs and kinds have none.
fn figure_of(o: &crate::doc::Obj) -> Option<Figure> {
    let kind = o.raw_kind();
    let rect = o.raw_nums("rect").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]]);
    let corners = |r: [f64; 4]| ([r[0], r[1]], [r[0] + r[2], r[1] + r[3]]);
    match crate::style::base_kind(&kind) {
        "Line" if kind.ends_with("_arr") => o.raw_nums("line").filter(|v| v.len() >= 4).map(|v| Figure::Arrow { from: [v[0], v[1]], to: [v[2], v[3]] }),
        "Rect" => rect.map(corners).map(|(a, b)| Figure::Rect { a, b }),
        "RRect" => rect.map(corners).map(|(a, b)| Figure::RoundRect { a, b }),
        "Oval" => rect.map(corners).map(|(a, b)| Figure::Oval { a, b }),
        "Poly" => {
            let pts: Vec<P> = o.rec.lines.iter().filter(|l| l.key() == b"pt").filter_map(|l| crate::num::parse_nums(l.value()).get(..2).map(|v| [v[0], v[1]])).collect();
            (pts.len() >= 2).then_some(Figure::Polygon(pts))
        }
        "Arc" => {
            let r = rect?;
            if o.raw_int("arc") != Some(90) {
                return None;
            }
            let start = o.raw_int("ang")?;
            let (rx, ry) = (r[2] / 2.0, r[3] / 2.0);
            let c = [r[0] + rx, r[1] + ry];
            // the corners `add_shape` takes for a quarter circle: `from` above or below the centre, `to` beside it
            let (dy, dx) = match start {
                0 => (ry, rx),
                90 => (-ry, rx),
                180 => (-ry, -rx),
                270 => (ry, -rx),
                _ => return None,
            };
            Some(Figure::Arc { from: [c[0], c[1] + dy], to: [c[0] + dx, c[1]] })
        }
        _ => None,
    }
}

impl Session {
    /// How element `id` of sheet `num` is drawn: stroke and fill of lines, wires and figures, the figure, the look of
    /// texts. `None` when the element is not there.
    pub fn appearance(&self, num: i64, id: ElementId) -> Option<kxmodel::edit::Appearance> {
        Some(appearance_of(self.doc(num)?.obj(id)?))
    }

    /// The look of every element of sheet `num`, in one pass.
    pub fn appearances(&self, num: i64) -> std::collections::HashMap<ElementId, kxmodel::edit::Appearance> {
        self.doc(num).map(appearances).unwrap_or_default()
    }
}

/// The box of a `rect` line as x0, y0, x1, y1.
fn rect4(o: &crate::doc::Obj) -> Option<[f64; 4]> {
    o.raw_nums("rect").filter(|v| v.len() >= 4).map(|v| [v[0].min(v[0] + v[2]), v[1].min(v[1] + v[3]), v[0].max(v[0] + v[2]), v[1].max(v[1] + v[3])])
}

fn appearance_of(o: &crate::doc::Obj) -> kxmodel::edit::Appearance {
    let st = &o.style;
    let kind = o.raw_kind();
    let base = crate::style::base_kind(&kind);
    let drawn = matches!(base, "Line" | "Rect" | "RRect" | "Oval" | "Poly" | "Arc");
    let text = (o.text().is_some() || st.get(Attr::Tsize).is_some()).then(|| {
        let c = st.get(Attr::Tcolor).map(crate::draw::parse_color).unwrap_or(crate::draw::Color::BLACK);
        kxmodel::edit::TextLook {
            size: st.tsize(),
            font: st.get(Attr::Tfont).unwrap_or("").trim().to_string(),
            bold: st.tface() & 1 == 1,
            italic: st.tface() & 2 == 2,
            color: Rgb(c.0, c.1, c.2),
            align: match st.get(Attr::Tjust).and_then(|v| v.trim().parse::<i64>().ok()).or_else(|| o.raw_int("tjust")) {
                Some(0) => Some(Align::Left),
                Some(1) => Some(Align::Center),
                Some(2) => Some(Align::Right),
                _ => None,
            },
            turn: st.rotate(),
            line: st.tline(),
            spacing: st.tkern(),
        }
    });
    kxmodel::edit::Appearance {
        stroke: drawn.then(|| stroke_of_style(st)),
        fill: if drawn { fill_of_style(st) } else { Fill::None },
        figure: figure_of(o),
        text,
        outline: o.bbox(),
        text_box: rect4(o),
    }
}

/// The look of every element of a sheet, by id.
pub fn appearances(doc: &crate::doc::Doc) -> std::collections::HashMap<ElementId, kxmodel::edit::Appearance> {
    doc.ids().into_iter().zip(&doc.objects).map(|(id, o)| (ElementId::from_u32(id), appearance_of(o))).collect()
}

/// The symbol file of a definition; refuses one that does not read.
pub fn read_symbol(def: &SymbolDef) -> Result<SymbolFile, EditError> {
    match &def.body {
        SymbolBody::Ewf(bytes) => SymbolFile::parse(bytes).map_err(|e| EditError::Refused(format!("Das Symbol «{}» ist nicht lesbar: {e}", def.name))),
        SymbolBody::Own(own) => crate::symdef::symbol_file_of(own).map_err(|e| EditError::Refused(format!("Das Symbol «{}» ist nicht lesbar: {e}", def.name))),
    }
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

    /// The placement the element `part` belongs to.
    fn placement_of_part(&self, num: i64, sheet: SheetId, part: ElementId) -> Result<kxmodel::PlacementId, EditError> {
        self.model_of(num, sheet)?.device_of(part).and_then(|d| d.placement).ok_or(EditError::WrongElement(part, "kein Teil eines Geräts"))
    }

    /// The library file of `symbol`.
    fn symbol_file(&self, symbol: &Symbol) -> Result<SymbolFile, EditError> {
        match symbol {
            Symbol::Named(n) => self.symbol_lookup.as_ref().and_then(|f| f(n)).ok_or_else(|| EditError::NoSymbol(n.clone())),
            Symbol::Defined(d) => read_symbol(d),
        }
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
        let dev = m.group_of(device).ok_or(EditError::WrongElement(device, "kein Teil eines Geräts"))?;
        dev.text(field).map(|t| t.id).ok_or(EditError::WrongElement(device, "ein Gerät ohne dieses Textfeld"))
    }

    /// Wire pieces in order; with `junctions` the dots for all of them after the last.
    fn wires(&mut self, num: i64, sheet: SheetId, pieces: &[(P, P)], stroke: Option<&Stroke>, junctions: bool) -> Result<(), EditError> {
        self.wires_styled(num, sheet, pieces, stroke.map(style_of_stroke).unwrap_or_else(default_line_style), junctions)
    }

    /// Wire pieces of style `st`.
    fn wires_styled(&mut self, num: i64, sheet: SheetId, pieces: &[(P, P)], st: Style, junctions: bool) -> Result<(), EditError> {
        if !reads_as_wire(&st) {
            return Err(kxmodel::edit::thin_wire());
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

/// The book of an EWF project: its pages, through the page functions of the session.
impl Book for Session {
    fn devices(&self) -> Arc<kxmodel::Devices> {
        Session::devices(self)
    }

    fn sheets(&self) -> Vec<SheetInfo> {
        self.page_list().into_iter().map(|(number, title)| SheetInfo { number, title }).collect()
    }

    fn open_sheet(&mut self, number: i64) -> Option<SheetId> {
        self.ensure_loaded(number).ok()?;
        self.sheet_id(number)
    }

    fn sheet_of(&self, number: i64) -> Option<SheetId> {
        self.sheet_id(number)
    }

    fn is_principle(&self, number: i64) -> bool {
        self.is_principle_sheet(number)
    }

    fn tag_of(&self, sym: kxmodel::PlacementId, page: i64) -> String {
        Session::tag_of(self, sym, page)
    }

    fn head(&self, sheet: SheetId) -> Option<HeadData> {
        let p = self.page_settings(self.sheet_num(sheet)?)?;
        Some(HeadData { title: p.title, plant: p.anl, place: p.ort, index: p.idx, created: self.page_created(self.sheet_num(sheet)?).unwrap_or_default() })
    }

    fn form_definition(&mut self, sheet: SheetId) -> Option<std::sync::Arc<kxmodel::edit::FormDef>> {
        let number = self.sheet_num(sheet)?;
        self.ensure_loaded(number).ok()?;
        let mut doc = self.doc(number)?.clone();
        doc.objects.retain(|o| o.is_locked());
        Some(std::sync::Arc::new(kxmodel::edit::FormDef { name: format!("Blatt {number}"), body: kxmodel::edit::SymbolBody::Ewf(doc.to_bytes()) }))
    }

    fn form(&self, sheet: SheetId) -> Option<kxmodel::form::layout::Form> {
        let m = self.model(self.sheet_num(sheet)?)?;
        Some(kxmodel::form::layout::Form::of(&m.header.format, &m))
    }

    fn break_points(&self) -> Vec<kxmodel::breaks::BreakPoint> {
        self.break_records().into_iter().filter(|(_, known)| *known).map(|(b, _)| b).collect()
    }

    fn cabinets(&mut self) -> kxmodel::Cabinets {
        Session::cabinets(self)
    }

    fn apply_cabinet(&mut self, edit: &kxmodel::CabinetEdit) -> Result<(), EditError> {
        Session::apply_cabinet(self, edit)
    }

    fn apply_sheet(&mut self, edit: &SheetEdit) -> Result<Option<SheetId>, EditError> {
        let refused = |e: std::io::Error| EditError::Refused(e.to_string());
        match edit {
            SheetEdit::Add { number, title, form } => {
                let bytes = form.body.ewf().ok_or_else(|| EditError::Refused(format!("Das Formular «{}» ist kein EWF-Formular.", form.name)))?;
                let doc = crate::doc::Doc::parse(bytes).map_err(|e| EditError::Refused(format!("Das Formular «{}» ist nicht lesbar: {e}", form.name)))?;
                self.add_page_doc(*number, doc, title).map_err(refused)?;
                Ok(self.sheet_id(*number))
            }
            SheetEdit::Delete { sheet } => {
                let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                self.remove_page(num).map_err(refused)?;
                Ok(None)
            }
            SheetEdit::SetHead { sheet, head } => {
                let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                let h = head.clone();
                self.set_page_settings(num, &super::PageSettings { title: h.title, anl: h.plant, ort: h.place, idx: h.index });
                if !h.created.is_empty() {
                    self.set_page_created(num, &h.created);
                }
                Ok(None)
            }
            SheetEdit::SetPlace { sheets, plant, place } => {
                for sheet in sheets {
                    let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                    self.change_anl_ort(num, num, plant.as_deref(), place.as_deref()).map_err(refused)?;
                }
                Ok(None)
            }
            SheetEdit::Copy { sheet, number, title, swaps, along } => {
                let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                self.copy_page(num, *number, title, swaps, along).map_err(refused)?;
                Ok(self.sheet_id(*number))
            }
            SheetEdit::SetForm { sheet, form } => {
                let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                let bytes = form.body.ewf().ok_or_else(|| EditError::Refused(format!("Das Formular «{}» ist kein EWF-Formular.", form.name)))?;
                let doc = crate::doc::Doc::parse(bytes).map_err(|e| EditError::Refused(format!("Das Formular «{}» ist nicht lesbar: {e}", form.name)))?;
                self.replace_form(num, &doc).map_err(refused)?;
                self.refresh_cross_refs().map_err(refused)?;
                Ok(None)
            }
            SheetEdit::Renumber { sheet, number } => {
                let num = self.sheet_num(*sheet).ok_or(EditError::NoSheet(*sheet))?;
                self.move_page(num, *number).map_err(refused)?;
                Ok(None)
            }
            SheetEdit::LinkBreaks => {
                self.reassign_breaks().map_err(refused)?;
                self.refresh_cross_refs().map_err(refused)?;
                Ok(None)
            }
        }
    }

    /// EWF holds a cable only as a cable symbol on a sheet, with its data in the symbol.
    fn apply_register(&mut self, _: &RegisterEdit) -> Result<Option<kxmodel::CableId>, EditError> {
        Err(EditError::Refused(EWF_CABLES.into()))
    }
}

/// Why an EWF project refuses a cable without a sheet.
pub const EWF_CORES: &str = "In EWF-Schemas zeigt ein Adersymbol auf dem Leiter, welche Ader ihn führt: die Ader als Angabe am Leiter geht nur in KXS-Schemas.";

/// Why an EWF project refuses the colour of a conductor.
pub const EWF_CONDUCTOR_COLORS: &str =
    "In EWF-Schemas hat ein Leiter nur die Strichfarbe der Zeichnung: die gewählte Leiterfarbe als Angabe am Leiter geht nur in KXS-Schemas. Die Ader eines Kabels lässt sich einfärben.";

pub const EWF_CABLES: &str = "In EWF-Schemas steht ein Kabel als Kabelsymbol auf einem Blatt: Kabel in der Liste anlegen, ändern oder löschen geht nur in KXS-Schemas.";

/// Undo steps of a session are its transactions (the state before, light) and the deltas between them.
impl History for Session {
    type Mark = super::Tx;
    type Step = super::Delta;

    fn mark(&self) -> super::Tx {
        self.begin()
    }

    fn since(&self, mark: &super::Tx) -> super::Delta {
        mark.delta(self)
    }

    fn same_state(a: &super::Tx, b: &super::Tx) -> bool {
        a.start().same_as(b.start())
    }

    fn rewind(&mut self, mark: super::Tx) {
        mark.rollback(self)
    }

    fn changes_since(&self, mark: &super::Tx) -> Vec<kxmodel::op::Change> {
        mark.changes(self)
    }

    fn sheets_at(mark: &super::Tx) -> Vec<(i64, String)> {
        mark.sheets()
    }

    fn model_at(&self, mark: &super::Tx, page: i64) -> Option<std::sync::Arc<kxmodel::Sheet>> {
        mark.model(self, page)
    }

    fn changed_pages(&self, mark: &super::Tx) -> Vec<i64> {
        mark.before().changed_pages(self)
    }

    fn settle(&mut self, mark: &super::Tx) {
        mark.settle(self)
    }
}

impl Undo<Session> for super::Delta {
    fn revert(&self, s: &mut Session) -> usize {
        super::Delta::revert(self, s)
    }

    fn apply(&self, s: &mut Session) -> usize {
        super::Delta::apply(self, s)
    }

    fn changes(&self) -> Vec<kxmodel::op::Change> {
        super::Delta::changes(self)
    }

    fn touched(&self) -> Vec<(i64, kxmodel::ElementId)> {
        super::Delta::touched(self)
    }

    fn is_empty(&self) -> bool {
        super::Delta::is_empty(self)
    }
}

impl kxmodel::edit::Looks for Session {
    fn appearances(&self, sheet: SheetId) -> std::collections::HashMap<ElementId, kxmodel::edit::Appearance> {
        self.sheet_num(sheet).map(|n| Session::appearances(self, n)).unwrap_or_default()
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
            Edit::Rewire { plan, junctions, .. } => {
                self.apply_wire_edit(num, plan, *junctions);
            }
            Edit::Resize { id, size, .. } => {
                self.all_there(num, &[*id])?;
                let r = self.obj_rect(num, *id).ok_or(EditError::WrongElement(*id, "ohne Rahmen"))?;
                self.set_obj_rect(num, *id, [r[0], r[1], size[0], size[1]]);
            }
            Edit::SplitWire { wire, at, .. } => {
                self.all_there(num, &[*wire])?;
                if !self.model_of(num, sheet)?.is_line(*wire) {
                    return Err(EditError::WrongElement(*wire, "keine Leitung"));
                }
                self.split_wire(num, *wire, *at).ok_or_else(|| EditError::Refused("Die Leitung lässt sich nur zwischen ihren Enden teilen.".into()))?;
            }
            Edit::AddLine { from: a, to: b, stroke, .. } => {
                let st = style_of_stroke(stroke);
                if reads_as_wire(&st) {
                    return Err(kxmodel::edit::thick_line());
                }
                self.add_line(num, *a, *b, &st).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::AddJunction { at, .. } => {
                self.add_point(num, *at).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::AddText { at, text, size, .. } => {
                self.add_text(num, *at, text, *size).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::Place { symbol, at, tag, turn, splice, .. } => {
                let file = self.symbol_file(symbol)?;
                let name = symbol.name();
                let ops: Vec<Transform> = turn.iter().map(|t| transform(*t)).collect();
                let placed = match splice {
                    Splice::Cut { keep } if ops.is_empty() && keep.is_empty() => self.place_symbol(num, &file, *at, tag.as_deref()),
                    // turned first, then cut at the turned pins
                    Splice::Cut { keep } => self.place_symbol_ops(num, &file, *at, tag.as_deref(), &ops, true, &keep.iter().copied().collect()),
                    Splice::Lay => self.place_symbol_ops(num, &file, *at, tag.as_deref(), &ops, false, &Default::default()),
                };
                placed.ok_or_else(|| EditError::Refused(format!("Das Symbol «{name}» liess sich nicht setzen.")))?;
            }
            Edit::Swap { device, symbol, .. } => {
                let file = self.symbol_file(symbol)?;
                self.all_there(num, &[*device])?;
                self.swap_symbol(num, *device, &file).map_err(EditError::Refused)?;
            }
            Edit::Redraw { device, symbol, .. } => {
                let file = self.symbol_file(symbol)?;
                self.all_there(num, &[*device])?;
                self.restyle_symbol(num, *device, &file).map_err(EditError::Refused)?;
            }
            Edit::Scale { device, percent, .. } => {
                self.all_there(num, &[*device])?;
                self.scale_device(num, *device, *percent).map_err(EditError::Refused)?;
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
                    let values: Vec<(Attr, String)> = look_values(look, &o.style).into_iter().filter(|(a, _)| takes.contains(a)).collect();
                    if o.raw_kind() == "Line" {
                        let mut after = o.style.clone();
                        values.iter().for_each(|(a, v)| after.set(*a, v));
                        if reads_as_wire(&o.style) != reads_as_wire(&after) {
                            return Err(kxmodel::edit::wire_kind_change());
                        }
                    }
                    set.extend(values.into_iter().map(|(a, v)| (*id, a, v)));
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
            Edit::RenameDevice { device, tag, .. } => {
                let m = self.model_of(num, sheet)?;
                let place = m.tagged_placement_of(*device).ok_or(EditError::WrongElement(*device, "kein Teil eines Geräts"))?;
                self.rename_device(place, tag).map_err(EditError::Refused)?;
            }
            Edit::Link { view, to, .. } => {
                let m = self.model_of(num, sheet)?;
                let place = m.device_of(*view).and_then(|d| d.placement).ok_or(EditError::WrongElement(*view, "kein Teil eines Geräts"))?;
                self.link_view(place, *to).map_err(EditError::Refused)?;
            }
            Edit::SplitStrip { terminal, rest, tag, .. } => {
                let m = self.model_of(num, sheet)?;
                let view = |id: &ElementId| m.device_of(*id).and_then(|d| d.placement).ok_or(EditError::WrongElement(*id, "kein Teil eines Geräts"));
                let rest: Vec<kxmodel::PlacementId> = rest.iter().map(view).collect::<Result<_, _>>()?;
                self.split_strip(view(terminal)?, &rest, tag).map_err(EditError::Refused)?;
            }
            Edit::SetArticle { device, article, .. } => {
                let m = self.model_of(num, sheet)?;
                let d = m.device_of(*device).ok_or(EditError::WrongElement(*device, "kein Teil eines Geräts"))?;
                // a device without a type text keeps its article all the same
                self.set_device_type(num, d.symbol, article);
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
                // the first type text is the article of the device; a further one shows something else (a maker) and is set alone
                let further_type = m.field_of(*text) == Some(&Field::Type) && m.device_of(*text).and_then(|d| d.text(&Field::Type)).is_some_and(|t| t.id != *text);
                if matches!(m.what(*text), What::Form) {
                    // a fixed text of the form fits its frame to the new text, a field keeps its frame
                    if m.form_items.iter().any(|f| f.id == *text && f.kind == kxmodel::FormKind::Other) {
                        self.set_text_alone(num, *text, to);
                    } else {
                        self.set_form_text(num, *text, to);
                    }
                } else if further_type {
                    self.set_text_alone(num, *text, to);
                } else if m.field_of(*text) == Some(&Field::Source) {
                    // the mirror of a contact keeps its frame
                    self.set_derived_text(num, *text, to);
                } else {
                    self.set_object_text(num, *text, to);
                }
            }
            Edit::SetNumberedText { device, number, text, .. } => {
                if !(1..=9).contains(number) {
                    return Err(EditError::Refused("Die Textnummer geht von 1 bis 9.".into()));
                }
                let m = self.model_of(num, sheet)?;
                let place = m.device_of(*device).and_then(|d| d.placement).ok_or(EditError::WrongElement(*device, "kein Teil eines Geräts"))?;
                self.set_sym_text(place, &format!("tx{number}"), text);
            }
            Edit::SetLock { ids, on, .. } => {
                self.all_there(num, ids)?;
                self.set_user_lock(num, ids, *on);
            }
            Edit::SetCore { .. } => return Err(EditError::Refused(EWF_CORES.into())),
            Edit::SetConductorColor { .. } => return Err(EditError::Refused(EWF_CONDUCTOR_COLORS.into())),
            Edit::LinkChannel { view, row, .. } => {
                let m = self.model_of(num, sheet)?;
                let place = m.group_of(*view).and_then(|d| d.placement).ok_or(EditError::WrongElement(*view, "kein Teil eines Geräts"))?;
                match row {
                    Some(row) => self.plc_link(place, *row).map_err(EditError::Refused)?,
                    None => {
                        self.plc_unlink(place);
                    }
                }
            }
            Edit::SeatChannel { row, card, index, address, pins, .. } => {
                let m = self.model_of(num, sheet)?;
                let place = m.group_of(*row).and_then(|d| d.placement).ok_or(EditError::WrongElement(*row, "kein Teil eines Geräts"))?;
                self.plc_setup_row(place, *card, *index, address, pins);
            }
            Edit::LinkPrinciple { view, master, .. } => {
                self.all_there(num, &[*view])?;
                let sub = self.placement_of_part(num, sheet, *view)?;
                self.link_sub(sub, *master, None).map_err(EditError::Refused)?;
            }
            Edit::UnlinkPrinciple { view, .. } => {
                self.all_there(num, &[*view])?;
                let sub = self.placement_of_part(num, sheet, *view)?;
                self.unlink_sub(sub).map_err(EditError::Refused)?;
            }
            Edit::FieldKey { field, key, .. } => {
                let m = self.model_of(num, sheet)?;
                self.all_there(num, &[*field])?;
                if !m.form_items.iter().any(|f| f.id == *field && matches!(f.kind, kxmodel::FormKind::Field(_))) {
                    return Err(EditError::WrongElement(*field, "kein Feld des Formulars"));
                }
                let slot = self.doc(num).and_then(|d| d.slot_of(field.as_u32())).ok_or(EditError::NoElement(*field))?;
                let doc: Option<&mut crate::doc::Doc> = self.doc_mut(num);
                if let Some(o) = doc.and_then(|d| d.objects.get_mut(slot)) {
                    o.set_field_key(&key.code());
                }
            }
            Edit::AddFormField { key, rect, size, .. } => {
                self.add_field(num, &key.code(), *rect, *size).ok_or(EditError::NoSheet(sheet))?;
            }
            Edit::SetPathGrid { first, count, .. } => {
                self.set_path_grid(num, *first, *count).map_err(|e| EditError::Refused(e.to_string()))?;
            }
            Edit::AddFields { view, fields, .. } => {
                self.all_there(num, &[*view])?;
                let sub = self.placement_of_part(num, sheet, *view)?;
                let m = self.model_of(num, sheet)?;
                let kinds: Vec<(&'static str, [f64; 2], f64)> = fields
                    .iter()
                    .filter(|n| !m.texts_of(sub).any(|t| t.field == n.field))
                    .map(|n| {
                        field_kind_of(&n.field)
                            .map(|k| (k, n.at, n.size))
                            .ok_or_else(|| EditError::Refused("Dieses Feld lässt sich nicht hinzufügen (Kennzeichen, Lage, Typ oder Text 1 bis 3).".into()))
                    })
                    .collect::<Result<_, _>>()?;
                self.add_sub_fields(sub, &kinds);
            }
        }
        Ok(Applied { new: self.added_since(num, from) })
    }

    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        self.model(self.sheet_num(sheet)?)
    }
}

/// The EWF kind of a field a linked symbol can be given.
fn field_kind_of(field: &kxmodel::Field) -> Option<&'static str> {
    Some(match field {
        kxmodel::Field::Tag => "sKen",
        kxmodel::Field::Location => "sLge",
        kxmodel::Field::Type => "sTyp",
        kxmodel::Field::Text(1) => "sTx1",
        kxmodel::Field::Text(2) => "sTx2",
        kxmodel::Field::Text(3) => "sTx3",
        _ => return None,
    })
}
