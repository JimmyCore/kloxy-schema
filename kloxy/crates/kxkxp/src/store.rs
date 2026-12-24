//! A kloxy schematic as a store of model operations: the operations change the sheet files, the model follows from them
//! (`crate::model`). What the store cannot do yet it refuses with a German message.

mod attrs;
mod book;
mod breaks;
mod cabinet;
mod cables;
mod channel;
mod checks;
mod clip;
mod cores;
mod follow;
mod forms;
mod link;
mod lock;
mod look;
mod place;
mod placement_batch;
mod reads;
pub use reads::{ReadCounts, SheetRead};
mod plant;
mod redraw;
mod scale;
mod strip;
mod structure;
mod swap;
mod text;
mod turn;

pub use book::{FormReader, MadeSheet};
pub use breaks::Refreshed;
pub use clip::{Clip, Pasted};
pub use place::{Made, MadeGraphic, SymbolReader, Written};

use crate::file::{self, Item, Part, SheetFile};
use crate::{map, model, Folder};
use kxmodel::edit::{plain_follow, Applied, Edit, EditError, Figure, FollowFn, Look, Router, Store, Stroke, Wires};
use kxmodel::graph::{junction_points, unkey, PageGraph};
use kxmodel::placing::TerminalInsert;
use kxmodel::{Devices, ElementId, Sheet, SheetId, P};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex};

/// The font a new free text gets.
pub const TEXT_FONT: &str = "Helvetica";

pub struct Project {
    pub folder: Folder,
    reads: reads::Reads,
    /// models of the sheets as they are now, by sheet id
    models: Mutex<reads::Models>,
    /// finds the ways of the wires that follow a move; without one they take the plain L-shape
    router: Option<Arc<dyn Router>>,
    /// reads the symbols to place; without one placing is refused
    symbols: Option<Arc<dyn SymbolReader>>,
    /// reads the forms of new sheets; without one adding a sheet is refused
    forms: Option<Arc<dyn FormReader>>,
    /// how a terminal placed between two of its strip is numbered (a company rule)
    pub terminal_insert: TerminalInsert,
    /// values of the project file the data fields of the forms show; `None`: they keep their text
    pub field_data: Option<Arc<kxmodel::form::FieldData>>,
}

/// What an operation may change beside the sheet: the register of devices and cables, the definitions of the symbols in
/// use and the rule for tags.
struct Register {
    placements: Vec<file::PlacementRec>,
    devices: Vec<file::DeviceRec>,
    cables: Vec<file::CableRec>,
    symbols: Vec<file::SymbolRec>,
    next_device: i64,
    next_placement: i64,
    rule: file::TagRule,
    /// a contact went to a coil: the contact mirrors of the coils follow
    mirror: bool,
    /// devices renamed: their views on every sheet follow
    renamed: Vec<i64>,
    /// contacts that took another tag: they go to a coil of their new device
    reassign: Vec<i64>,
    /// PLC channel rows and boxes whose views on every sheet follow
    channels: Vec<i64>,
}

impl Register {
    /// The register of the project as it is, to work on a copy.
    fn of(data: &file::ProjectData) -> Register {
        Register {
            placements: data.placements.clone(),
            devices: data.devices.clone(),
            cables: data.cables.clone(),
            symbols: data.symbols.clone(),
            next_device: data.project.next_device,
            next_placement: data.project.next_placement,
            rule: data.project.tag_rule,
            mirror: false,
            renamed: Vec::new(),
            reassign: Vec::new(),
            channels: Vec::new(),
        }
    }

    /// Writes the copy back into the project.
    fn write(self, data: &mut file::ProjectData) {
        data.placements = self.placements;
        data.devices = self.devices;
        data.cables = self.cables;
        data.symbols = self.symbols;
        data.project.next_device = self.next_device;
        data.project.next_placement = self.next_placement;
    }

    /// The register as it is now, for the rules of the model (sheet numbers are not needed there).
    fn devices(&self) -> Devices {
        model::register(&HashMap::new(), &self.devices, &self.cables, &self.placements)
    }

    /// Tag, plant, place and class of the device or cable `id`; a cable has the class cable.
    fn tag_rec(&self, id: i64) -> Option<(&str, &str, &str, file::Class)> {
        let device = self.devices.iter().find(|d| d.id == id).map(|d| (d.tag.as_str(), d.plant.as_str(), d.place.as_str(), d.class));
        device.or_else(|| self.cables.iter().find(|c| c.id == id).map(|c| (c.tag.as_str(), c.plant.as_str(), c.place.as_str(), file::Class::Cable)))
    }

    /// The tags of every device and cable.
    fn tags(&self) -> impl Iterator<Item = &str> {
        self.devices.iter().map(|d| d.tag.as_str()).chain(self.cables.iter().map(|c| c.tag.as_str()))
    }

    /// The id a new device or cable takes: as in EWF one above the highest.
    fn new_tag_id(&mut self) -> i64 {
        let id = self.devices.iter().map(|d| d.id).chain(self.cables.iter().map(|c| c.id)).max().unwrap_or(0) + 1;
        self.next_device = self.next_device.max(id + 1);
        id
    }

    /// Is `id` a device or cable of the register?
    fn has_tag_rec(&self, id: i64) -> bool {
        self.tag_rec(id).is_some()
    }
}

/// The device or cable a placement names itself (not through its main symbol).
fn owner(p: &file::PlacementRec) -> Option<i64> {
    p.device.or(p.cable)
}

/// Names the device or cable `id` at a placement: a cable symbol names a cable, every other symbol a device.
fn set_owner(p: &mut file::PlacementRec, id: Option<i64>) {
    if p.class == file::Class::Cable {
        (p.device, p.cable) = (None, id);
    } else {
        (p.device, p.cable) = (id, None);
    }
}

