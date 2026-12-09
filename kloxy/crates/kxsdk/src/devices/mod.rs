//! Devices and their views: which connections a device has, where each is shown, and what is wrong with that.
//!
//! A device carries the tag; every placement is a view of it. Further terminals of a strip and contacts of a coil
//! reach their device through their main symbol.

mod connections;
mod findings;
mod naming;

pub use connections::{connections, views, Shown};
pub use findings::{findings, DeviceFinding};
pub use naming::tag_renames_device;

#[cfg(test)]
mod tests;
