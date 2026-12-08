//! Tools as state machines. Input: pointer in page coordinates; output: a change
//! and/or an overlay (preview, snap point, drag frame). The UI draws only what comes out here.

use crate::base::geometry::{hit_near, in_rect, snap_grid};
use crate::workspace::Workspace;
use kxewf::draw::P;
use kxewf::session::default_line_style;
use kxewf::session::wireedit::WireEdit;
use kxsdk::geom::device_frames;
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
    flip: bool,
    pub(crate) drag: Option<Drag>,
    rubber: Option<(i64, P, P)>,
    /// running wire: page and last point
    pub(crate) line_from: Option<(i64, P)>,
    /// start of the running wire (page, point): a ring in the preview
    pub(crate) line_begin: Option<(i64, P)>,
    /// style of the running wire if it started at the end or branch of an existing one (else the default style)
    pub(crate) line_style: Option<kxewf::style::Style>,
    /// placed pieces of the running wire for backspace: page, point before, number of the undo step
    pub(crate) line_trail: Vec<(i64, P, u64)>,
    /// the last two clicks of the running wire: pointer spot (raw) and number of the undo step the click created (0 = none);
    /// with it a double click takes back the point of its second click
    pub(crate) line_downs: Vec<(P, u64)>,
    /// symbol the place tool places
    pub place: Option<String>,
    /// article type every placed device gets («Gerät setzen aus Artikel»)
    pub(crate) place_typ: Option<(String, crate::articles::ArtSources)>,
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
    pub(crate) chain: Option<crate::plant::chain::ChainSrc>,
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
    pub(crate) place_tag: Option<(i64, u64, String, String)>,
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
            line_style: None,
            line_trail: vec![],
            line_downs: vec![],
            place: None,
            place_typ: None,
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
        }
    }
}