/// What an operation reads beside the sheet file: the model of the sheet and the register as they were before (for the
/// operations that need them), the router and the symbol reader.
#[derive(Default)]
struct Context<'a> {
    model: Option<&'a Sheet>,
    devices: Option<&'a Devices>,
    router: Option<&'a dyn Router>,
    symbols: Option<&'a dyn SymbolReader>,
    terminal_insert: TerminalInsert,
    /// the main terminal of a strip that is split, when it stands on another sheet
    strip_main: Option<&'a file::Device>,
}

fn refused(what: &str) -> EditError {
    EditError::Refused(format!("{what} kann ein KXS-Schema noch nicht."))
}

/// Every link to a deleted placement goes with it.
fn unlink(register: &mut [file::PlacementRec], gone: &HashSet<i64>) {
    let keep = |x: &i64| !gone.contains(x);
    for p in register.iter_mut() {
        p.partner = p.partner.filter(keep);
        p.master = p.master.filter(keep);
        p.card = p.card.filter(keep);
        for s in p.slots.iter_mut() {
            s.placement = s.placement.filter(keep);
        }
    }
}

/// Box of two corners, x0, y0, x1, y1.
fn corners(a: P, b: P) -> file::Rect {
    [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])]
}

fn bbox(points: &[P]) -> Option<file::Rect> {
    let (first, rest) = points.split_first()?;
    Some(rest.iter().fold([first[0], first[1], first[0], first[1]], |b, p| [b[0].min(p[0]), b[1].min(p[1]), b[2].max(p[0]), b[3].max(p[1])]))
}

/// The box a figure covers: an arc the whole ellipse it is a quarter of.
/// A figure as EWF keeps it: a box figure with its lower left corner first.
fn ordered(f: &Figure) -> Figure {
    let low = |a: P, b: P| ([a[0].min(b[0]), a[1].min(b[1])], [a[0].max(b[0]), a[1].max(b[1])]);
    match f {
        Figure::Rect { a, b } => {
            let (a, b) = low(*a, *b);
            Figure::Rect { a, b }
        }
        Figure::RoundRect { a, b } => {
            let (a, b) = low(*a, *b);
            Figure::RoundRect { a, b }
        }
        Figure::Oval { a, b } => {
            let (a, b) = low(*a, *b);
            Figure::Oval { a, b }
        }
        other => other.clone(),
    }
}

fn outline(f: &Figure) -> Option<file::Rect> {
    match f {
        Figure::Rect { a, b } | Figure::RoundRect { a, b } | Figure::Oval { a, b } | Figure::Arrow { from: a, to: b } => Some(corners(*a, *b)),
        Figure::Arc { from: a, to: b } => {
            let (rx, ry) = ((b[0] - a[0]).abs(), (b[1] - a[1]).abs());
            let c = [a[0], b[1]];
            Some([c[0] - rx, c[1] - ry, c[0] + rx, c[1] + ry])
        }
        Figure::Polygon(points) => bbox(points),
    }
}

/// The box of `r` and the point `p`.
pub(crate) fn bbox_union(r: file::Rect, p: P) -> file::Rect {
    [r[0].min(p[0]), r[1].min(p[1]), r[2].max(p[0]), r[3].max(p[1])]
}

fn shift(p: &mut P, by: P) {
    p[0] += by[0];
    p[1] += by[1];
}

fn shift_rect(r: &mut Option<file::Rect>, by: P) {
    if let Some(r) = r {
        *r = [r[0] + by[0], r[1] + by[1], r[2] + by[0], r[3] + by[1]];
    }
}

fn shift_figure(f: &mut file::Figure, by: P) {
    match f {
        file::Figure::Rect { a, b } | file::Figure::RoundRect { a, b } | file::Figure::Oval { a, b } => {
            shift(a, by);
            shift(b, by);
        }
        file::Figure::Arc { from, to } | file::Figure::Arrow { from, to } => {
            shift(from, by);
            shift(to, by);
        }
        file::Figure::Polygon { points } => points.iter_mut().for_each(|p| shift(p, by)),
    }
}

fn shift_part(p: &mut Part, by: P) {
    match p {
        Part::Frame { outline, .. } | Part::Symbol { outline, .. } | Part::Other { outline, .. } => shift_rect(outline, by),
        Part::Text { at, outline, .. } => {
            if let Some(a) = at {
                shift(a, by);
            }
            shift_rect(outline, by);
        }
        Part::Pin { at, label, outline, .. } | Part::Port { at, label, outline, .. } => {
            shift(at, by);
            if let Some(l) = label {
                if let Some(a) = l.at.as_mut() {
                    shift(a, by);
                }
                shift_rect(&mut l.area, by);
            }
            shift_rect(outline, by);
        }
    }
}

/// Sheet and path of the point at `x` as printed (`101.3`).
fn location(f: &SheetFile, x: f64) -> String {
    location_at(f.head.number, &f.head.header, x)
}

/// Sheet `number` and the path of `header` at `x` as printed.
fn location_at(number: i64, header: &file::Header, x: f64) -> String {
    format!("{number}.{}", map::header(header).path_at(x))
}

/// The place in the register of a device that moved follows it.
fn relocate(f: &SheetFile, reg: &mut Register, k: usize) {
    if let Item::Device(d) = &f.items[k] {
        let at = location(f, d.at[0]);
        if let Some(p) = d.placement.and_then(|id| reg.placements.iter_mut().find(|p| p.id == id)) {
            p.location = at;
        }
    }
}

/// The stroke a new wire gets when none is given: that of the wires of the project.
fn wire_stroke(s: Option<&Stroke>) -> file::Stroke {
    map::stroke_rec(&s.cloned().unwrap_or_default())
}

