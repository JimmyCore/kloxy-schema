//! Tools as state machines. Input: pointer in page coordinates; output: a change
//! and/or an overlay (preview, snap point, drag frame). The UI draws only what comes out here.

use crate::workspace::{Document, Workspace};
use kxewf::draw::P;
use kxewf::session::wireedit::WireEdit;
use kxsdk::wiring::linemode::{self, LineMode};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::time::Instant;

#[derive(Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, Debug)]
#[serde(rename_all = "lowercase")]
pub enum Tool {
    #[default]
    Select,
    Line,
    Point,
    /// place a symbol (the symbol id is in the state)
    Place,
    /// place a field branch (the field device name is in the state)
    Feeder,
    /// place a text (the click picks the spot, the UI asks for the text)
    Text,
    /// place a data field of a form (the click picks the spot, the UI asks for the field)
    Field,
    /// place terminals on wires
    Terminal,
    /// multi-wire: mark pins, place parallel wires
    Multi,
    /// place a kit (branch, motor branch …) below the rails
    Kit,
    /// move: base point, target point
    Move,
    /// shapes: rectangle, oval, arc, polygon, curve, arrow
    Shape,
    /// array: paste the selection several times at the same distance
    Array,
    /// pipe: choose the medium, click start and end (state in `ToolState::pipe`)
    Pipe,
    /// place a typical (group of units and pipes) with a preview (id in `ToolState::typical`)
    Typical,
}

impl Tool {
    /// The tool works on a kloxy schematic too.
    pub fn on_kloxy(self) -> bool {
        matches!(
            self,
            Tool::Select
                | Tool::Line
                | Tool::Point
                | Tool::Text
                | Tool::Field
                | Tool::Place
                | Tool::Move
                | Tool::Terminal
                | Tool::Shape
                | Tool::Multi
                | Tool::Array
                | Tool::Feeder
                | Tool::Pipe
                | Tool::Typical
                | Tool::Kit
        )
    }
}

