//! SVG export of a document.

use crate::doc::Doc;
use crate::draw::{doc_items_with, LogoResolver};

pub use kxprint::svg::items_svg;

pub fn to_svg(doc: &Doc, logos: &dyn LogoResolver) -> String {
    to_svg_with(doc, logos, &())
}

/// SVG with list contents (parts list, terminal plan …) from `lists`.
pub fn to_svg_with(doc: &Doc, logos: &dyn LogoResolver, lists: &dyn crate::lists::ListSource) -> String {
    let h = doc.header();
    items_svg(h.paper[2], h.paper[3], doc_items_with(doc, logos, lists))
}
