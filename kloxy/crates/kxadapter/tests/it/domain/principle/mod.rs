//! The principle code of `kxsdk` (pipes, arrows, the pipe network, text groups, data point marks, typicals) on EWF
//! sheets with symbols from the EWF libraries.

mod arrows;
mod graph;
mod labels;
mod marks;
mod media;
mod typicals;

use kxewf::session::Session;
use kxmodel::library::Library;

/// Adds sheet `page` titled `title` with the frame of sheet `frame` (its locked objects) and nothing else.
pub(super) fn principle_sheet(s: &mut Session, frame: i64, page: i64, title: &str) {
    s.ensure_loaded(frame).unwrap();
    let mut doc = s.doc(frame).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(page, doc, title).unwrap();
}

/// A library of the EWF sample data by name (`HLK-Technik`, `Elektrotechnik` …).
pub(super) fn ewf_library(name: &str) -> Library {
    Library::open(&super::vendor().join(format!("MacSchema_Data/Bibliotheken/{name}.ewl")))
}

/// The placement of the symbol among the objects `range` of sheet `page`.
pub(super) fn placement_in(s: &Session, page: i64, range: &[kxmodel::ElementId]) -> kxmodel::PlacementId {
    let d = s.doc(page).unwrap();
    d.objs(range).into_iter().find_map(|o| (o.raw_kind() == "Symb").then(|| o.raw_int("sym")).flatten()).map(kxewf::devices::placement_id).unwrap()
}
