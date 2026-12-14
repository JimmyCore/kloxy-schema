//! Applying the text changes of a repair or of the follow-up to a store.

use super::TextFix;
use crate::edit::{Edit, EditError, Schematic};
use crate::What;

/// What applying text changes did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fixed {
    /// how many texts were set
    pub applied: usize,
    /// the changes the store would not take (a text of a locked free text, a text the store keeps elsewhere too), with why
    pub left: Vec<(TextFix, EditError)>,
}

/// Sets the texts of `fixes` with [`Edit::SetText`], so either store takes them the same way. A text no longer on its
/// sheet is skipped, a free text the person locked stays as it is, and a change the store refuses goes to
/// [`Fixed::left`]: the others are set all the same.
pub fn apply_text_fixes<S: Schematic + ?Sized>(s: &mut S, fixes: &[TextFix]) -> Fixed {
    let mut done = Fixed::default();
    for f in fixes {
        let Some(sheet) = s.open_sheet(f.page) else { continue };
        let Some(m) = s.sheet(sheet) else { continue };
        if !m.has(f.obj) || (m.user_locked.contains(&f.obj) && matches!(m.what(f.obj), What::Text(_))) {
            continue;
        }
        match s.apply(&Edit::SetText { sheet, text: f.obj, to: f.text.clone() }) {
            Ok(_) => done.applied += 1,
            Err(e) => done.left.push((f.clone(), e)),
        }
    }
    done
}