/// State of the tools: active tool, settings, running operation.
pub struct ToolState {
    /// PLC channel or card overview that labels the next placed symbol (`plc.place`)
    pub plc_bind: Option<kxplant::plc::plug::PlcBind>,
    pub tool: Tool,
    pub line_mode: LineMode,
    pub grid_snap: bool,
    /// snap tracking (F11)
    pub track: bool,
    /// show the grid (F7)
    pub show_grid: bool,
    /// kit of the kit tool (index into `insert::kits()`)
    pub kit: Option<usize>,
    /// autoconnect: open proposals
    pub auto: Option<crate::draw::autoconnect::AutoLinks>,
    /// last clicked locked object: page, revision, object
    pub locked_click: Option<(i64, u64, kxmodel::ElementId)>,
    pub(crate) flip: bool,
    pub(crate) drag: Option<Drag>,
    pub(crate) rubber: Option<(i64, P, P)>,
    /// running wire: page and last point
    pub(crate) line_from: Option<(i64, P)>,
    /// start of the running wire (page, point): a ring in the preview
    pub(crate) line_begin: Option<(i64, P)>,
    /// the wire the running wire continues if it started at the end or branch of an existing one (else the default style)
    pub(crate) line_like: Option<kxmodel::ElementId>,
    /// placed pieces of the running wire for backspace: page, point before, number of the undo step
    pub(crate) line_trail: Vec<(i64, P, u64)>,
    /// the last two clicks of the running wire: pointer spot (raw) and number of the undo step the click created (0 = none);
    /// with it a double click takes back the point of its second click
    pub(crate) line_downs: Vec<(P, u64)>,
    /// symbol the place tool places
    pub place: Option<String>,
    /// article type every placed device gets («Gerät setzen aus Artikel»)
    pub(crate) place_typ: Option<(String, crate::articles::ArtSources)>,
    /// device and pin names: each symbol placed next becomes a view of the device with the next pin name
    place_view: Option<(kxmodel::DeviceId, Vec<String>)>,
    /// field device the field branch places
    pub feeder: Option<String>,
    /// terminal tool: chosen strip (tag, e.g. "-X2") and whether its first terminal is already placed in this tool run
    pub(crate) term_strip: Option<String>,
    pub(crate) term_started: bool,
    /// last placed symbol: page, insertion point, revision after (a second click on the same spot without a change in between,
    /// like a double click, places no second device on it)
    pub(crate) place_last: Option<PlaceLast>,
    /// symbols of this field device from the library (searched once per device, not per move)
    pub(crate) feeder_paths: Option<(String, std::rc::Rc<kxsdk::wiring::feeder::FieldPaths>)>,
    /// unit chain: the next field branch becomes a device of this principle symbol (`pr.chain`)
    pub(crate) chain: Option<kxplant::chain::ChainSrc>,
    /// spot where the next text is inserted
    pub text_at: Option<(i64, P)>,
    /// multi-wire: marked pins and drag frame
    pub multi: Vec<P>,
    pub multi_band: Option<(i64, P)>,
    /// running drag on a wire
    pub wdrag: Option<crate::draw::wires::WireDrag>,
    /// shape kind, first point (page) and the points of a polygon
    pub shape: &'static str,
    pub shape_start: Option<(i64, P)>,
    pub poly: Vec<P>,
    /// running array
    pub array: Option<crate::draw::array::ArrayState>,
    /// pipe tool: medium, options and the placed start
    pub pipe: Option<crate::plant::principle::PipeTool>,
    /// id of the typical the typical tool places
    pub typical: Option<String>,
    /// symbol tool: rotation in quarters (0 to 3) and mirroring of the floating symbol
    pub place_rot: u8,
    pub place_mirror: bool,
    /// symbol in its pose (pins, frame), tag preview and connection proposals (see `draw::place`)
    pub(crate) place_geom: Option<std::rc::Rc<crate::draw::place::PlaceGeom>>,
    pub(crate) place_tag: Option<(i64, u64, String, P, String)>,
    pub(crate) place_auto: Option<(P, Vec<[f64; 4]>)>,
    /// the pointer rests ("dwell" message of the UI) in this input
    pub(crate) place_settled: bool,
    /// typed length of the running wire and last pointer spot
    pub line_len: String,
    pub line_cursor: P,
    /// kind of the last snap point of this input (`snap_point` and `snap_track` set it; `input` reports it)
    pub(crate) snap_kind: std::cell::Cell<crate::draw::snap::SnapKind>,
    /// Alt held (only during an input): snapping is off, the pointer stays free
    pub(crate) snap_free: std::cell::Cell<bool>,
    /// these objects are no snap target (the wires and points at the end or bend being dragged)
    pub(crate) snap_skip_obj: std::cell::RefCell<Vec<kxmodel::ElementId>>,
    /// magnet: the last grabbed snap point (dropped on tool change, cancel, other page, revision or zoom)
    pub(crate) snap_hold: std::cell::Cell<Option<crate::draw::snap::Hold>>,
    /// acquired tracking points (page, point): the pointer rested on them; tracks run from there
    pub(crate) acquired: Vec<(i64, P)>,
    /// caches of the drawing tools per page and revision
    pub(crate) caches: crate::draw::DrawCaches,
    /// large fields of the last answer to an input (bridge)
    pub(crate) sent: crate::draw::wire::InputSent,
    /// media table of the pipe tool
    pub(crate) media: crate::plant::pipecmd::MediaCache,
}

impl Default for ToolState {
    fn default() -> Self {
        ToolState {
            plc_bind: None,
            tool: Tool::Select,
            line_mode: LineMode::Ortho,
            grid_snap: true,
            track: crate::base::settings::track(),
            show_grid: false,
            kit: None,
            auto: None,
            locked_click: None,
            flip: false,
            drag: None,
            rubber: None,
            line_from: None,
            line_begin: None,
            line_like: None,
            line_trail: vec![],
            line_downs: vec![],
            place: None,
            place_typ: None,
            place_view: None,
            feeder: None,
            term_strip: None,
            term_started: false,
            place_last: None,
            feeder_paths: None,
            chain: None,
            text_at: None,
            multi: vec![],
            multi_band: None,
            wdrag: None,
            shape: "Rect",
            shape_start: None,
            poly: vec![],
            array: None,
            pipe: None,
            typical: None,
            place_rot: 0,
            place_mirror: false,
            place_geom: None,
            place_tag: None,
            place_auto: None,
            place_settled: false,
            line_len: String::new(),
            line_cursor: [0.0, 0.0],
            snap_kind: Default::default(),
            snap_free: Default::default(),
            snap_skip_obj: Default::default(),
            snap_hold: Default::default(),
            acquired: vec![],
            caches: Default::default(),
            sent: Default::default(),
            media: Default::default(),
        }
    }
}

