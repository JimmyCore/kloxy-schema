//! Drawing and editing on the page: tools, wires, shapes, terminals, inserting, moving,
//! modifying, clipboard, search and cross references. Everything that creates or changes page objects.

pub(crate) mod align;
pub mod array;
pub mod autoconnect;
mod bounds;
pub mod clipboard;
pub(crate) mod feedback;
mod hover;
pub mod insert;
#[cfg(test)]
mod line_tests;
/// The cases also draw on a test area far beside the form (from 4000) and close to the edge. The page is the
/// sheet (rule `OffSheet` in `kxsdk::rules`, checked there against the real sheet); so the test page gets a
/// sheet that holds form and test area.
#[cfg(test)]
pub(crate) fn big_test_page(w: &mut crate::workspace::Workspace, page: i64) {
    let s = w.doc.session.as_mut().expect("Projekt offen");
    s.ensure_loaded(page).expect("Blatt");
    s.doc_mut(page).expect("Blatt").set_header("paper", "-10000 -10000 30000 30000");
    w.doc.touch(page);
}
pub mod linetool;
pub mod modify;
pub mod moving;
mod multi;
pub mod pagejob;
#[cfg(test)]
mod pagejob_tests;
pub mod place;
#[cfg(test)]
mod place_tests;
pub mod protect;
pub mod search;
mod selecttool;
pub mod shapes;
pub mod snap;
#[cfg(test)]
mod snap_tests;
pub mod terminals;
pub mod tools;
pub(crate) mod tools_place;
pub mod wire;
pub mod wires;
pub mod xlink;

/// Caches of the drawing tools per page and revision.
#[derive(Default)]
pub(crate) struct DrawCaches {
    /// snap candidates (see `snap`)
    pub(crate) snap: snap::SnapCache,
    /// wire geometry for the preview of the wire tool and hover (see `linetool`)
    pub(crate) geom: linetool::GeomCache,
    pub(crate) hover: hover::HoverCache,
    /// net graph of a page (connection proposals, see `autoconnect`)
    pub(crate) net: std::cell::RefCell<Option<(i64, u64, std::rc::Rc<kxewf::session::nets::PageGraph>)>>,
    /// anchor points of the selection per page, revision and selection (see `feedback`)
    pub(crate) grip: feedback::GripCache,
}

/// Jumping along references.
#[derive(Default)]
pub(crate) struct Jumps {
    /// visited references (Alt+←/→)
    pub(crate) history: xlink::NavState,
    /// the jump request to the UI
    pub(crate) goto: Option<xlink::Goto>,
    /// page from which a reference with several targets is chosen
    pub(crate) from: i64,
}
