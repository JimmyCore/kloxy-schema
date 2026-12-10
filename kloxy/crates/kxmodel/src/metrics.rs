//! Text measures that every format shares.

/// Approximate Helvetica advance width (em units).
fn char_em(c: char) -> f64 {
    match c {
        ' ' | 'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | 'I' => 0.278,
        'f' | 't' | 'r' | '(' | ')' | '-' | '/' | '[' | ']' => 0.333,
        'W' => 0.944,
        'k' | 'v' | 'x' | 'y' | 'z' | 'c' | 's' => 0.5,
        'm' | 'M' | 'w' => 0.833,
        c if c.is_ascii_uppercase() => 0.667,
        _ => 0.556,
    }
}

/// Generously estimated width in pt of one line of text (for sizing new text fields: better a little too wide).
pub fn text_width(s: &str, size: f64) -> f64 {
    s.chars().map(char_em).sum::<f64>() * size
}

/// The width a text field gets when it is fitted to its text (lines split at a line break): the widest line, rounded
/// up, plus 1 pt.
pub fn fitted_width(text: &str, size: f64) -> f64 {
    text.split('\n').map(|l| text_width(l, size)).fold(0.0, f64::max).ceil() + 1.0
}

/// Width and height of the box a new free text of `size` gets: the widest line, rounded up, plus 2 pt; a line per line.
pub fn new_text_box(text: &str, size: f64) -> (f64, f64) {
    let w = text.split('\n').map(|l| text_width(l, size)).fold(0.0, f64::max).ceil() + 2.0;
    (w, (size * text.split('\n').count() as f64).ceil())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fitted_field_is_as_wide_as_its_widest_line() {
        assert_eq!(fitted_width("", 10.0), 1.0);
        assert_eq!(fitted_width("iii\nmm", 10.0), (2.0 * 8.33f64).ceil() + 1.0);
        assert!(text_width("Wi", 10.0) > text_width("ii", 10.0));
    }

    #[test]
    fn a_new_text_box_holds_every_line() {
        assert_eq!(new_text_box("iii\nmm", 10.0), ((2.0 * 8.33f64).ceil() + 2.0, 20.0));
        assert_eq!(new_text_box("", 9.5), (2.0, 10.0));
    }
}