impl ToolState {
    /// A drag runs (objects or a wire end).
    pub(crate) fn dragging(&self) -> bool {
        self.drag.is_some() || self.wdrag.is_some()
    }

    /// The wire tool has a running wire.
    pub(crate) fn wire_running(&self) -> bool {
        self.line_from.is_some()
    }

    /// The symbol the place tool places.
    pub(crate) fn ghost_symbol(&self) -> Option<String> {
        self.place.clone()
    }

    /// Every device the place tool places gets this article type.
    pub(crate) fn set_place_type(&mut self, typ: &str, src: &crate::articles::ArtSources) {
        self.place_typ = Some((typ.trim().to_string(), src.clone()));
    }

    /// Remembers the locked object last clicked (page, revision, object), or forgets it.
    pub(crate) fn set_locked_click(&mut self, click: Option<(i64, u64, kxmodel::ElementId)>) {
        self.locked_click = click;
    }

    /// Each symbol placed next becomes a view of `device`, named by the next of `pins`; after the last the tool ends.
    pub(crate) fn set_place_view(&mut self, device: kxmodel::DeviceId, pins: Vec<String>) {
        self.place_view = Some((device, pins));
    }

    /// Whether the symbol placed next becomes a view of a device (then it gets no tag of its own).
    pub(crate) fn places_view(&self) -> bool {
        self.place_view.is_some()
    }

    /// The device and pin name for the symbol just placed, and whether it was the last one.
    pub(crate) fn take_place_view(&mut self) -> Option<(kxmodel::DeviceId, Option<String>, bool)> {
        let (dev, pins) = self.place_view.as_mut()?;
        let dev = *dev;
        let pin = (!pins.is_empty()).then(|| pins.remove(0));
        let last = pins.is_empty();
        if last {
            self.place_view = None;
        }
        Some((dev, pin, last))
    }

    /// Ends the place tool (back to selecting).
    pub(crate) fn finish_place(&mut self) {
        self.place = None;
        self.tool = Tool::Select;
    }

    /// Field device the field branch tool places.
    pub(crate) fn feeder(&self) -> Option<&str> {
        self.feeder.as_deref()
    }

    /// The next field branch becomes a device of this principle symbol (`pr.chain`).
    pub(crate) fn start_chain(&mut self, src: kxplant::chain::ChainSrc) {
        self.chain = Some(src);
    }

    /// The prepared unit chain, if any.
    pub(crate) fn chain(&self) -> Option<&kxplant::chain::ChainSrc> {
        self.chain.as_ref()
    }

    /// The unit chain is placed or failed: no chain, no field device, back to the select tool.
    pub(crate) fn end_chain(&mut self) {
        self.chain = None;
        self.feeder = None;
        self.feeder_paths = None;
        self.tool = Tool::Select;
    }

    /// Pipe tool: medium and options, without a start yet.
    pub(crate) fn start_pipe(&mut self, pipe: crate::plant::principle::PipeTool) {
        self.pipe = Some(pipe);
    }

    /// The running pipe tool, if any.
    pub(crate) fn pipe(&self) -> Option<&crate::plant::principle::PipeTool> {
        self.pipe.as_ref()
    }

    /// Start of the next pipe (page, point), or none after a pipe was placed.
    pub(crate) fn set_pipe_start(&mut self, from: Option<(i64, P)>) {
        if let Some(t) = self.pipe.as_mut() {
            t.from = from;
        }
    }