fn shift_item(i: &mut Item, by: P) {
    match i {
        Item::Wire { a, b, .. } => {
            shift(a, by);
            shift(b, by);
        }
        Item::Line { a, b, outline, .. } => {
            shift(a, by);
            shift(b, by);
            shift_rect(outline, by);
        }
        Item::Junction { at, .. } => shift(at, by),
        Item::Graphic { at, frame, .. } => {
            shift(at, by);
            shift_rect(frame, by);
        }
        Item::Text { at, area, .. } => {
            shift(at, by);
            shift_rect(area, by);
        }
        Item::Shape { figure, outline, .. } => {
            shift_figure(figure, by);
            shift_rect(outline, by);
        }
        Item::DeviceText { at, area, .. } => {
            if let Some(a) = at {
                shift(a, by);
            }
            shift_rect(area, by);
        }
        Item::Form { outline, .. } | Item::Table { outline, .. } => shift_rect(outline, by),
        Item::Device(d) => {
            shift(&mut d.at, by);
            shift_rect(&mut d.outline, by);
            shift_rect(&mut d.frame, by);
            d.parts.iter_mut().for_each(|p| shift_part(p, by));
        }
        Item::Other { .. } => {}
    }
}

/// Where each element is: the item, and for a part the device it belongs to.
struct Index {
    /// element id → (place in `items`, part of a device)
    at: HashMap<u32, (usize, bool)>,
}

impl Index {
    fn of(f: &SheetFile) -> Index {
        let mut at = HashMap::new();
        for (k, i) in f.items.iter().enumerate() {
            match i {
                Item::Device(d) => {
                    at.insert(d.id, (k, true));
                    for p in &d.parts {
                        at.insert(p.id(), (k, true));
                    }
                }
                other => {
                    at.insert(other.id(), (k, false));
                }
            }
        }
        Index { at }
    }

    /// The items of `ids`, each device whole; refuses an id that is not there.
    fn items(&self, ids: &[ElementId]) -> Result<BTreeSet<usize>, EditError> {
        ids.iter().map(|id| self.at.get(&id.as_u32()).map(|(k, _)| *k).ok_or(EditError::NoElement(*id))).collect()
    }
}

/// The ids an item covers: a device with all its parts.
fn ids_of(i: &Item) -> Vec<u32> {
    match i {
        Item::Device(d) => {
            let mut v: Vec<u32> = d.parts.iter().map(Part::id).collect();
            if !v.contains(&d.id) {
                v.push(d.id);
            }
            v
        }
        other => vec![other.id()],
    }
}

/// Is the element locked with the form?
fn locked(i: &Item) -> bool {
    match i {
        Item::Form { part, .. } => part.is_some(),
        Item::Table { locked, .. } => *locked,
        Item::Device(d) => d.locked,
        _ => false,
    }
}

fn add(f: &mut SheetFile, make: impl FnOnce(u32) -> Item) -> u32 {
    let id = f.head.next_id;
    f.head.next_id += 1;
    f.items.push(make(id));
    f.head.order.push(id);
    id
}

fn text_look(size: f64) -> file::TextLook {
    file::TextLook { size_pt: size, font: TEXT_FONT.into(), bold: false, italic: false, color: "#000000".into(), align: None, turn_deg: 0.0, line_spacing: 1.0, char_spacing: 0.0 }
}

/// Changes a stroke by a look; `false` when the look is not one of a line.
fn restyle_stroke(s: &mut file::Stroke, look: &Look) -> bool {
    match look {
        Look::LineWidth(w) => s.width_pt = *w,
        Look::LineColor(c) => s.color = map::color_rec(*c),
        Look::Dash(d) => s.dash_pt = d.clone(),
        _ => return false,
    }
    true
}

/// Changes a text look by a look; `false` when the look is not one of a text.
fn restyle_text(t: &mut file::TextLook, look: &Look) -> bool {
    match look {
        Look::TextSize(v) => t.size_pt = *v,
        Look::TextColor(c) => t.color = map::color_rec(*c),
        Look::Font(n) => t.font = n.clone(),
        Look::Bold(b) => t.bold = *b,
        Look::Italic(b) => t.italic = *b,
        Look::Align(a) => t.align = Some(map::align_rec(*a)),
        _ => return false,
    }
    true
}

/// A fill that is switched off keeps its colour for when it is switched on again.
fn keep_color(fill: &file::Fill, kept: &mut Option<String>) {
    if let file::Fill::Color(c) = fill {
        *kept = Some(c.clone());
    }
}

/// A part of a device takes the looks of a text: its own text, or the name at a pin or port.
fn restyle_part(p: &mut Part, look: &Look) {
    match p {
        Part::Text { look: t, .. } => {
            restyle_text(t, look);
        }
        Part::Pin { label: Some(l), .. } | Part::Port { label: Some(l), .. } => {
            restyle_text(&mut l.look, look);
        }
        _ => {}
    }
}

fn restyle_item(i: &mut Item, look: &Look) {
    match i {
        Item::Wire { stroke, .. } | Item::Line { stroke, .. } => {
            restyle_stroke(stroke, look);
        }
        Item::Shape { figure, stroke, fill, fill_color, .. } => match look {
            // an arrow is a line: it takes no fill
            Look::Fill(_) | Look::FillColor(_) | Look::FillOwnColor if matches!(figure, file::Figure::Arrow { .. }) => {}
            Look::Fill(new) => {
                keep_color(fill, fill_color);
                *fill = map::fill_rec(*new);
                if matches!(fill, file::Fill::Color(_)) {
                    *fill_color = None;
                }
            }
            Look::FillColor(c) => match fill {
                file::Fill::Color(own) => *own = map::color_rec(*c),
                _ => *fill_color = Some(map::color_rec(*c)),
            },
            Look::FillOwnColor => {
                if !matches!(fill, file::Fill::Color(_)) {
                    *fill = file::Fill::Color(fill_color.take().unwrap_or_else(|| map::color_rec(Default::default())));
                }
            }
            _ => {
                restyle_stroke(stroke, look);
            }
        },
        Item::Text { look: t, .. } | Item::DeviceText { look: t, .. } => {
            restyle_text(t, look);
        }
        Item::Device(d) => d.parts.iter_mut().for_each(|p| restyle_part(p, look)),
        Item::Junction { .. } | Item::Graphic { .. } | Item::Form { .. } | Item::Table { .. } | Item::Other { .. } => {}
    }
}

