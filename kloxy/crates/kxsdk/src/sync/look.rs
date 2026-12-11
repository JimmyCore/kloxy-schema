//! Comparing how things are drawn, and the looks that turn one into the other.

use kxmodel::edit::{Appearance, Look, Rgb, Stroke, TextLook};
use kxmodel::{Align, P};

/// Two lengths in pt that are the same: stores round differently in the last digit.
pub(super) fn near(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.06
}

pub(super) fn near_pt(a: P, b: P) -> bool {
    near(a[0], b[0]) && near(a[1], b[1])
}

/// How a text is drawn: size, weight, font and justification as the model reads them, the rest from the drawing.
pub(super) fn text_look(app: Option<&Appearance>, size: f64, bold: bool, font: &str, align: Option<Align>) -> TextLook {
    let drawn = app.and_then(|a| a.text.clone()).unwrap_or(TextLook { size, font: font.to_string(), bold, italic: false, color: Rgb::default(), align, turn: 0.0, line: 1.0, spacing: 0.0 });
    TextLook { size, bold, font: font.to_string(), align, ..drawn }
}

/// The looks that turn a text drawn as `have` into one drawn as `want`; what the store cannot tell (an empty font, no
/// justification) is left as it is.
pub(super) fn text_look_edits(have: &TextLook, want: &TextLook) -> Vec<Look> {
    let mut out = Vec::new();
    if !near(have.size, want.size) {
        out.push(Look::TextSize(want.size));
    }
    if !want.font.is_empty() && have.font != want.font {
        out.push(Look::Font(want.font.clone()));
    }
    if have.bold != want.bold {
        out.push(Look::Bold(want.bold));
    }
    if have.italic != want.italic {
        out.push(Look::Italic(want.italic));
    }
    if have.color != want.color {
        out.push(Look::TextColor(want.color));
    }
    if want.align.is_some() && have.align != want.align {
        out.extend(want.align.map(Look::Align));
    }
    out
}

/// Do the two texts differ in a way no look can change (turned, spaced)?
pub(super) fn text_shape_differs(have: &TextLook, want: &TextLook) -> bool {
    !near(have.turn, want.turn) || !near(have.line, want.line) || !near(have.spacing, want.spacing)
}

/// The looks that turn a line drawn as `have` into one drawn as `want`.
pub(super) fn stroke_edits(have: &Stroke, want: &Stroke) -> Vec<Look> {
    let mut out = Vec::new();
    if !near(have.width, want.width) {
        out.push(Look::LineWidth(want.width));
    }
    if have.color != want.color {
        out.push(Look::LineColor(want.color));
    }
    if have.dash.len() != want.dash.len() || have.dash.iter().zip(&want.dash).any(|(a, b)| !near(*a, *b)) {
        out.push(Look::Dash(want.dash.clone()));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn look() -> TextLook {
        TextLook { size: 3.5, font: "Arial".into(), bold: false, italic: false, color: Rgb(0, 0, 0), align: None, turn: 0.0, line: 1.0, spacing: 0.0 }
    }

    #[test]
    fn text_looks_that_are_alike_need_no_edit_and_each_difference_one() {
        assert!(text_look_edits(&look(), &look()).is_empty());
        let want = TextLook { size: 5.0, bold: true, color: Rgb(1, 2, 3), align: Some(Align::Right), ..look() };
        assert_eq!(text_look_edits(&look(), &want), vec![Look::TextSize(5.0), Look::Bold(true), Look::TextColor(Rgb(1, 2, 3)), Look::Align(Align::Right)]);
        // a font or justification the other store does not state is not asked for
        let blank = TextLook { font: String::new(), align: None, ..look() };
        assert!(text_look_edits(&look(), &blank).is_empty());
    }

    #[test]
    fn strokes_differ_by_width_colour_and_dash() {
        let a = Stroke { width: 1.0, color: Rgb(0, 0, 0), dash: vec![] };
        let b = Stroke { width: 0.5, color: Rgb(9, 9, 9), dash: vec![2.0, 1.0] };
        assert!(stroke_edits(&a, &a).is_empty());
        assert_eq!(stroke_edits(&a, &b), vec![Look::LineWidth(0.5), Look::LineColor(Rgb(9, 9, 9)), Look::Dash(vec![2.0, 1.0])]);
    }

    #[test]
    fn a_turned_text_is_not_one_a_look_can_change() {
        assert!(text_shape_differs(&look(), &TextLook { turn: 90.0, ..look() }));
        assert!(!text_shape_differs(&look(), &look()));
    }

    #[test]
    fn the_model_gives_size_weight_font_and_justification_and_the_drawing_the_rest() {
        let app = Appearance { text: Some(TextLook { size: 9.0, italic: true, bold: false, align: None, ..look() }), ..Default::default() };
        let l = text_look(Some(&app), 3.5, true, "Mono", Some(Align::Center));
        assert_eq!((l.size, l.bold, l.italic, l.font.as_str(), l.align), (3.5, true, true, "Mono", Some(Align::Center)));
    }
}