    /// Media tables of the pipe tool (cached per company folder).
    pub(crate) fn media(&self) -> &crate::plant::pipecmd::MediaCache {
        &self.media
    }

    /// Typical the typical tool places (id, optionally `;anlage=…`).
    pub(crate) fn start_typical(&mut self, spec: String) {
        self.typical = Some(spec);
    }

    /// The typical the typical tool places, if any.
    pub(crate) fn typical(&self) -> Option<&str> {
        self.typical.as_deref()
    }

    /// The typical tool ends: back to the select tool.
    pub(crate) fn end_typical(&mut self) {
        self.cancel();
        self.tool = Tool::Select;
        self.typical = None;
    }

    /// The next placed symbol is labelled from this PLC channel or card overview.
    pub(crate) fn bind_plc(&mut self, bind: kxplant::plc::plug::PlcBind) {
        self.plc_bind = Some(bind);
    }

    pub(crate) fn cancel(&mut self) {
        self.plc_bind = None;
        self.place_typ = None;
        self.place_view = None;
        self.drag = None;
        self.rubber = None;
        self.line_from = None;
        self.line_begin = None;
        self.line_like = None;
        self.line_trail.clear();
        self.line_downs.clear();
        self.text_at = None;
        self.multi.clear();
        self.multi_band = None;
        self.wdrag = None;
        self.shape_start = None;
        self.poly.clear();
        self.array = None;
        self.line_len.clear();
        self.auto = None;
        self.place_auto = None;
        self.snap_hold.set(None);
        self.acquired.clear();
        if let Some(p) = self.pipe.as_mut() {
            p.from = None;
        }
    }
}

/// Last placed symbol: page, insertion point, revision after and (symbol, rotation, mirroring).
pub(crate) type PlaceLast = (i64, P, u64, (String, u8, bool));

pub(crate) struct Drag {
    pub(crate) page: i64,
    pub(crate) start: P,
    pub(crate) moved: Vec<kxmodel::ElementId>,
    pub(crate) d: P,
    /// reference point of the selection (first pin, else lower left corner): it lands on the grid when dragging
    pub(crate) anchor: Option<P>,
    /// the pointer moved farther than the snap tolerance from the start: only then does the selection move
    pub(crate) active: bool,
    /// start and pointer spot are already snapped (move tool): the offset is exactly their distance, without a second rounding
    pub(crate) exact: bool,
    /// pins and frame of the selection at the old spot (guides when moving, see `draw::align`)
    pub(crate) pins: Vec<P>,
    pub(crate) frame: Option<[f64; 4]>,
}

#[derive(Deserialize, Debug)]
pub struct InputEv {
    /// "move", "down", "up", "cancel", "flip"
    pub kind: String,
    pub page: i64,
    pub x: f64,
    pub y: f64,
    /// snap distance in page units (depends on the zoom)
    pub tol: f64,
    #[serde(default)]
    pub shift: bool,
    /// Alt held: snapping off for a moment
    #[serde(default)]
    pub alt: bool,
    #[serde(default)]
    pub ctrl: bool,
}

#[derive(Serialize, Default)]
pub struct DragOut {
    pub d: P,
    /// objects the base layer leaves out while dragging
    pub hidden: Vec<kxmodel::ElementId>,
    pub change: Vec<(kxmodel::ElementId, [f64; 4])>,
    /// new wire pieces with the object whose style they take (none: `null`)
    pub add: Vec<([f64; 4], Option<kxmodel::ElementId>)>,
    pub dots: Vec<(kxmodel::ElementId, P)>,
    /// wire editing: do not drag the selected pieces along (the plan replaces them)
    pub wire: bool,
}

impl DragOut {
    /// Preview from a plan of the session; `moved` are the objects dragged along.
    pub(crate) fn of_plan(d: P, moved: &[kxmodel::ElementId], plan: &WireEdit, wire: bool) -> DragOut {
        let mut hidden: BTreeSet<kxmodel::ElementId> = moved.iter().copied().collect();
        hidden.extend(plan.change.iter().map(|c| c.0));
        hidden.extend(plan.remove.iter().copied());
        hidden.extend(plan.dots.iter().map(|c| c.0));
        let add = plan.add.iter().enumerate().map(|(k, seg)| (*seg, plan.add_from.get(k).copied().or(plan.style_from))).collect();
        DragOut { d, hidden: hidden.into_iter().collect(), change: plan.change.clone(), add, dots: plan.dots.clone(), wire }
    }
}

