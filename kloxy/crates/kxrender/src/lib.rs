//! Rendering for the core: the picture of a page for the UI and the output of pages as PDF and DXF. The draw list of
//! an EWF page comes from `kxewf::draw`; here it is put together, encoded and written. Functions take a session.

pub mod output;
pub mod picture;
