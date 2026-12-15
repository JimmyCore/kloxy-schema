//! Helpers of the drawing tests: the sample project as its kloxy twin with an enlarged test sheet, and reads through the
//! model.

use crate::workspace::Workspace;
use kxmodel::ElementId;
use kxmodel::P;

/// The paper of a test sheet: it holds the form and the test area far beside it.
const PAPER: &str = "-10000 -10000 30000 30000";

/// Working copy of the sample project opened on its twin, the sheets `pages` with the large paper. The paper is set in
/// the project file before it opens: drawing a sheet on another form is an undo step, and the tests count steps.
pub(crate) fn open_enlarged(project: &std::path::Path, pages: &[i64]) -> Workspace {
    for page in pages {
        let file = project.join(kxewf::project::page_file_name(*page));
        let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let mut doc = kxewf::doc::Doc::parse(&bytes).expect("sheet");
        doc.set_header("paper", PAPER);
        std::fs::write(&file, doc.to_bytes()).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }
    let w = Workspace::open(project);
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    w
}

/// The selection as places in the drawing order of its sheet, for the checks that compare places.
pub(crate) trait Places {
    /// Places of the selection, in selection order; what no longer exists is dropped.
    fn sel(&self) -> Vec<usize>;
    /// Selects the elements at `places` of sheet `page`.
    fn select(&mut self, page: i64, places: impl IntoIterator<Item = usize>);
}

impl Places for Workspace {
    fn sel(&self) -> Vec<usize> {
        let Some(m) = self.doc.model(self.view.sel_page()) else { return Vec::new() };
        self.sel_ids().into_iter().filter_map(|id| m.pos_of(id)).collect()
    }

    fn select(&mut self, page: i64, places: impl IntoIterator<Item = usize>) {
        let ids: Vec<kxmodel::ElementId> = self.doc.model(page).map(|m| places.into_iter().filter_map(|p| m.at_pos(p)).collect()).unwrap_or_default();
        self.select_ids(page, ids);
    }
}

/// Number of elements on the sheet.
pub(crate) fn count(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).expect("the sheet").order.len()
}

/// Draws a wire piece without junction dots; gives its place in the drawing order.
pub(crate) fn put_line(w: &mut Workspace, page: i64, a: P, b: P) -> usize {
    put_styled(w, page, a, b, None)
}

/// Like [`put_line`] in the style of a wire (`None`: the default).
pub(crate) fn put_styled(w: &mut Workspace, page: i64, a: P, b: P, style: Option<&kxmodel::edit::Stroke>) -> usize {
    let done = w.doc.edit(page, |s| Ok(kxsdk::ops::add_wires(s, page, &[(a, b)], style, false))).expect("wire");
    w.doc.model(page).and_then(|m| m.pos_of(done.value[0])).expect("the new wire")
}

/// Id of the element at place `pos` of the drawing order.
pub(crate) fn id_at(w: &Workspace, page: i64, pos: usize) -> ElementId {
    w.doc.model(page).and_then(|m| m.at_pos(pos)).expect("an element at this place")
}

/// Wires and lines of the sheet: place in the drawing order and both ends.
pub(crate) fn lines(w: &Workspace, page: i64) -> Vec<(usize, [f64; 4])> {
    let m = w.doc.model(page).expect("the sheet");
    m.lines().into_iter().filter_map(|(id, a, b)| Some((m.pos_of(id)?, [a[0], a[1], b[0], b[1]]))).collect()
}

/// Both ends of the wire or line at place `pos`.
pub(crate) fn line(w: &Workspace, page: i64, pos: usize) -> [f64; 4] {
    lines(w, page).into_iter().find(|(i, _)| *i == pos).map(|l| l.1).expect("a line at this place")
}

/// Line width in pt of the wire at place `pos`.
pub(crate) fn width(w: &Workspace, page: i64, pos: usize) -> f64 {
    let m = w.doc.model(page).expect("the sheet");
    let id = m.at_pos(pos).expect("an element at this place");
    m.wires.iter().find(|x| x.id == id).map(|x| x.width).expect("a wire at this place")
}

/// Junction dots from place `from` on, sorted.
pub(crate) fn dots_since(w: &Workspace, page: i64, from: usize) -> Vec<P> {
    let m = w.doc.model(page).expect("the sheet");
    let mut v: Vec<P> = m.junctions.iter().filter(|j| m.pos_of(j.id).is_some_and(|p| p >= from)).map(|j| j.at).collect();
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

/// Moves the parts `ids` by `by` with the wires on them following, as dragging does.
pub(crate) fn move_following(w: &mut Workspace, page: i64, ids: &[ElementId], by: P) {
    let ids = ids.to_vec();
    let grid = w.doc.grid_of(page).0;
    let wires = kxmodel::edit::Wires::FollowOn { grid, dots: true };
    w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::MoveParts { sheet, ids, by, wires })).expect("the move");
}