#[derive(Serialize, Default)]
pub struct InputOut {
    pub page: i64,
    pub hover: Vec<kxmodel::ElementId>,
    pub selection: Vec<kxmodel::ElementId>,
    /// page of the selection (not necessarily the page under the pointer, `page`)
    pub sel_page: i64,
    pub drag: Option<DragOut>,
    /// drag frame (x0, y0, x1, y1); `crossing` = right to left (touching is enough)
    pub rubber: Option<([f64; 4], bool)>,
    /// preview of the wire as pieces
    pub preview: Vec<[f64; 4]>,
    /// snap point under the pointer
    pub snap: Option<P>,
    /// acquired tracking points on this page (small cross in the picture)
    pub acquired: Vec<P>,
    /// kind of the snap point (pin, wire end, on wire, intersection, track, grid, free)
    pub snap_kind: Option<crate::draw::snap::SnapKind>,
    /// symbol tool: what a click would do now (insertion point, splicing in, pins, tag), see `draw::place`
    pub place_plan: Option<crate::draw::place::PlacePlan>,
    /// field branch tool: position of the device and terminals a click would place (wires in `preview`)
    pub feeder: Option<crate::draw::tools_place::FeederPreview>,
    /// snap tracking: guides from the reference point to the pointer
    pub tracks: Vec<[f64; 4]>,
    /// guides when placing and moving devices: same height, same line, middle of a path (see `draw::align`)
    pub guides: Vec<[f64; 4]>,
    /// autoconnect: proposed wires (page in `auto_page`)
    pub auto_links: Vec<[f64; 4]>,
    pub auto_page: i64,
    /// text tool: the UI should ask for the text (page is in `page`)
    pub ask_text: Option<P>,
    /// field tool: the UI should ask for the data field (page is in `page`)
    pub ask_field: Option<P>,
    /// multi-wire: marked pins
    pub marks: Vec<P>,
    /// grips of the selected wires: point and kind (0 end or bend, 1 middle)
    pub handles: Vec<(P, u8)>,
    /// grip under the pointer (a click grabs it)
    pub grip_hover: Option<P>,
    /// anchor points of the selected devices: point and kind (0 pin, 1 frame corner), see `draw::feedback`
    pub grips: Vec<(P, u8)>,
    /// pointer in the select tool: `move` (can be dragged), `grip` (grip of a wire), `slide-x`/`slide-y` (piece sideways),
    /// `link` (field of the title block), `locked` (locked); empty: arrow
    pub cursor: Option<&'static str>,
    /// field of the title block under the pointer (highlight), see `draw::feedback::FormField`
    pub field: Option<crate::draw::feedback::FormField>,
    /// a click on a field of the title block: this command opens the value (page properties, project data, company profile)
    pub open_cmd: Option<&'static str>,
    /// a click on a field that can be changed directly: the UI opens an input over it (`form.field`)
    pub edit_field: Option<crate::draw::feedback::FormField>,
    /// array: step and number of copies
    pub array: Option<(P, usize)>,
    /// double click on a free text: object and text, the UI opens the edit dialog
    pub edit_text: Option<(kxmodel::ElementId, String)>,
    /// double click or Ctrl+click on a reference: where the view jumps (see `xlink`)
    pub goto: Option<crate::draw::xlink::Goto>,
    /// text next to the pointer: length and angle of the wire or the typed length
    pub hint: Option<String>,
    /// wire tool: marks of the preview (start, junction, end at a pin, crossing), see `draw::linetool`
    pub line_marks: Vec<crate::draw::linetool::LineMark>,
    /// select tool: ends of the wire and pins of the device under the pointer (open or used) and one line of info
    pub hover_marks: Vec<crate::draw::linetool::LineMark>,
    pub hover_text: Option<String>,
    /// the preview reaches beyond the page: a click or release would be rejected (rule `OffSheet`, see `draw::bounds`)
    pub off_sheet: bool,
    /// after a change: new revision
    pub committed: Option<u64>,
    pub message: String,
    pub core_us: u64,
    pub flags: Option<crate::workspace::Flags>,
}