impl Project {
    /// The main terminal that a further terminal on sheet `sheet` belongs to, when it stands on another sheet.
    fn strip_main(&mut self, sheet: u32, terminal: ElementId) -> Option<file::Device> {
        let pid = match self.folder.loaded(sheet)?.items.iter().find(|i| i.id() == terminal.as_u32())? {
            Item::Device(d) => d.placement?,
            _ => return None,
        };
        let main = self.folder.data.placements.iter().find(|p| p.id == pid)?.master?;
        let home = self.folder.data.placements.iter().find(|p| p.id == main)?.sheet;
        if home == sheet {
            return None;
        }
        let f = self.folder.read(home).ok()?;
        f.items.iter().find_map(|i| if let Item::Device(d) = i { d.placement.filter(|p| *p == main).map(|_| d.clone()) } else { None })
    }

    pub fn new(folder: Folder) -> Project {
        Project { folder, reads: Default::default(), models: Default::default(), router: None, symbols: None, forms: None, terminal_insert: TerminalInsert::default(), field_data: None }
    }

    /// A copy for a worker thread to read from: the sheets are shared (the copy and the original copy a sheet when one of
    /// them changes it), so are the models drawn so far, the router, the readers and the project values. Not for
    /// changing or saving.
    pub fn read_view(&self) -> Project {
        let models = self.models.lock().unwrap_or_else(|e| e.into_inner()).clone();
        Project {
            folder: self.folder.read_view(),
            models: Mutex::new(models),
            reads: self.reads.snapshot(),
            router: self.router.clone(),
            symbols: self.symbols.clone(),
            forms: self.forms.clone(),
            terminal_insert: self.terminal_insert,
            field_data: self.field_data.clone(),
        }
    }

    /// Plugs in the router for wires that follow a move.
    pub fn set_router(&mut self, router: Option<Arc<dyn Router>>) {
        self.router = router;
    }

    /// Plugs in the reader of the symbols to place.
    pub fn set_symbols(&mut self, symbols: Option<Arc<dyn SymbolReader>>) {
        self.symbols = symbols;
    }

    /// The picture of sheet `id` (see [`crate::draw::sheet_items`]), its symbols and its form drawn from the definitions
    /// the project keeps; without a symbol or form reader they draw nothing. `None` when the sheet is not read yet
    /// ([`Project::load_all`]).
    pub fn draw(&self, id: SheetId) -> Option<Vec<kxmodel::draw::Item>> {
        let f = self.folder.loaded(id.as_u32())?;
        let defs: HashMap<&str, &file::SymbolRec> = self.folder.data.symbols.iter().map(|s| (s.name.as_str(), s)).collect();
        let reader = self.symbols.as_deref();
        let symbol = |name: &str, at: P, turn: u8, mirror: bool| match (reader, defs.get(name).and_then(|s| s.definition())) {
            (Some(r), Some(def)) => r.drawing(&def, at, turn, mirror),
            _ => Vec::new(),
        };
        let kept = f.head.form.as_ref().and_then(|n| self.folder.data.forms.iter().find(|r| &r.name == n)).and_then(file::FormRec::definition);
        let form = match (self.forms.as_deref(), kept) {
            (Some(r), Some(def)) => r.drawing(&def, &crate::draw::field_texts(f), self.folder.data.project.logo.as_ref()),
            _ => Vec::new(),
        };
        Some(crate::draw::sheet_items(f, &symbol, &form))
    }

