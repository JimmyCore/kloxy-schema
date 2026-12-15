//! Reader/writer for EWF text files.
//!
//! * [`raw`]   – lossless file structure (byte-identical round trip)
//! * [`num`]   – number list format
//! * [`text`]  – UTF-8 / MacRoman handling
//!
//! The readers take files from outside, so this crate has no `unsafe` code.

#![forbid(unsafe_code)]

pub mod cabview;
pub mod cloud;
pub mod devices;
pub mod doc;
pub mod draw;
pub use kxprint::drawimport;
pub mod estimate;
pub mod formdef;
pub mod image;
pub mod library;
pub mod lists;
pub mod model;
pub use kxmodel::num;
pub use kxprint::{dxf, pdf};
pub mod project;
pub mod raw;
pub mod revision;
pub mod session;
pub mod style;
pub mod svg;
pub mod symdef;
pub mod symdraw;
pub mod symio;
pub mod symwrite;
pub mod text;
