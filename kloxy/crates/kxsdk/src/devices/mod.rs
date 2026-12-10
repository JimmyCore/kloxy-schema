//! Devices and their views: which connections a device has, where each is shown, and what is wrong with that.
//!
//! A device carries the tag; every placement is a view of it. Further terminals of a strip and contacts of a coil
//! reach their device through their main symbol.

mod connections;
mod findings;
mod linking;
mod naming;

pub use connections::{connections, views, Shown};
pub use findings::{findings, is_loose, loose_on, DeviceFinding};
pub use linking::{add_terminal, frame, link, link_candidates, make_view};
pub use naming::tag_renames_device;

#[cfg(test)]
mod tests;
