//! Turns documents into simple drawing primitives (polylines and texts)
//! in page coordinates (points, y up). GUI independent.

mod lists;
mod objects;
mod prim;
mod stream;
mod texts;

pub(crate) use kxmodel::draw::shapes::rect_pts;
pub(crate) use objects::PROJECT_LOGO;
pub use objects::{doc_items, doc_items_with, object_prims, object_prims_with, LogoResolver};
pub(crate) use prim::dash_of;
pub use prim::{parse_color, Color, Fill, Item, Prim, Stroke, P};
pub use stream::{stream_prims, symbol_prims, symbol_prims_ops};
pub use texts::{hint_prim, text_width, text_width_set, wrap_text, wrap_text_set, TextStyle};
