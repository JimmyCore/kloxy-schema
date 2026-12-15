//! Helpers for the drawing tests: a working copy of the Mehrzweckhalle Nord with an enlarged sheet 102, input events,
//! objects of the test sheet.

pub(crate) use kxcore::{exec, exec_arg, InputEv, Workspace};
pub(crate) use kxmodel::P;

/// Test sheet: fan power section.
pub(crate) const PAGE: i64 = 102;

/// Far off the form, on the enlarged test page.
pub(crate) const FAR: P = [6000.0, 6000.0];

/// Working copy of the Mehrzweckhalle Nord; hold it as `_p`, it is deleted on drop.
pub(crate) fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("zeichnen-{tag}"))
}

/// The paper of the test sheet: it holds the form and the test area far beside it.
const PAPER: &str = "-10000 -10000 30000 30000";

/// Gives the sheets `pages` of the EWF project at `project` the large paper. This is done in the project file, before
/// it opens: drawing a sheet on another form is the user's way, but it is an undo step, and the tests count steps.
pub(crate) fn enlarge_sheets(project: &std::path::Path, pages: &[i64]) {
    for page in pages {
        let file = project.join(kxewf::project::page_file_name(*page));
        let bytes = std::fs::read(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
        let mut doc = kxewf::doc::Doc::parse(&bytes).expect("Blatt");
        doc.set_header("paper", PAPER);
        std::fs::write(&file, doc.to_bytes()).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    }
}

/// The working copy opened on its twin, with sheet 102 enlarged.
pub(crate) fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    enlarge_sheets(proj.path(), &[PAGE]);
    let w = Workspace::open(proj.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

/// Adds a free text through the edit path both stores share; gives its id.
pub(crate) fn add_text(w: &mut Workspace, page: i64, at: P, text: &str, size: f64) -> kxmodel::ElementId {
    let done = w.doc.edit(page, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::AddText { sheet, at, text: text.into(), size })).expect("a text");
    done.value.new[0]
}

/// All texts on a sheet: of devices, free texts, loose texts and form parts.
pub(crate) fn sheet_texts(w: &Workspace, page: i64) -> Vec<String> {
    let m = w.doc.model(page).unwrap();
    let device_texts = m.devices.iter().flat_map(|d| d.texts.iter().map(|t| t.text.clone()));
    device_texts.chain(m.texts.iter().map(|t| t.text.clone())).chain(m.loose_texts.iter().map(|t| t.text.clone())).chain(m.form_items.iter().filter_map(|f| f.text.clone())).collect()
}

pub(crate) fn evp(kind: &str, page: i64, x: f64, y: f64) -> InputEv {
    InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false }
}

pub(crate) fn ev(kind: &str, x: f64, y: f64) -> InputEv {
    evp(kind, PAGE, x, y)
}

pub(crate) fn ev_shift(kind: &str, x: f64, y: f64) -> InputEv {
    InputEv { shift: true, ..ev(kind, x, y) }
}

pub(crate) fn model(w: &Workspace) -> std::sync::Arc<kxmodel::Sheet> {
    w.doc.model(PAGE).expect("the test sheet")
}

/// Number of elements on the test sheet (form, devices with their parts, wires, texts).
pub(crate) fn count(w: &Workspace) -> usize {
    model(w).order.len()
}

/// What the element at place `i` is, for messages and for telling wires from the rest.
pub(crate) fn kind(w: &Workspace, i: usize) -> &'static str {
    let m = model(w);
    match m.at_pos(i).map(|id| m.what(id)) {
        Some(kxmodel::What::Wire(_) | kxmodel::What::Line(_)) => "Line",
        Some(kxmodel::What::Device { .. }) => "Device",
        Some(kxmodel::What::Junction(_)) => "Junction",
        Some(kxmodel::What::Text(_) | kxmodel::What::Loose(_)) => "Text",
        Some(kxmodel::What::Form) => "Form",
        _ => "Other",
    }
}

/// Wires and lines of the test sheet: place in the drawing order and the two ends.
pub(crate) fn lines(w: &Workspace) -> Vec<(usize, [f64; 4])> {
    let m = model(w);
    m.lines().into_iter().filter_map(|(id, a, b)| Some((m.pos_of(id)?, [a[0], a[1], b[0], b[1]]))).collect()
}

/// The pins of the devices that the elements at places `at` belong to (a pin alone counts for itself).
pub(crate) fn pins_in(w: &Workspace, at: &[usize]) -> Vec<P> {
    let m = model(w);
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for id in at.iter().filter_map(|i| m.at_pos(*i)) {
        let pins: Vec<&kxmodel::Pin> = match m.pin_at(id) {
            Some(p) => vec![p],
            None => m.device_of(id).map(|d| d.pins.iter().collect()).unwrap_or_default(),
        };
        out.extend(pins.into_iter().filter(|p| seen.insert(p.id)).map(|p| p.at));
    }
    out
}