/// The blind L-shape for a following wire, with no knowledge of the sheet (tests; the app uses
/// [`Workspace::follow_router`]).
pub fn follow_route(a: P, c: P, axis: bool) -> Vec<P> {
    if axis {
        linemode::route(LineMode::Ortho, false, a, c, &[], 10.0)
    } else {
        vec![a, c]
    }
}

impl Document {
    /// Router for the wires that follow a move of `moved` by `d` on `page`: around the other nets of the sheet as it is now.
    pub(crate) fn follow_router(&self, page: i64, moved: &[kxmodel::ElementId], d: P) -> kxsdk::wiring::follow::FollowRouter {
        let grid = self.grid_of(page).0;
        let m = self.model(page).unwrap_or_default();
        kxsdk::wiring::follow::FollowRouter::new(&m, moved, d, grid)
    }

    /// What happens to the wires when `moved` moves by `d` on `page`, the following ones laid with `route`.
    pub(crate) fn plan_move(&self, page: i64, moved: &[kxmodel::ElementId], d: P, route: &dyn Fn(P, P, bool) -> Vec<P>) -> kxmodel::follow::WireEdit {
        let Some(m) = self.model(page) else { return Default::default() };
        let moved: std::collections::HashSet<kxmodel::ElementId> = moved.iter().copied().collect();
        kxmodel::follow::plan_move(&kxmodel::follow::Fabric::of(&m), &moved, d, route)
    }

    /// Moves `moved` by `d` as one undo step on either store, or with `join` as part of the last step; the attached
    /// wires follow around the other nets.
    pub(crate) fn drag(&mut self, page: i64, moved: &[kxmodel::ElementId], d: P, join: bool) -> Result<(), kxmodel::edit::EditError> {
        if self.session.is_some() {
            if join {
                self.joins += 1;
            } else {
                self.checkpoint();
            }
            self.move_following(page, moved, d);
            self.touch(page);
            return Ok(());
        }
        let wires = kxmodel::edit::Wires::FollowOn { grid: self.grid_of(page).0, dots: true };
        self.edit_joined(page, join, |s| kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::MoveParts { sheet, ids: moved.to_vec(), by: d, wires })).map(|_| ())
    }

    /// Moves each group of `moves` by its offset as one undo step on either store; the attached wires follow. Gives how
    /// many groups moved.
    pub(crate) fn move_units(&mut self, page: i64, moves: &[(Vec<kxmodel::ElementId>, P)]) -> Result<usize, kxmodel::edit::EditError> {
        let moves: Vec<&(Vec<kxmodel::ElementId>, P)> = moves.iter().filter(|(_, d)| d[0].abs() >= 1e-9 || d[1].abs() >= 1e-9).collect();
        if moves.is_empty() {
            return Ok(0);
        }
        if self.session.is_some() {
            self.checkpoint();
            for (ids, d) in &moves {
                self.move_following(page, ids, *d);
            }
            self.touch(page);
            return Ok(moves.len());
        }
        let wires = kxmodel::edit::Wires::FollowOn { grid: self.grid_of(page).0, dots: true };
        let moved = self.edit(page, |s| {
            for (ids, d) in &moves {
                kxsdk::ops::apply(s, page, |sheet| kxmodel::edit::Edit::MoveParts { sheet, ids: ids.clone(), by: *d, wires })?;
            }
            Ok(moves.len())
        });
        moved.map(|e| e.value)
    }

    /// Moves `moved` by `d`; the wires attached to them follow around the other nets.
    pub(crate) fn move_following(&mut self, page: i64, moved: &[kxmodel::ElementId], d: P) {
        let grid = self.grid_of(page).0;
        let s = self.session.as_mut().expect("Schema offen: der Aufrufer prüft die Sitzung");
        kxsdk::wiring::follow::move_following(s, page, moved, d, grid, true);
    }
}