    /// Read the classifications of one sheet without copying the project device register.
    pub fn placement_roles(&self, id: SheetId) -> impl Iterator<Item = (kxmodel::PlacementId, kxmodel::Role, kxmodel::Class)> + '_ {
        self.folder.data.placements.iter().filter(move |p| p.sheet == id.as_u32()).map(|p| (kxmodel::PlacementId::from_i64(p.id), crate::map::role(p.role), crate::map::class(p.class)))
    }

    /// The screen hints of sheet `id` for the empty texts in `labels` (see [`crate::draw::hint_items`]).
    pub fn hints(&self, id: SheetId, labels: &HashMap<kxmodel::ElementId, &str>) -> Vec<kxmodel::draw::Item> {
        self.folder.loaded(id.as_u32()).map(|f| crate::draw::hint_items(f, labels)).unwrap_or_default()
    }

    /// Wires, junctions and pins of sheet `id` without the nets, for planning new wires (`kxmodel::wireplan`).
    pub fn wire_geometry(&self, id: SheetId) -> Option<kxmodel::graph::PageGraph> {
        Some(kxmodel::graph::PageGraph::geometry(crate::nets::input(self.folder.loaded(id.as_u32())?)))
    }

    /// The tag a device of `symbol` placed on sheet `id` would get by the rules, without placing it.
    pub fn default_tag(&self, id: SheetId, symbol: &kxmodel::edit::Symbol) -> Option<String> {
        let reader = self.symbols.as_deref()?;
        let model = Store::sheet(self, id)?;
        let devices = model::devices(&self.folder.data);
        let before = place::Before { model: &model, devices: &devices, terminal_insert: self.terminal_insert };
        place::tag_of(&before, reader, symbol, self.folder.data.project.tag_rule)
    }

    /// The sheet numbered `number`.
    pub fn sheet_numbered(&self, number: i64) -> Option<SheetId> {
        self.folder.data.project.sheets.iter().find(|s| s.number == number).map(|s| SheetId::from_u32(s.id))
    }

    /// Stable keys in book order without opening files or resolving titles.
    pub fn sheet_keys(&self) -> impl Iterator<Item = (SheetId, i64)> + '_ {
        self.folder.data.project.sheets.iter().map(|entry| (SheetId::from_u32(entry.id), entry.number))
    }

    /// Reads every sheet, so [`Store::sheet`] answers for all of them.
    pub fn load_all(&mut self) -> Result<(), crate::io::ReadError> {
        self.folder.load_all()
    }

    /// Drops every cached model (the register changed, which every sheet reads).
    pub(crate) fn forget_all(&self) {
        self.models.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }

    fn commit_register(&mut self, id: u32, mut register: Register) {
        let (renamed, mirror, channels) = (std::mem::take(&mut register.renamed), register.mirror, std::mem::take(&mut register.channels));
        register.write(&mut self.folder.data);
        self.forget(id);
        if !renamed.is_empty() {
            text::show_tags(&mut self.folder, &renamed);
        }
        if mirror || !renamed.is_empty() {
            place::refresh_mirrors(&mut self.folder);
            self.forget_all();
        }
        if !channels.is_empty() {
            channel::refresh(&mut self.folder, &channels);
            self.forget_all();
        }
    }

    pub(crate) fn forget(&self, sheet: u32) {
        self.models.lock().unwrap_or_else(|e| e.into_inner()).remove(&sheet);
    }

    fn run(f: &mut SheetFile, reg: &mut Register, cx: &Context, edit: &Edit) -> Result<(), EditError> {
        let (model, router) = (cx.model, cx.router);
        match edit {
            Edit::AddWire { from, to, stroke, .. } => Self::wires(f, &[(*from, *to)], wire_stroke(stroke.as_ref()), true),
            Edit::AddWires { pieces, stroke, junctions, .. } => Self::wires(f, pieces, wire_stroke(stroke.as_ref()), *junctions),
            Edit::AddLine { from, to, stroke, .. } => {
                if stroke.reads_as_wire() {
                    return Err(kxmodel::edit::thick_line());
                }
                let (a, b, stroke) = (*from, *to, map::stroke_rec(stroke));
                add(f, |id| Item::Line { id, a, b, stroke, outline: Some(corners(a, b)), user_lock: false });
                Ok(())
            }
            Edit::Rewire { plan, junctions, .. } => {
                follow::apply(f, plan, *junctions);
                Ok(())
            }
            Edit::SplitWire { wire, at, .. } => follow::split(f, *wire, *at),
            Edit::Resize { id, size, .. } => look::resize(f, *id, *size),
            Edit::AddJunction { at, .. } => {
                let at = *at;
                add(f, |id| Item::Junction { id, at, user_lock: false });
                Ok(())
            }
            Edit::AddText { at, text, size, .. } => {
                let (at, text, look) = (*at, text.clone(), text_look(*size));
                let (w, h) = kxmodel::new_text_box(&text, *size);
                let area = Some([at[0], at[1], at[0] + w, at[1] + h]);
                add(f, |id| Item::Text { id, at, text, look, area, placement: None, user_lock: false });
                Ok(())
            }
            Edit::AddShape { figure, stroke, fill, .. } => {
                if matches!(figure, Figure::Polygon(p) if p.len() < 2) {
                    return Err(EditError::Refused("Die Figur braucht mindestens zwei Punkte.".into()));
                }
                let figure = &ordered(figure);
                let (outline, figure, stroke, fill) = (outline(figure), map::figure_rec(figure), map::stroke_rec(stroke), map::fill_rec(*fill));
                add(f, |id| Item::Shape { id, figure, stroke, fill, fill_color: None, outline, user_lock: false });
                Ok(())
            }
            Edit::Move { ids, by, wires, .. } => {
                let items = Index::of(f).items(ids)?;
                let moved = items.iter().flat_map(|k| ids_of(&f.items[*k])).collect();
                Self::following(f, moved, *by, wires, model, router, |f| {
                    for k in &items {
                        shift_item(&mut f.items[*k], *by);
                        relocate(f, reg, *k);
                    }
                    Ok(())
                })
            }
            Edit::MoveParts { ids, by, wires, .. } => {
                let index = Index::of(f);
                let moved = ids.iter().map(|id| index.at.get(&id.as_u32()).map(|_| id.as_u32()).ok_or(EditError::NoElement(*id))).collect::<Result<Vec<u32>, _>>()?;
                Self::following(f, moved, *by, wires, model, router, |f| Self::move_parts(f, reg, ids, *by))
            }
            Edit::AddWiresLike { pieces, like, junctions, .. } => {
                let index = Index::of(f);
                let &(k, _) = index.at.get(&like.as_u32()).ok_or(EditError::NoElement(*like))?;
                let stroke = match &f.items[k] {
                    Item::Wire { stroke, .. } | Item::Line { stroke, .. } => stroke.clone(),
                    _ => return Err(EditError::WrongElement(*like, "keine Leitung")),
                };
                Self::wires(f, pieces, stroke, *junctions)
            }
            Edit::Restyle { ids, look, .. } => {
                // a part of a device changes alone, as in EWF, not the whole device
                let named: HashSet<u32> = ids.iter().map(|i| i.as_u32()).collect();
                let items = Index::of(f).items(ids)?;
                for k in &items {
                    if let Item::Wire { stroke, .. } | Item::Line { stroke, .. } = &f.items[*k] {
                        let mut after = stroke.clone();
                        restyle_stroke(&mut after, look);
                        let wire = |s: &file::Stroke| map::stroke(s).reads_as_wire();
                        if matches!(f.items[*k], Item::Wire { .. }) != wire(&after) {
                            return Err(kxmodel::edit::wire_kind_change());
                        }
                    }
                }
                for k in items {
                    match &mut f.items[k] {
                        Item::Device(d) => d.parts.iter_mut().filter(|p| named.contains(&p.id())).for_each(|p| restyle_part(p, look)),
                        i => restyle_item(i, look),
                    }
                }
                Ok(())
            }
            Edit::Order { ids, front, .. } => {
                let index = Index::of(f);
                let items = index.items(ids)?;
                let moving: HashSet<u32> = items.iter().flat_map(|k| ids_of(&f.items[*k])).collect();
                let is_locked: HashSet<u32> = f.items.iter().filter(|i| locked(i)).flat_map(ids_of).collect();
                let (moved, rest): (Vec<u32>, Vec<u32>) = f.head.order.iter().partition(|id| moving.contains(id));
                // locked form elements stay behind everything
                let first_free = if *front { rest.len() } else { rest.iter().position(|id| !is_locked.contains(id)).unwrap_or(rest.len()) };
                let mut order = rest;
                let tail = order.split_off(first_free);
                order.extend(moved);
                order.extend(tail);
                f.head.order = order;
                Ok(())
            }
            Edit::Delete { ids, .. } => {
                let register = &mut reg.placements;
                let items = Index::of(f).items(ids)?;
                let gone: HashSet<u32> = items.iter().flat_map(|k| ids_of(&f.items[*k])).collect();
                let placements: HashSet<i64> = items.iter().filter_map(|k| if let Item::Device(d) = &f.items[*k] { d.placement } else { None }).collect();
                let pins: Vec<P> = items
                    .iter()
                    .filter_map(|k| if let Item::Device(d) = &f.items[*k] { Some(d) } else { None })
                    .flat_map(|d| d.parts.iter().filter_map(|p| if let Part::Pin { at, .. } = p { Some(*at) } else { None }))
                    .collect();
                for k in items.iter().rev() {
                    f.items.remove(*k);
                }
                f.head.order.retain(|id| !gone.contains(id));
                Self::close_gaps(f, &pins);
                if !placements.is_empty() {
                    register.retain(|p| !placements.contains(&p.id));
                    unlink(register, &placements);
                }
                Ok(())
            }
            Edit::SetFreeText { text, to, .. } => {
                let index = Index::of(f);
                match index.at.get(&text.as_u32()) {
                    None => Err(EditError::NoElement(*text)),
                    Some((k, false)) => match &mut f.items[*k] {
                        Item::Text { .. } => {
                            text::put_free_text(&mut f.items[*k], to);
                            Ok(())
                        }
                        _ => Err(EditError::WrongElement(*text, "kein freier Text")),
                    },
                    Some(_) => Err(EditError::WrongElement(*text, "kein freier Text")),
                }
            }
            Edit::Place { symbol, at, tag, turn, splice, .. } => match (cx.symbols, model, cx.devices) {
                (Some(reader), Some(model), Some(devices)) => {
                    let before = place::Before { model, devices, terminal_insert: cx.terminal_insert };
                    place::place(f, reg, &before, reader, &place::New { symbol, at: *at, tag: tag.as_deref(), turn, splice })
                }
                _ => Err(refused("Symbole setzen")),
            },
            Edit::Link { view, to, .. } => match (model, cx.devices) {
                (Some(model), Some(devices)) => {
                    let before = place::Before { model, devices, terminal_insert: cx.terminal_insert };
                    link::link(f, reg, &before, cx.symbols, *view, *to)
                }
                _ => Err(EditError::NoSheet(edit.sheet())),
            },
            Edit::LinkPrinciple { view, master, .. } => match (model, cx.devices) {
                (Some(model), Some(devices)) => {
                    let before = place::Before { model, devices, terminal_insert: cx.terminal_insert };
                    link::link_principle(f, reg, &before, *view, *master)
                }
                _ => Err(EditError::NoSheet(edit.sheet())),
            },
            Edit::UnlinkPrinciple { view, .. } => link::unlink_principle(f, reg, *view),
            Edit::AddFields { view, fields, .. } => match (model, cx.devices) {
                (Some(model), Some(devices)) => {
                    let before = place::Before { model, devices, terminal_insert: cx.terminal_insert };
                    link::add_fields(f, reg, &before, *view, fields)
                }
                _ => Err(EditError::NoSheet(edit.sheet())),
            },
            Edit::SplitStrip { terminal, rest, tag, .. } => strip::split(f, reg, cx.strip_main, *terminal, rest, tag),
            Edit::Redraw { device, symbol, .. } => match cx.symbols {
                Some(reader) => redraw::redraw(f, reg, reader, *device, symbol),
                None => Err(refused("Symbole umzustellen")),
            },
            Edit::Scale { device, percent, .. } => scale::scale(f, reg, cx.symbols, *device, *percent),
            Edit::Turn { ids, turn, .. } => turn::turn(f, ids, *turn),
            Edit::RenameDevice { device, tag, .. } => text::rename_device(reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *device, tag),
            Edit::SetTag { device, tag, .. } => {
                text::set_tag(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *device, tag)?;
                place::reassign_contacts(f, reg, cx.symbols);
                Ok(())
            }
            Edit::SetArticle { device, article, .. } => text::set_article(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *device, article),
            Edit::SetDeviceText { device, field, text, .. } => text::set_device_text(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *device, field, text),
            Edit::SetPinName { pin, name, .. } => text::set_pin_name(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *pin, name),
            Edit::SetText { text, to, .. } => {
                text::set_text(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *text, to)?;
                place::reassign_contacts(f, reg, cx.symbols);
                Ok(())
            }
            Edit::SetNumberedText { device, number, text, .. } => text::set_numbered_text(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *device, *number, text),
            Edit::SetLock { ids, on, .. } => lock::set_lock(f, ids, *on),
            Edit::AddFormField { key, rect, size, .. } => {
                let (form, outline, look) = (file::FormKind::Field(key.code()), Some(*rect), Some(text_look(*size)));
                add(f, |id| Item::Form { id, form, part: None, text: None, outline, look });
                Ok(())
            }
            Edit::SetPathGrid { first, count, .. } => forms::set_path_grid(f, *first, *count),
            Edit::FieldKey { field, key, .. } => match f.items.iter_mut().find(|i| i.id() == field.as_u32()) {
                Some(Item::Form { form: file::FormKind::Field(k), .. }) => {
                    *k = key.code();
                    Ok(())
                }
                Some(_) => Err(EditError::WrongElement(*field, "kein Feld des Formulars")),
                None => Err(EditError::NoElement(*field)),
            },
            Edit::SetCore { conductor, core, .. } => cores::set_core(f, reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *conductor, core.as_ref()),
            Edit::SetConductorColor { conductor, color, .. } => cores::set_conductor_color(f, model.ok_or(EditError::NoSheet(edit.sheet()))?, *conductor, *color),
            Edit::LinkChannel { view, row, .. } => channel::link(reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *view, *row),
            Edit::SeatChannel { row, card, address, pins, .. } => channel::seat(reg, model.ok_or(EditError::NoSheet(edit.sheet()))?, *row, *card, address, pins),
            #[allow(unreachable_patterns)]
            _ => Err(refused("Diese Operation")),
        }
    }

    /// Does `mover` and lets the wires attached to `moved` follow as `wires` says: the plan is made before, applied after.
    fn following(
        f: &mut SheetFile,
        moved: Vec<u32>,
        by: P,
        wires: &Wires,
        model: Option<&Sheet>,
        router: Option<&dyn Router>,
        mover: impl FnOnce(&mut SheetFile) -> Result<(), EditError>,
    ) -> Result<(), EditError> {
        let (grid, dots) = match wires {
            Wires::Stay => return mover(f),
            Wires::Follow => (None, true),
            Wires::FollowOn { grid, dots } => (Some(*grid), *dots),
        };
        let grid = grid.unwrap_or(if f.head.header.grid_pt > 0.0 { f.head.header.grid_pt } else { 10.0 });
        let ids: Vec<ElementId> = {
            let at: HashMap<u32, usize> = f.head.order.iter().enumerate().map(|(k, id)| (*id, k)).collect();
            let mut v = moved.clone();
            v.sort_by_key(|id| at.get(id).copied().unwrap_or(usize::MAX));
            v.into_iter().map(ElementId::from_u32).collect()
        };
        let route: FollowFn = match (router, model) {
            (Some(r), Some(m)) => r.follow(m, &ids, by, grid),
            _ => Box::new(plain_follow),
        };
        let plan = kxmodel::follow::plan_move(&follow::fabric(f), &ids.iter().copied().collect(), by, &*route);
        mover(f)?;
        follow::apply(f, &plan, dots);
        Ok(())
    }

    /// Moves exactly the named elements: a part of a device alone, the device staying where it is.
    fn move_parts(f: &mut SheetFile, reg: &mut Register, ids: &[ElementId], by: P) -> Result<(), EditError> {
        let index = Index::of(f);
        let mut whole = BTreeSet::new();
        let mut parts: BTreeMap<usize, HashSet<u32>> = BTreeMap::new();
        for id in ids {
            let &(k, in_device) = index.at.get(&id.as_u32()).ok_or(EditError::NoElement(*id))?;
            if in_device {
                parts.entry(k).or_default().insert(id.as_u32());
            } else {
                whole.insert(k);
            }
        }
        for k in whole {
            shift_item(&mut f.items[k], by);
        }
        for (k, named) in parts {
            let Item::Device(d) = &mut f.items[k] else { continue };
            for p in d.parts.iter_mut().filter(|p| named.contains(&p.id())) {
                // the insertion point and the frame of the symbol are those of its drawing
                if matches!(p, Part::Symbol { .. }) {
                    shift(&mut d.at, by);
                    shift_rect(&mut d.frame, by);
                }
                shift_part(p, by);
            }
            text::refresh_outline(d);
            relocate(f, reg, k);
        }
        Ok(())
    }

    /// A device that sat in a wire leaves no gap: the pieces on both sides of its removed `pins` join into one.
    fn close_gaps(f: &mut SheetFile, pins: &[P]) {
        let at: HashMap<u32, usize> = f.items.iter().enumerate().map(|(k, i)| (i.id(), k)).collect();
        let (slots, ends): (Vec<usize>, Vec<(P, P)>) = f
            .head
            .order
            .iter()
            .filter_map(|id| at.get(id))
            .filter_map(|k| match &f.items[*k] {
                Item::Wire { a, b, .. } | Item::Line { a, b, .. } => Some((*k, (*a, *b))),
                _ => None,
            })
            .unzip();
        let mut gone = HashSet::new();
        for (i, j, (a, b)) in kxmodel::graph::gap_joins(&ends, pins) {
            match &mut f.items[slots[i]] {
                Item::Wire { a: x, b: y, .. } => (*x, *y) = (a, b),
                Item::Line { a: x, b: y, outline, .. } => {
                    (*x, *y) = (a, b);
                    *outline = Some(corners(a, b));
                }
                _ => {}
            }
            gone.insert(f.items[slots[j]].id());
        }
        f.items.retain(|i| !gone.contains(&i.id()));
        f.head.order.retain(|id| !gone.contains(id));
    }

    /// Wire pieces in order; with `junctions` the dots for all of them after the last, by the rule of the nets.
    fn wires(f: &mut SheetFile, pieces: &[(P, P)], stroke: file::Stroke, junctions: bool) -> Result<(), EditError> {
        if !map::stroke(&stroke).reads_as_wire() {
            return Err(kxmodel::edit::thin_wire());
        }
        let mut new = Vec::new();
        for (a, b) in pieces {
            let (a, b, stroke) = (*a, *b, stroke.clone());
            new.push(ElementId::from_u32(add(f, |id| Item::Wire { id, a, b, stroke, potential: None, conductor: None, user_lock: false })));
        }
        if junctions {
            let g = PageGraph::build(crate::nets::input(f));
            for p in junction_points(&g, &[], &HashSet::new(), &new) {
                let at = unkey(p);
                add(f, |id| Item::Junction { id, at, user_lock: false });
            }
        }
        Ok(())
    }
}