pub(crate) fn all_pins(w: &Workspace) -> Vec<P> {
    model(w).pins().map(|(_, p)| p.at).collect()
}

/// Draws a wire piece from `a` to `b` without junctions; gives its place in the drawing order.
/// Moves the parts `ids` by `by` with the wires on them following, as dragging does.
pub(crate) fn move_with_wires(w: &mut Workspace, ids: &[kxmodel::ElementId], by: P) {
    let ids = ids.to_vec();
    let grid = w.doc.header(PAGE).expect("the test sheet").grid;
    let wires = kxmodel::edit::Wires::FollowOn { grid, dots: true };
    w.doc.edit(PAGE, |s| kxsdk::ops::apply(s, PAGE, |sheet| kxmodel::edit::Edit::MoveParts { sheet, ids, by, wires })).expect("the move");
}

pub(crate) fn put_line(w: &mut Workspace, a: P, b: P) -> usize {
    let done = w.doc.edit(PAGE, |s| Ok(kxsdk::ops::add_wires(s, PAGE, &[(a, b)], None, false))).expect("Leitung");
    pos(w, done.value[0])
}

pub(crate) fn start_place(w: &mut Workspace, name: &str) -> String {
    let id = w.doc.book.search(name, false, 5).first().unwrap_or_else(|| panic!("Symbol {name}")).id.clone();
    let r = exec_arg(w, "tool.place", Some(&id));
    assert!(r.ok, "{}", r.message);
    id
}

pub(crate) fn near(a: P, b: P, e: f64) -> bool {
    (a[0] - b[0]).abs() < e && (a[1] - b[1]).abs() < e
}

pub(crate) fn bytes(w: &mut Workspace) -> Vec<u8> {
    w.doc.page_bytes(PAGE).0
}

/// Placed symbols on the test sheet: devices and graphics.
pub(crate) fn symb_count(w: &Workspace) -> usize {
    let m = model(w);
    m.devices.len() + m.graphics.len()
}

pub(crate) fn rnd(s: &[f64; 4]) -> [i64; 4] {
    let r = |v: f64| (v * 100.0).round() as i64;
    let (a, b) = ([r(s[0]), r(s[1])], [r(s[2]), r(s[3])]);
    if a <= b {
        [a[0], a[1], b[0], b[1]]
    } else {
        [b[0], b[1], a[0], a[1]]
    }
}