impl Workspace {
    pub fn tool(&self) -> Tool {
        self.tool.tool
    }

    pub fn set_tool(&mut self, t: Tool) {
        self.tool.cancel();
        self.tool.pipe = None;
        self.tool.typical = None;
        self.tool.tool = t;
    }

    pub fn line_mode(&self) -> LineMode {
        self.tool.line_mode
    }

    pub fn set_line_mode(&mut self, m: LineMode) {
        self.tool.line_mode = m;
    }

    pub fn grid_snap(&self) -> bool {
        self.tool.grid_snap
    }

    pub fn show_grid(&self) -> bool {
        self.tool.show_grid
    }

    pub fn set_show_grid(&mut self, on: bool) {
        self.tool.show_grid = on;
    }

    pub fn track(&self) -> bool {
        self.tool.track
    }

    pub fn set_track(&mut self, on: bool) {
        self.tool.track = on;
    }

    pub fn set_grid_snap(&mut self, on: bool) {
        self.tool.grid_snap = on;
    }

    /// One pointer input with the follow-up right after it (tests, scripts). Returns the overlay and, if any, the
    /// new revision. The UI uses [`input_answer`](Self::input_answer).
    pub fn input(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        let mut out = self.input_ruled(ev);
        let f = self.follow_after();
        if !f.pages.is_empty() {
            out.committed = Some(self.doc.gen);
            out.flags = Some(self.flags());
        }
        // as with commands (`exec_arg`): what was followed up comes after the tool's message (the tags
        // in it are the ones before the path rule)
        if !f.message.is_empty() {
            out.message = if out.message.is_empty() { f.message } else { format!("{} {}", out.message, f.message) };
        }
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }

    /// One pointer input without a follow-up: the answer to the release does not wait for
    /// linked texts and references, the core thread catches up on them (`plant::follow`). If a follow-up is pending, it runs
    /// before every input except moves. `core_us` counts everything up to the answer.
    pub fn input_answer(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        if !matches!(ev.kind.as_str(), "move" | "leave" | "dwell") {
            self.settle_follow();
        }
        let mut out = self.input_ruled(ev);
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }

    /// One input under the rules, for both ways (`input` and `input_answer`, the UI's):
    /// an input that breaks a rule (lock, beside the page) is rolled back entirely, the domain message is in
    /// the answer. Moves create no step, there the check only costs the pointer to the pages.
    fn input_ruled(&mut self, ev: InputEv) -> InputOut {
        let (page, tol) = (ev.page, ev.tol);
        let guard = self.doc.rule_guard();
        let mut out = self.input_core(ev);
        if let Some(msg) = self.enforce(guard) {
            out.message = msg;
            out.committed = Some(self.doc.gen);
            out.selection = self.sel_ids();
            out.flags = Some(self.flags());
            // grips and anchor points back at the old spot (not where the rejected step had them)
            out.off_sheet = false;
            out.drag = None;
            // the hover was for the rejected revision; the next move sets it again
            out.hover.clear();
            out.hover_marks.clear();
            out.hover_text = None;
            (out.handles, out.grips) = if self.tool.tool == Tool::Select && self.view.sel_page() == page { (self.wire_handles(tol), self.selection_grips(page)) } else { (vec![], vec![]) };
        }
        out
    }

    /// Like [`input_answer`](Self::input_answer), for the bridge: unchanged large fields empty (`draw::wire::InputWire`).
    /// `have` is the number of the last answer the UI received.
    pub fn input_wire(&mut self, ev: InputEv, have: u64) -> crate::draw::wire::InputWire {
        let out = self.input_answer(ev);
        self.tool.sent.wire(out, have)
    }