impl Store for Project {
    fn batch_placements(&mut self, sheet: SheetId, draw: &mut dyn FnMut(&mut dyn Store)) -> Option<Result<(), EditError>> {
        Some(self.placement_batch(sheet, draw))
    }

    fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError> {
        let sheet = edit.sheet();
        let id = sheet.as_u32();
        self.folder.read(id).map_err(|_| EditError::NoSheet(sheet))?;
        if let Edit::Swap { device, symbol, .. } = edit {
            return self.swap(sheet, *device, symbol);
        }
        // the operations on texts look at the model of the sheet as it is
        let follows = |w: &Wires| self.router.is_some() && !matches!(w, Wires::Stay);
        let placing = (matches!(edit, Edit::Place { .. }) && self.symbols.is_some()) || matches!(edit, Edit::Link { .. } | Edit::LinkPrinciple { .. } | Edit::AddFields { .. });
        let needs_model = match edit {
            Edit::SetTag { .. }
            | Edit::RenameDevice { .. }
            | Edit::SetArticle { .. }
            | Edit::SetDeviceText { .. }
            | Edit::SetPinName { .. }
            | Edit::SetText { .. }
            | Edit::SetNumberedText { .. }
            | Edit::LinkChannel { .. }
            | Edit::SeatChannel { .. }
            | Edit::SetCore { .. }
            | Edit::SetConductorColor { .. } => true,
            Edit::Move { wires, .. } | Edit::MoveParts { wires, .. } => follows(wires),
            _ => placing,
        };
        let model = if matches!(edit, Edit::RenameDevice { .. } | Edit::SetArticle { .. } | Edit::SetDeviceText { .. }) {
            self.folder.loaded(id).map(|f| Arc::new(model::layout(f)))
        } else if needs_model {
            Store::sheet(self, sheet)
        } else {
            None
        };
        let devices = placing.then(|| model::devices(&self.folder.data));
        let (router, symbols) = (self.router.clone(), self.symbols.clone());
        let strip_main = match edit {
            Edit::SplitStrip { terminal, .. } => self.strip_main(id, *terminal),
            _ => None,
        };
        let (f, data) = self.folder.sheet_and_data(id).map_err(|_| EditError::NoSheet(sheet))?;
        // work on copies: a refused operation leaves the project as it was
        let mut work = f.clone();
        let mut register = Register::of(data);
        let cx = Context {
            model: model.as_deref(),
            devices: devices.as_ref(),
            router: router.as_deref(),
            symbols: symbols.as_deref(),
            terminal_insert: self.terminal_insert,
            strip_main: strip_main.as_ref(),
        };
        Self::run(&mut work, &mut register, &cx, edit)?;
        let from = f.head.next_id;
        let new = work.head.order.iter().filter(|i| **i >= from).map(|i| ElementId::from_u32(*i)).collect();
        *f = work;
        self.commit_register(id, register);
        Ok(Applied { new })
    }