/// Points on the wires of the sheet (middles and thirds) as pointer positions, slightly beside them.
pub(crate) fn wire_probe_points(w: &Workspace, max: usize) -> Vec<P> {
    let mut v = Vec::new();
    for (_, l) in lines(w) {
        let len = ((l[2] - l[0]).powi(2) + (l[3] - l[1]).powi(2)).sqrt();
        if len < 40.0 {
            continue;
        }
        for t in [0.35, 0.5, 0.65] {
            v.push([l[0] + t * (l[2] - l[0]) + 1.3, l[1] + t * (l[3] - l[1]) - 1.1]);
        }
    }
    let step = (v.len() / max).max(1);
    v.into_iter().step_by(step).take(max).collect()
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

/// Place of an object in the drawing order (the checks here work with places).
pub(crate) fn pos(w: &Workspace, id: kxmodel::ElementId) -> usize {
    w.doc.model(PAGE).unwrap().pos_of(id).unwrap_or(usize::MAX)
}

/// Devices of the sheet: (first object of the group, a point on a stroke of the device, more than 6 pt from any wire).
pub(crate) fn devices(w: &mut Workspace, max: usize) -> Vec<(usize, P)> {
    let items = w.doc.page_items(PAGE);
    let m = model(w);
    let ls = lines(w);
    let mut out: Vec<(usize, P)> = Vec::new();
    for d in m.devices.iter().filter(|d| !d.pins.is_empty()) {
        let s = d.members.iter().filter_map(|o| m.pos_of(*o)).min().unwrap_or(usize::MAX);
        let pt = items.iter().find_map(|it| match (&it.prim, it.obj) {
            (kxmodel::draw::Prim::Path { pts, .. }, Some(o)) if d.members.contains(&o) && pts.len() >= 2 => {
                let m = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
                let off = ls.iter().all(|(_, l)| {
                    let (dx, dy) = (l[2] - l[0], l[3] - l[1]);
                    let l2 = (dx * dx + dy * dy).max(1e-9);
                    let t = (((m[0] - l[0]) * dx + (m[1] - l[1]) * dy) / l2).clamp(0.0, 1.0);
                    ((l[0] + t * dx - m[0]).powi(2) + (l[1] + t * dy - m[1]).powi(2)).sqrt() > 6.0
                });
                off.then_some(m)
            }
            _ => None,
        });
        if let Some(p) = pt {
            out.push((s, p));
        }
        if out.len() >= max {
            break;
        }
    }
    out
}

/// Per pin: does a wire end lie on it?
pub(crate) fn pin_links(w: &Workspace, pins: &[P]) -> Vec<bool> {
    let ls = lines(w);
    pins.iter().map(|p| ls.iter().any(|(_, l)| near([l[0], l[1]], *p, 0.01) || near([l[2], l[3]], *p, 0.01))).collect()
}

pub(crate) fn ev_tol(kind: &str, x: f64, y: f64, tol: f64) -> InputEv {
    InputEv { tol, ..ev(kind, x, y) }
}

/// Grid of the sheet: step 10, origin (40, 94): grid rows at y = …4.
pub(crate) fn on_page_grid(p: P) -> bool {
    let f = |v: f64, z: f64| (((v - z) / 10.0) - ((v - z) / 10.0).round()).abs() < 1e-6;
    f(p[0], 40.0) && f(p[1], 94.0)
}

/// A point on a stroke of the objects `sel` that is not on `avoid`.
pub(crate) fn stroke_point(w: &mut Workspace, sel: &[usize], avoid: &[P]) -> P {
    let items = w.doc.page_items(PAGE);
    items
        .iter()
        .find_map(|it| match (&it.prim, it.obj) {
            (kxmodel::draw::Prim::Path { pts, .. }, Some(o)) if sel.contains(&pos(w, o)) && pts.len() >= 2 => {
                let m = [(pts[0][0] + pts[1][0]) / 2.0, (pts[0][1] + pts[1][1]) / 2.0];
                avoid.iter().all(|a| !near(*a, m, 4.0)).then_some(m)
            }
            _ => None,
        })
        .expect("Strich")
}

/// Places the symbol freely (Alt) at `at`; returns the objects of the new device.
pub(crate) fn place_at(w: &mut Workspace, at: P) -> Vec<usize> {
    let n0 = count(w);
    w.input(InputEv { alt: true, ..ev("down", at[0], at[1]) });
    w.input(InputEv { alt: true, ..ev("up", at[0], at[1]) });
    (n0..count(w)).collect()
}

/// Id of the object at place `slot`.
pub(crate) fn id(w: &Workspace, slot: usize) -> kxmodel::ElementId {
    w.doc.model(PAGE).unwrap().at_pos(slot).unwrap()
}

/// A point on a selectable device (closed path with an object) of sheet `page`.
pub(crate) fn device_point(w: &mut Workspace, page: i64) -> P {
    let items = w.doc.page_items(page);
    let ok = w.doc.selectable(page);
    for it in items.iter() {
        if let (Some(o), kxmodel::draw::Prim::Path { pts, closed: true, .. }) = (it.obj, &it.prim) {
            if ok(o) && pts.len() >= 4 {
                return pts[0];
            }
        }
    }
    panic!("no device on sheet {page}");
}

/// Places a contactor on the enlarged sheet at `at`, away from the form and the drawing; returns its ids.
pub(crate) fn place_free(w: &mut Workspace, at: P) -> Vec<kxmodel::ElementId> {
    let id = w.doc.book.search("schütz", false, 5).first().expect("contactor symbol").id.clone();
    assert!(exec_arg(w, "tool.place", Some(&id)).ok);
    w.input(ev("move", at[0], at[1]));
    let out = w.input(ev("down", at[0], at[1]));
    assert!(out.committed.is_some(), "{}", out.message);
    let ids = w.sel_ids();
    assert!(exec(w, "tool.select").ok);
    ids
}

/// Pin positions of the device that `ids` belongs to, relative to its insertion point.
pub(crate) fn pins_from_insertion(w: &Workspace, ids: &[kxmodel::ElementId]) -> Vec<P> {
    let m = w.doc.model(PAGE).unwrap();
    let d = m.device_of(ids[0]).expect("a device");
    d.pins.iter().map(|p| [p.at[0] - d.at[0], p.at[1] - d.at[1]]).collect()
}

pub(crate) fn on_seg(p: P, l: &[f64; 4]) -> bool {
    let (a, b) = ([l[0], l[1]], [l[2], l[3]]);
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let l2 = (dx * dx + dy * dy).max(1e-9);
    let t = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / l2;
    (-1e-9..=1.0 + 1e-9).contains(&t) && ((a[0] + t * dx - p[0]).powi(2) + (a[1] + t * dy - p[1]).powi(2)).sqrt() < 0.01
}