impl ToolState {
    pub(crate) fn cancel(&mut self) {
        self.plc_bind = None;
        self.place_typ = None;
        self.drag = None;
        self.rubber = None;
        self.line_from = None;
        self.line_begin = None;
        self.line_style = None;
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

/// Wires that follow a moved device.
pub fn follow_route(a: P, c: P, axis: bool) -> Vec<P> {
    if axis {
        linemode::route(LineMode::Ortho, false, a, c, &[], 10.0)
    } else {
        vec![a, c]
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
            out.committed = Some(self.gen);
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
        let guard = self.rule_guard();
        let mut out = self.input_core(ev);
        if let Some(msg) = self.enforce(guard) {
            out.message = msg;
            out.committed = Some(self.gen);
            out.selection = self.sel_ids();
            out.flags = Some(self.flags());
            // grips and anchor points back at the old spot (not where the rejected step had them)
            out.off_sheet = false;
            out.drag = None;
            // the hover was for the rejected revision; the next move sets it again
            out.hover.clear();
            out.hover_marks.clear();
            out.hover_text = None;
            (out.handles, out.grips) = if self.tool.tool == Tool::Select && self.sel_page == page { (self.wire_handles(tol), self.selection_grips(page)) } else { (vec![], vec![]) };
        }
        out
    }

    /// Like [`input_answer`](Self::input_answer), for the bridge: unchanged large fields empty (`draw::wire::InputWire`).
    /// `have` is the number of the last answer the UI received.
    pub fn input_wire(&mut self, ev: InputEv, have: u64) -> crate::draw::wire::InputWire {
        let out = self.input_answer(ev);
        self.input_sent.wire(out, have)
    }

    fn input_core(&mut self, ev: InputEv) -> InputOut {
        let t = Instant::now();
        let mut out = InputOut { page: ev.page, sel_page: self.sel_page, ..Default::default() };
        if self.session.is_none() {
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
        out.sel_page = self.sel_page;
        if self.tool.tool == Tool::Select && self.sel_page == ev.page {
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

    // ---------------------------------------------------------------- Selection

    pub(crate) fn expand(&self, page: i64, ids: &[kxmodel::ElementId]) -> Vec<kxmodel::ElementId> {
        let v = self.session.as_ref().map(|s| s.expand_groups(page, ids)).unwrap_or_default();
        crate::plant::plcnatdraw::with_rows(self, page, v)
    }

    pub(crate) fn input_select(&mut self, ev: &InputEv, out: &mut InputOut) {
        let p = [ev.x, ev.y];
        match ev.kind.as_str() {
            "double" => {
                // PLC channel box: choose the channel (list of all cards) instead of following the reference
                if crate::plant::plcdraw::pick_box_at(self, ev) {
                    out.open_cmd = Some("plc.pick");
                } else if !self.follow_at(ev, false) && !self.edit_text_at(ev, out) {
                    self.wire_double(ev, out);
                }
            }
            // Ctrl+click: follow the device's reference, else like an ordinary click
            "follow" => {
                if !self.follow_at(ev, true) {
                    for kind in ["down", "up"] {
                        let e = InputEv { kind: kind.into(), page: ev.page, x: ev.x, y: ev.y, tol: ev.tol, shift: ev.shift, alt: ev.alt, ctrl: ev.ctrl };
                        self.input_select(&e, out);
                    }
                }
            }
            "move" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_move(ev, out);
                } else if let Some(dr) = &self.tool.drag {
                    let (grid, zero) = self.grid_of(dr.page);
                    let raw = [p[0] - dr.start[0], p[1] - dr.start[1]];
                    // the selection moves only after more than the snap tolerance (a jitter when clicking moves nothing)
                    let exceeded = dr.active || raw[0].hypot(raw[1]) > ev.tol;
                    let r6 = |v: f64| (v * 1e6).round() / 1e6;
                    let d = if !exceeded {
                        [0.0, 0.0]
                    } else if dr.exact || !self.snapping() {
                        raw
                    } else if let Some(a) = dr.anchor {
                        // absolute: the reference point lands on the grid, even if the selection was off grid
                        let t = snap_grid([a[0] + raw[0], a[1] + raw[1]], zero, grid);
                        [r6(t[0] - a[0]), r6(t[1] - a[1])]
                    } else {
                        [(raw[0] / grid).round() * grid, (raw[1] / grid).round() * grid]
                    };
                    let (page, moved) = (dr.page, dr.moved.clone());
                    // guides: same height or line as pins of other devices, middle of a path (pulls only without Alt)
                    let mut d = d;
                    if exceeded && !dr.pins.is_empty() {
                        let pins: Vec<P> = dr.pins.iter().map(|q| [q[0] + d[0], q[1] + d[1]]).collect();
                        let frame = dr.frame.map(|f| [f[0] + d[0], f[1] + d[1], f[2] + d[0], f[3] + d[1]]);
                        // a snapped target point (move tool) stays where it is, and a large block (more than a few
                        // devices) follows the grid: there only show lines, do not pull
                        let own = crate::draw::align::own_set(&dr.pins);
                        let pull = !dr.exact && dr.pins.len() <= crate::draw::align::PULL_MAX_PINS;
                        let al = self.align_guides(page, &pins, frame, &own, ev.tol, pull, [raw[0] - d[0], raw[1] - d[1]]);
                        d = [r6(d[0] + al.shift[0]), r6(d[1] + al.shift[1])];
                        out.guides = al.guides;
                    }
                    let s = self.session.as_ref().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                    let plan = s.plan_move_attached(page, &moved, d, &follow_route);
                    out.drag = Some(DragOut::of_plan(d, &moved, &plan, false));
                    out.page = page;
                    if let Some(dr) = &mut self.tool.drag {
                        dr.d = d;
                        dr.active |= exceeded;
                    }
                } else if let Some((page, a, _)) = self.tool.rubber {
                    self.tool.rubber = Some((page, a, p));
                    out.page = page;
                    out.rubber = Some(([a[0], a[1], p[0], p[1]], p[0] < a[0] && crate::base::settings::crossing_select()));
                } else {
                    // the hover shows what a click would grab (`pick`), with the fitting pointer (see `draw::feedback`)
                    self.select_hover(ev, out);
                }
            }
            "down" => {
                if !ev.shift && self.wire_grab(ev) {
                    out.page = ev.page;
                    return;
                }
                let (items, grid) = self.page_hits(ev.page);
                // the same choice as the hover and the wire grip (`pick`)
                let found = self.pick(ev.page, p, ev.tol).map(|x| x.0);
                let is_line = |w: &Self, o: kxmodel::ElementId| w.session.as_ref().and_then(|s| s.model(ev.page)).is_some_and(|m| m.is_line(o));
                match found {
                    Some(o) => {
                        // a wire: the whole run as with an ordinary click (`wire_grab`), also with Shift
                        let group = if is_line(self, o) { self.session.as_ref().map(|s| s.wire_chain(ev.page, o)).unwrap_or_else(|| vec![o]) } else { self.expand(ev.page, &[o]) };
                        // without Shift the hit object is enough: a mixed selection (device and a piece of a run) stays
                        // whole when dragging; with Shift the whole group toggles
                        let already = self.sel_page == ev.page && if ev.shift { group.iter().all(|i| self.selection.contains(i)) } else { self.selection.contains(&o) };
                        if ev.shift {
                            let mut cur = if self.sel_page == ev.page { self.sel_ids() } else { Vec::new() };
                            if already {
                                cur.retain(|i| !group.contains(i));
                            } else {
                                for g in group {
                                    if !cur.contains(&g) {
                                        cur.push(g);
                                    }
                                }
                            }
                            self.select_ids(ev.page, cur);
                            self.tool.drag = None;
                        } else {
                            if !already {
                                self.select_ids(ev.page, group);
                            }
                            let sel = self.sel_ids();
                            let anchor = self.drag_anchor(ev.page, &sel);
                            let (pins, frame) = self.drag_pins(ev.page, &sel);
                            self.tool.drag = Some(Drag { page: ev.page, start: p, moved: sel, d: [0.0, 0.0], anchor, active: false, exact: false, pins, frame });
                        }
                    }
                    None => {
                        // hit an object the user locked: remember it so that "Entsperren" knows which
                        let locked = self.locked_set(ev.page);
                        let touched = if locked.is_empty() {
                            None
                        } else {
                            let ok = |o: kxmodel::ElementId| locked.contains(&o);
                            hit_near(&items, &grid, p, ev.tol, ok)
                        };
                        self.tool.locked_click = touched.map(|o| (ev.page, self.gen, o));
                        if touched.is_some() {
                            self.set_message("Gesperrt, Entsperren: Strg+Umschalt+L");
                        }
                        if !ev.shift {
                            self.selection.clear();
                        }
                        self.tool.drag = None;
                        self.tool.rubber = Some((ev.page, p, p));
                        self.sel_page = ev.page;
                    }
                }
            }
            "up" => {
                if self.tool.wdrag.is_some() {
                    self.wire_drag_end(out);
                } else if let Some(dr) = self.tool.drag.take() {
                    out.page = dr.page;
                    if dr.d[0].abs() > 1e-9 || dr.d[1].abs() > 1e-9 {
                        self.checkpoint();
                        let s = self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                        s.move_with_wires(dr.page, &dr.moved, dr.d, &follow_route, true);
                        // ids stay when moving: so does the selection
                        self.select_ids(dr.page, dr.moved.iter().copied());
                        self.touch(dr.page);
                        out.committed = Some(self.gen);
                        self.propose_autoconnect(dr.page);
                    }
                } else if let Some((page, a, b)) = self.tool.rubber.take() {
                    out.page = page;
                    let r = [a[0], a[1], b[0], b[1]];
                    // a click (no frame) on a field of the title block opens its value
                    if (r[2] - r[0]).abs() <= ev.tol && (r[3] - r[1]).abs() <= ev.tol && !ev.shift {
                        if let Some(f) = self.form_field_at(page, b, ev.tol) {
                            // change directly at the field where possible; else open the dialog
                            if f.editable {
                                out.edit_field = Some(f);
                            } else {
                                out.open_cmd = Some(f.cmd);
                            }
                        }
                    }
                    if (r[2] - r[0]).abs() > ev.tol && (r[3] - r[1]).abs() > ev.tol {
                        let items = self.page_items(page);
                        let ids = {
                            let ok = self.selectable(page);
                            // only what is fully enclosed: a wire running through the frame stays unselected (points and devices
                            // on it can so be selected alone). With the setting "kreuzend" like AutoCAD: from right to left
                            // everything touched
                            let crossing = b[0] < a[0] && crate::base::settings::crossing_select();
                            in_rect(&items, r, !crossing, &ok)
                        };
                        let ids = self.expand(page, &ids);
                        if ev.shift {
                            let mut cur = if self.sel_page == page { self.sel_ids() } else { Vec::new() };
                            cur.extend(ids);
                            self.select_ids(page, cur);
                        } else {
                            self.select_ids(page, ids);
                        }
                    }
                }
            }
            _ => self.tool.cancel(),
        }
    }

    // ---------------------------------------------------------------- Wire

    /// Route from `a` to `c` in the chosen mode as pieces.
    fn wire_route(&mut self, page: i64, a: P, c: P) -> Vec<P> {
        let (grid, _) = self.grid_of(page);
        let mode = self.tool.line_mode;
        let obstacles = if mode == LineMode::Auto {
            let items = self.page_items(page);
            self.session.as_ref().and_then(|s| s.model(page)).map(|m| device_frames(&m, &items)).unwrap_or_default()
        } else {
            vec![]
        };
        linemode::route(mode, self.tool.flip, a, c, &obstacles, grid)
    }

    fn input_line(&mut self, ev: &InputEv, out: &mut InputOut) {
        let raw = [ev.x, ev.y];
        match ev.kind.as_str() {
            "move" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, tr) = self.snap_track(ev.page, raw, ev.tol, from);
                out.tracks = tr;
                out.snap = Some(c);
                // pins of the device near the pointer before snapping grabs one (Alt: free, then not)
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                if let Some((page, a)) = self.tool.line_from {
                    if page == ev.page {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        // marks: start, junctions, crossings, end at a pin (the same rule as drawing)
                        out.line_marks = self.line_marks(page, &segs, on_pin);
                        out.preview = segs;
                        self.tool.line_cursor = raw;
                        out.hint = Some(if self.tool.line_len.is_empty() {
                            let n = path.len();
                            if n >= 2 {
                                let (len, ang) = linemode::length_angle(path[n - 2], path[n - 1]);
                                format!("{} pt, {}°", kxewf::num::fmt_num((len * 10.0).round() / 10.0), kxewf::num::fmt_num((ang * 10.0).round() / 10.0))
                            } else {
                                String::new()
                            }
                        } else {
                            format!("Länge {}▏ pt, Enter", self.tool.line_len)
                        });
                    }
                }
            }
            "flip" => self.tool.flip = !self.tool.flip,
            // digit (0 to 9), 10 = comma, 11 = backspace: type the length of the running wire; without a typed length
            // backspace takes back the last piece of the wire
            "digit" => {
                let Some((page, _)) = self.tool.line_from else { return };
                match ev.x as u8 {
                    d @ 0..=9 => {
                        if self.tool.line_len.len() < 8 {
                            self.tool.line_len.push((b'0' + d) as char);
                        }
                    }
                    10 => {
                        if !self.tool.line_len.contains('.') {
                            if self.tool.line_len.is_empty() {
                                self.tool.line_len.push('0');
                            }
                            self.tool.line_len.push('.');
                        }
                    }
                    _ if self.tool.line_len.is_empty() => {
                        self.line_back(out);
                        self.idle_marks(out);
                        return;
                    }
                    _ => {
                        self.tool.line_len.pop();
                    }
                }
                let cur = self.tool.line_cursor;
                out.snap = Some(self.snap_point(page, cur, ev.tol).0);
                out.hint = Some(if self.tool.line_len.is_empty() { String::new() } else { format!("Länge {}▏ pt, Enter", self.tool.line_len) });
                out.page = page;
            }
            // backspace as an input of its own (command): take back the last piece
            "back" => {
                self.tool.line_len.clear();
                self.line_back(out);
            }
            // a double click ends the wire: the second click placed no point (same spot), now it ends
            "double" => {
                if let Some((page, _)) = self.tool.line_from {
                    out.page = page;
                    self.tool.line_len.clear();
                    self.drop_double_piece(ev.tol, out);
                    self.end_line();
                    self.set_message("Leitung beendet");
                }
            }
            // Enter: draw the typed length, else end the wire
            "finish" => {
                let Some((page, a)) = self.tool.line_from else { return };
                out.page = page;
                if self.tool.line_len.is_empty() {
                    self.end_line();
                    self.set_message("Leitung beendet");
                } else {
                    self.line_by_length(page, a, out);
                }
            }
            "down" => {
                let from = self.tool.line_from.filter(|f| f.0 == ev.page).map(|f| f.1);
                let (c, on_pin, _) = self.snap_track(ev.page, raw, ev.tol, from);
                if !ev.alt {
                    out.hover_marks = self.device_pins_near(ev.page, raw, ev.tol);
                }
                let kind = self.tool.snap_kind.get();
                match self.tool.line_from {
                    Some((page, a)) if page == ev.page => {
                        let path = self.wire_route(page, a, c);
                        let segs = segments_of(&path);
                        if segs.is_empty() {
                            self.note_down(raw, 0);
                            return;
                        }
                        self.checkpoint();
                        // a continuation at the end or branch of an existing wire has its style
                        let style = self.tool.line_style.clone().unwrap_or_else(default_line_style);
                        let dots = crate::base::settings::auto_dots();
                        let s = self.session.as_mut().expect("Schema offen: input() prüft die Sitzung vor jedem Werkzeug");
                        for seg in &segs {
                            if dots {
                                s.add_wire(page, [seg[0], seg[1]], [seg[2], seg[3]], &style);
                            } else {
                                s.add_line(page, [seg[0], seg[1]], [seg[2], seg[3]], &style);
                            }
                        }
                        self.touch(page);
                        out.committed = Some(self.gen);
                        self.tool.line_trail.push((page, a, self.step_mark()));
                        // an end at a pin ends the wire, else it goes on from the end point
                        if on_pin {
                            self.end_line();
                        } else {
                            self.tool.line_from = Some((page, c));
                            let id = self.step_mark();
                            self.note_down(raw, id);
                        }
                        self.set_message(if on_pin { "Leitung am Anschluss beendet" } else { "Nächsten Punkt angeben oder Esc" });
                    }
                    _ => {
                        self.tool.line_from = Some((ev.page, c));
                        self.tool.line_begin = Some((ev.page, c));
                        self.tool.line_style = self.wire_style_at(ev.page, c, kind);
                        self.tool.line_trail.clear();
                        self.tool.line_downs.clear();
                        self.note_down(raw, 0);
                        self.set_message("Nächsten Punkt angeben (Tab: Knick wechseln, Backspace: zurück, Esc: beenden)");
                    }
                }
                out.snap = Some(c);
            }
            "cancel" => {
                self.tool.line_len.clear();
                self.end_line();
                self.set_message("*Abbruch*");
            }
            _ => {}
        }
        // except on a move (there the marks belong to the preview) the start of the running wire shows as a ring
        if ev.kind != "move" {
            self.idle_marks(out);
        }
    }

    /// Marks without a preview: the start of the running wire.
    fn idle_marks(&self, out: &mut InputOut) {
        if let Some((page, _)) = self.tool.line_from {
            out.line_marks = self.line_marks(page, &[], false);
        }
    }
}

/// The pieces of a route (without pieces of length zero).
fn segments_of(path: &[P]) -> Vec<[f64; 4]> {
    path.windows(2).filter(|w| !kxsdk::geom::same(w[0], w[1])).map(|w| [w[0][0], w[0][1], w[1][0], w[1][1]]).collect()
}
