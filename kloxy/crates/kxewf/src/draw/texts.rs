//! Text primitives of EWF objects; the layout is the model's (`kxmodel::draw::text_prim`).

use super::prim::{parse_color, Color, Prim};
use crate::doc::Obj;
use crate::raw::Line;
use crate::style::{Attr, Style};
use crate::text;

pub use kxmodel::draw::{text_width_set, wrap_text, wrap_text_set, TextStyle};
pub use kxmodel::text_width;

/// Screen hint for an empty field (what belongs there): grey and italic at the field's place. Never part of
/// [`doc_items`] (the hints are not printed and not exported).
pub fn hint_prim(o: &Obj, label: &str) -> Option<Prim> {
    let mut rect = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
    // an empty field may have been shrunk to nothing: give the hint room (the justified edge stays)
    let need = label.chars().count() as f64 * o.style.tsize() * 0.55;
    if rect[2].abs() < need {
        let grow = need - rect[2].abs();
        match o.style.tjust() {
            2 => rect[0] -= grow,
            1 => rect[0] -= grow / 2.0,
            _ => {}
        }
        rect[2] = need;
    }
    let mut p = text_prim(&o.style, &rect, label.to_string());
    if let Prim::Text { italic, color, .. } = &mut p {
        *italic = true;
        *color = Color(150, 150, 150);
    }
    Some(p)
}

pub(super) fn text_prim(st: &Style, rect: &[f64], s: String) -> Prim {
    let r = [rect[0], rect[1], rect.get(2).copied().unwrap_or(0.0), rect.get(3).copied().unwrap_or(st.tsize())];
    kxmodel::draw::text_prim(&text_style(st), &r, s)
}

/// The look of an EWF text style in drawing terms.
pub(super) fn text_style(st: &Style) -> TextStyle {
    let face = st.tface();
    TextStyle {
        size: st.tsize(),
        bold: face & 1 != 0,
        italic: face & 2 != 0,
        font: st.get(Attr::Tfont).unwrap_or("Helvetica").to_string(),
        color: st.get(Attr::Tcolor).map(parse_color).unwrap_or(Color::BLACK),
        just: st.tjust(),
        line: st.tline(),
        rotate: st.rotate(),
        kern: st.tkern(),
    }
}

pub(super) fn payload_text(l: &Line) -> String {
    l.payload.as_ref().map(|p| text::payload_to_display(&text::decode(p))).unwrap_or_default()
}
