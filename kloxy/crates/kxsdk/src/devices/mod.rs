//! Devices and their views: which connections a device has, where each is shown, and what is wrong with that.
//!
//! A device carries the tag; every placement is a view of it. Further terminals of a strip and contacts of a coil
//! reach their device through their main symbol.

mod connections;
mod findings;
mod linking;
pub mod mounting;
mod naming;
pub mod types;

pub use connections::{connections, views, Shown};
pub use findings::{findings, is_loose, loose_on, DeviceFinding};
pub use linking::{add_terminal, frame, link, link_candidates, make_view};
pub use naming::tag_renames_device;
pub use types::{article_of, type_of, typed_connections, TypedConn};

#[cfg(test)]
mod tests;
#[cfg(test)]
mod types_tests;
