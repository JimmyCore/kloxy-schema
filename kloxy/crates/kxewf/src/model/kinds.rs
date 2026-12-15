//! Object kinds of the sheet file.

use crate::doc::Doc;
use kxmodel::ListOf;

pub use kxmodel::kindcode::{field_from_kind, field_kind, is_title_field, kind_name, list_of, KindCode};

/// Renumbers list objects of kind `of`: the first shows entry `first`, every further one continues.
pub fn renumber_lists(doc: &mut Doc, of: ListOf, first: usize) {
    let mut next = first;
    for o in doc.objects.iter_mut().filter(|o| o.raw_kind() == "List" && list_of(&o.raw_get("kind").unwrap_or_default()) == of) {
        let rows = o.rec.lines.iter().filter(|l| l.key() == b"row").count();
        o.rec.set("first", &next.to_string());
        next += rows;
    }
}