    fn input_core(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        let mut out = InputOut { page: ev.page, sel_page: self.view.sel_page(), ..Default::default() };
        // a kloxy schematic has the tools that work through the operations; the others still need the EWF session
        if self.doc.session.is_none() && !(self.doc.kloxy.is_some() && self.tool.tool.on_kloxy()) {
            return out;
        }
        // non-finite coordinates (NaN, inf) never get into the document: reject the input, the running operation stays
        // and no absurdly large ones (page coordinates stay far below 1e9; else they would overflow when dragging and the document would get infinities)
        if !crate::base::num::all_finite(&[ev.x, ev.y, ev.tol]) || ev.x.abs() > 1e9 || ev.y.abs() > 1e9 {
            self.set_message("Ungültige Zeigerposition (keine endliche Zahl): Eingabe abgewiesen.");
            out.message = self.take_message();
            out.flags = Some(self.flags());
            out.core_us = t.elapsed().as_micros() as u64;
            return out;
        }
        self.prune_acquired();
        // "dwell": the pointer rests (UI, after about 300 ms). The point below is acquired as a tracking point, else like "move".
        let ev = if ev.kind == "dwell" {
            self.tool.snap_free.set(ev.alt);
            if self.tool.tool == Tool::Place {
                self.tool.place_settled = true;
            } else if self.tool.tool != Tool::Select {
                self.acquire_point(ev.page, [ev.x, ev.y], ev.tol);
            }
            InputEv { kind: "move".into(), ..ev }
        } else {
            ev
        };
        self.tool.snap_kind.set(Default::default());
        self.tool.snap_free.set(ev.alt);
        match self.tool.tool {
            Tool::Select => self.input_select(&ev, &mut out),
            Tool::Line => self.input_line(&ev, &mut out),
            Tool::Point => self.input_point(&ev, &mut out),
            Tool::Place => self.input_place(&ev, &mut out),
            Tool::Feeder => self.input_feeder(&ev, &mut out),
            Tool::Text => self.input_text(&ev, &mut out),
            Tool::Field => self.input_field(&ev, &mut out),
            Tool::Terminal => self.input_terminal(&ev, &mut out),
            Tool::Shape => self.input_shape(&ev, &mut out),
            Tool::Array => self.input_array(&ev, &mut out),
            Tool::Kit => self.input_kit(&ev, &mut out),
            Tool::Move => self.input_move(&ev, &mut out),
            Tool::Pipe => self.input_pipe(&ev, &mut out),
            Tool::Typical => self.input_typical(&ev, &mut out),
            Tool::Multi => {
                self.input_multi(&ev, &mut out);
                out.marks = self.tool.multi.clone();
            }
        }
        self.tool.snap_free.set(false);
        self.tool.place_settled = false;
        if out.snap.is_some() {
            out.snap_kind = Some(self.tool.snap_kind.get());
        }
        if self.tool.tool != Tool::Select {
            out.acquired = self.tool.acquired.iter().filter(|a| a.0 == ev.page).map(|a| a.1).collect();
        }
        // the selection always with its own page: over another page it stays where it is
        out.selection = self.sel_ids();
        out.sel_page = self.view.sel_page();
        if self.tool.tool == Tool::Select && self.view.sel_page() == ev.page {
            out.handles = self.wire_handles(ev.tol);
            out.grips = self.selection_grips(ev.page);
        }
        // after the release: hover and pointer at the spot right away
        if self.tool.tool == Tool::Select && ev.kind == "up" {
            self.hover_after(&ev, &mut out);
        }
        // pointer while dragging: the selection moves, a grip is dragged
        if self.tool.tool == Tool::Select && out.cursor.is_none() {
            if self.tool.wdrag.is_some() {
                out.cursor = Some("grip");
            } else if self.tool.drag.is_some() {
                out.cursor = Some("move");
            }
        }
        if let Some((p, l)) = self.auto_links() {
            out.auto_links = l;
            out.auto_page = p;
        }
        // the preview shows before the click what the rule would reject (nothing beside the page)
        if out.drag.is_some() || out.place_plan.is_some() || !out.preview.is_empty() {
            out.off_sheet = self.preview_off_sheet(&out);
        }
        out.goto = self.take_goto();
        out.message = self.take_message();
        out.flags = Some(self.flags());
        out.core_us = t.elapsed().as_micros() as u64;
        out
    }
}
