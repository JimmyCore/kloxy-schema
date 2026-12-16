//! Output files of a draw list: PDF with links, DXF, SVG and PNG. They take what `kxmodel::draw` describes, whatever
//! format it was drawn from. `drawimport` reads a DXF or SVG drawing from outside into plain shapes.

#![forbid(unsafe_code)]

pub mod drawimport;
pub mod dxf;
pub mod pdf;
pub mod png;
pub mod svg;