    fn sheet(&self, sheet: SheetId) -> Option<Arc<Sheet>> {
        let id = sheet.as_u32();
        let mut models = self.models.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(m) = models.get(id) {
            return Some(m);
        }
        let m = Arc::new(self.reads.model(sheet, self.folder.loaded(id)?, &self.folder.data));
        models.insert(id, m.clone());
        Some(m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::edit::{Fill, Rgb};

    fn shape(figure: file::Figure, fill: file::Fill) -> Item {
        Item::Shape { id: 1, figure, stroke: map::stroke_rec(&Stroke::default()), fill, fill_color: None, outline: None, user_lock: false }
    }

    fn fills(i: &Item) -> (file::Fill, Option<String>) {
        match i {
            Item::Shape { fill, fill_color, .. } => (fill.clone(), fill_color.clone()),
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_fill_switched_off_keeps_its_colour_for_when_it_is_switched_on_again() {
        let mut s = shape(file::Figure::Rect { a: [0.0, 0.0], b: [1.0, 1.0] }, file::Fill::Color("#0066cc".into()));
        restyle_item(&mut s, &Look::Fill(Fill::None));
        assert_eq!(fills(&s), (file::Fill::None, Some("#0066cc".into())));
        restyle_item(&mut s, &Look::FillColor(Rgb(1, 2, 3)));
        assert_eq!(fills(&s), (file::Fill::None, Some("#010203".into())));
        restyle_item(&mut s, &Look::FillOwnColor);
        assert_eq!(fills(&s), (file::Fill::Color("#010203".into()), None));
        restyle_item(&mut s, &Look::FillColor(Rgb(255, 0, 0)));
        assert_eq!(fills(&s), (file::Fill::Color("#ff0000".into()), None));
    }

    #[test]
    fn a_shape_without_colour_fills_black_and_an_arrow_takes_no_fill() {
        let mut s = shape(file::Figure::Oval { a: [0.0, 0.0], b: [1.0, 1.0] }, file::Fill::Paper);
        restyle_item(&mut s, &Look::FillOwnColor);
        assert_eq!(fills(&s), (file::Fill::Color("#000000".into()), None));
        let mut arrow = shape(file::Figure::Arrow { from: [0.0, 0.0], to: [1.0, 1.0] }, file::Fill::None);
        restyle_item(&mut arrow, &Look::Fill(Fill::Paper));
        assert_eq!(fills(&arrow), (file::Fill::None, None));
    }

    #[test]
    fn a_moved_pin_takes_the_box_of_its_label_along() {
        let look = text_look(10.0);
        let mut p = Part::Pin {
            id: 1,
            name: "1".into(),
            at: [10.0, 10.0],
            label: Some(file::PinLabel { text: "1".into(), at: Some([10.0, 10.0]), area: Some([13.0, 6.0, 20.0, 18.0]), look }),
            outline: Some([10.0, 6.0, 20.0, 18.0]),
        };
        shift_part(&mut p, [5.0, -1.0]);
        let Part::Pin { at, label, outline, .. } = p else { unreachable!() };
        assert_eq!((at, outline), ([15.0, 9.0], Some([15.0, 5.0, 25.0, 17.0])));
        assert_eq!(label.map(|l| (l.at, l.area)), Some((Some([15.0, 9.0]), Some([18.0, 5.0, 25.0, 17.0]))));
    }
}

mod create;
