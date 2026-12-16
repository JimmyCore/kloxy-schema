//! A sheet as a model: devices, wires, junctions, free texts, graphics, form, and the attributes of the sheet.
//!
//! Every element carries its fixed id (`ElementId`); a device's placement (`Placement`) also the ids of its parts
//! (`members`) and its id in the project (`PlacementId`), which its texts carry too. Which device it shows is told
//! by the project's device register (`crate::Devices`).

use crate::{Align, Class, ElementId, Family, Field, Known, Origin, PageHeader, PlacementId, Rect, Role, SheetBands, SheetKind, P};

/// Pin of a device.
#[derive(Clone, Debug, PartialEq)]
pub struct Pin {
    pub id: ElementId,
    /// pin name (`13`, `L1`, `PE`; for terminals the terminal number)
    pub name: String,
    pub at: P,
}

/// Text of a device (tag, type, pin …) with its font.
#[derive(Clone, Debug, PartialEq)]
pub struct DevText {
    pub id: ElementId,
    pub field: Field,
    pub text: String,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// placement the text belongs to (the same as the symbol's)
    pub placement: Option<PlacementId>,
    /// how the text is justified, when the format says
    pub align: Option<Align>,
    /// point of the text: for a pin and a connection point the point itself, else the corner of the text frame
    pub at: Option<P>,
}

/// Placement of a device on the sheet (one symbol group): coil, contact, terminal, principle symbol. The device itself
/// (tag, place, all its placements) is in the project's device register (`crate::Devices`).
#[derive(Clone, Debug, PartialEq)]
pub struct Placement {
    /// id of the device on the sheet (the first of its parts)
    pub id: ElementId,
    /// all parts, in drawing order: symbol, texts, pins, frame
    pub members: Vec<ElementId>,
    /// the symbol itself
    pub symbol: ElementId,
    /// name of the symbol in the library, empty when there is none
    pub symbol_name: String,
    /// the size the symbol is drawn at in percent of the library's (a step of [`crate::scale::STEPS`]); 100 when it
    /// is drawn as the library has it
    pub scale: u32,
    /// article (type) at the symbol, empty when there is none
    pub article: String,
    pub class: Class,
    /// role of this placement in the device (main, part, placement elsewhere)
    pub role: Role,
    /// family of the symbol: a part symbol belongs to the main symbol of the same family
    pub family: Family,
    /// insertion point
    pub at: P,
    /// outline of all parts of the device (symbol, texts, pins), x0, y0, x1, y1
    pub bbox: Option<Rect>,
    /// frame of the symbol drawing (without texts), x0, y0, x1, y1
    pub frame: Option<Rect>,
    /// id of this placement in the project
    pub placement: Option<PlacementId>,
    /// part symbol: the placement of the main symbol, e.g. a contact on its coil
    pub master: Option<PlacementId>,
    pub pins: Vec<Pin>,
    pub texts: Vec<DevText>,
}

impl Placement {
    /// Text of a field (the first if there are several).
    pub fn text(&self, field: &Field) -> Option<&DevText> {
        self.texts.iter().find(|t| &t.field == field)
    }

    /// Tag, one line, trimmed; empty when the device shows none (part symbols).
    pub fn tag(&self) -> String {
        self.text(&Field::Tag).map(|t| t.text.trim().replace('\n', " ")).unwrap_or_default()
    }

    /// Does the element belong to this device?
    pub fn contains(&self, id: ElementId) -> bool {
        self.members.contains(&id)
    }

    /// The last part (end of the group).
    pub fn last(&self) -> ElementId {
        self.members.last().copied().unwrap_or(self.id)
    }

    /// Pin by name.
    pub fn pin(&self, name: &str) -> Option<&Pin> {
        self.pins.iter().find(|p| p.name.trim() == name)
    }
}

/// Electrical wire (one straight piece).
#[derive(Clone, Debug, PartialEq)]
pub struct Wire {
    pub id: ElementId,
    pub a: P,
    pub b: P,
    /// line width in pt
    pub width: f64,
}

impl Wire {
    pub fn horizontal(&self) -> bool {
        (self.a[1] - self.b[1]).abs() < 0.01
    }
    pub fn vertical(&self) -> bool {
        (self.a[0] - self.b[0]).abs() < 0.01
    }
    /// Does the wire end in `p`?
    pub fn ends_at(&self, p: P) -> bool {
        crate::same(self.a, p) || crate::same(self.b, p)
    }
    /// Smallest and largest x.
    pub fn x_span(&self) -> (f64, f64) {
        (self.a[0].min(self.b[0]), self.a[0].max(self.b[0]))
    }
    /// Length of the stretch both wires cover on the same line (0 if they only touch, cross or run apart).
    pub fn overlap(&self, other: &Wire) -> f64 {
        let d = [self.b[0] - self.a[0], self.b[1] - self.a[1]];
        let len = (d[0] * d[0] + d[1] * d[1]).sqrt();
        if len < 0.01 {
            return 0.0;
        }
        // distance of a point from this wire's line, and its position along it
        let off = |p: P| (d[0] * (p[1] - self.a[1]) - d[1] * (p[0] - self.a[0])).abs() / len;
        if off(other.a) >= 0.01 || off(other.b) >= 0.01 {
            return 0.0;
        }
        let t = |p: P| (d[0] * (p[0] - self.a[0]) + d[1] * (p[1] - self.a[1])) / len;
        let (s0, s1) = (t(other.a).min(t(other.b)), t(other.a).max(t(other.b)));
        (len.min(s1) - s0.max(0.0)).max(0.0)
    }
}

/// Junction (branch).
#[derive(Clone, Debug, PartialEq)]
pub struct Junction {
    pub id: ElementId,
    pub at: P,
}

/// Free text (not part of a device, not form).
#[derive(Clone, Debug, PartialEq)]
pub struct FreeText {
    pub id: ElementId,
    pub text: String,
    /// corner of the text frame
    pub at: P,
    pub size: f64,
    pub bold: bool,
    pub font: String,
    /// placement the text belongs to (label in the principle diagram)
    pub placement: Option<PlacementId>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ShapeKind {
    /// line that is no wire (thin or dashed)
    Line,
    /// arrow: graphics, no wire, not for connecting
    Arrow,
    Rect,
    /// rectangle with round corners
    RoundRect,
    Oval,
    Poly,
    Arc,
}

/// Graphics without electrical meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub id: ElementId,
    pub kind: ShapeKind,
    pub bbox: Option<Rect>,
    /// start and end, for a line
    pub ends: Option<(P, P)>,
    /// corners of a polygon, in order (closed: the last equals the first)
    pub points: Vec<P>,
    /// with a filled area
    pub filled: bool,
}

/// A placed symbol that is no device: a drawing of the library without tag, pins or register entry.
#[derive(Clone, Debug, PartialEq)]
pub struct Graphic {
    pub id: ElementId,
    /// name of the library symbol it was set from
    pub symbol_name: String,
    /// insertion point
    pub at: P,
    /// outline of the drawing as it stands
    pub frame: Option<Rect>,
}

/// Kind of a form part.
#[derive(Clone, Debug, PartialEq)]
pub enum FormKind {
    /// data field with its key (project name, sheet number …); empty for free fields
    Field(String),
    /// company logo
    Logo,
    Other,
}

/// A part of the form (frame, title block), locked.
#[derive(Clone, Debug, PartialEq)]
pub struct FormItem {
    pub id: ElementId,
    pub kind: FormKind,
    pub text: Option<String>,
    /// the box it covers, x0, y0, x1, y1
    pub bbox: Option<Rect>,
}

/// What a list enumerates.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ListOf {
    /// table of contents: the sheets
    Pages,
    /// parts list: the articles
    Parts,
    /// terminal plan
    Terminals,
    /// cable list
    Cables,
    /// device list of the cabinet view
    Cabinet,
    Other,
}

/// Kind of a list or work field.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TableKind {
    /// list with fixed rows (terminal plan, parts list …)
    List(ListOf),
    /// work field: cabinet view of a place
    Work,
}

/// A list or work field: the sheet is a list sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub id: ElementId,
    pub kind: TableKind,
    /// first entry the list shows (from 1)
    pub first: usize,
    /// number of rows, as printed
    pub rows: usize,
    /// of which with content
    pub filled: usize,
    /// place of the cabinet view (work field only), else empty
    pub place: String,
}

/// Which part of a device an object is.
#[derive(Clone, Debug, PartialEq)]
pub enum DevPart {
    /// start or end of the group
    Frame,
    /// the symbol itself
    Symbol,
    /// a text of the device (also a pin: `Field::Pin`)
    Text(Field),
    Other,
}

/// What an element is in the model (`Sheet::what`).
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// part of the form (locked)
    Form,
    /// part of a device: place in `devices` and which part
    Device {
        dev: usize,
        part: DevPart,
    },
    /// wire: place in `wires`
    Wire(usize),
    /// thin line: place in `shapes`
    Line(usize),
    /// junction: place in `junctions`
    Junction(usize),
    /// free text: place in `texts`
    Text(usize),
    /// device text outside a group: place in `loose_texts`
    Loose(usize),
    /// other graphics: place in `shapes`
    Shape(usize),
    /// placed symbol without a device: place in `graphics`
    Graphic(usize),
    /// list or work field
    Table,
    Other,
}

/// A sheet.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sheet {
    /// stays with the sheet when it gets another number
    pub id: crate::SheetId,
    /// the id the next new element gets; ids of deleted elements are never given again
    pub next_id: ElementId,
    pub header: PageHeader,
    /// what the sheet is
    pub kind: Known<SheetKind>,
    /// height of the terminal line: the row of terminals the field devices hang below
    pub terminal_line: Option<Known<f64>>,
    /// distances of cables and field devices below the terminal line
    pub bands: Option<Known<SheetBands>>,
    /// how wires were told apart from graphic lines (in EWF by line width and dash)
    pub wire_origin: Origin,
    pub devices: Vec<Placement>,
    /// locked symbol groups: belong to the form (`form`) but read like devices, e.g. the channel rows of a PLC card
    /// locked together with the card
    pub locked_devices: Vec<Placement>,
    pub wires: Vec<Wire>,
    pub junctions: Vec<Junction>,
    /// conductors: runs of wire pieces with their ends
    pub conductors: Vec<crate::Conductor>,
    /// nets: what is conductively connected on the sheet
    pub nets: Vec<crate::Net>,
    /// net per wire piece, junction and pin (place in `nets`)
    pub net_index: std::collections::HashMap<ElementId, usize>,
    pub texts: Vec<FreeText>,
    pub shapes: Vec<Shape>,
    /// placed symbols that are no device
    pub graphics: Vec<Graphic>,
    /// parts of the form (frame, title block): locked, never part of a proposal; ascending
    pub form: Vec<ElementId>,
    /// list and work fields (terminal plan, parts list, cabinet view): the sheet is a list sheet
    pub tables: Vec<Table>,
    /// form parts with their kind (all locked objects, like `form`)
    pub form_items: Vec<FormItem>,
    /// device texts outside a group (rare, e.g. a tag standing alone)
    pub loose_texts: Vec<DevText>,
    /// outlines of the form parts (per object with an outline, in the same order as the objects)
    pub form_boxes: Vec<Rect>,
    /// all elements in drawing order (the first lies at the bottom)
    pub order: Vec<ElementId>,
    /// per element what it is in the model, in the same order as `order`
    pub what: Vec<What>,
    /// place of every id in `order` (`set_order` builds it)
    pub index: std::collections::HashMap<ElementId, usize>,
    /// the elements the user locked (`Edit::SetLock`); a locked device has all its parts here. Not the form, which is
    /// locked by its nature.
    pub user_locked: std::collections::HashSet<ElementId>,
}

impl Sheet {
    /// Sets the drawing order and remembers the place of every id.
    pub fn set_order(&mut self, order: Vec<ElementId>) {
        self.index = order.iter().enumerate().map(|(i, id)| (*id, i)).collect();
        self.order = order;
    }

    /// Is the element on the sheet?
    pub fn has(&self, id: ElementId) -> bool {
        self.index.contains_key(&id)
    }

    /// Place of the element in the drawing order.
    pub fn pos_of(&self, id: ElementId) -> Option<usize> {
        self.index.get(&id).copied()
    }

    /// The element at place `pos` of the drawing order.
    pub fn at_pos(&self, pos: usize) -> Option<ElementId> {
        self.order.get(pos).copied()
    }

    /// What element `id` is; `What::Other` for an id that does not exist.
    pub fn what(&self, id: ElementId) -> &What {
        self.pos_of(id).and_then(|p| self.what.get(p)).unwrap_or(&What::Other)
    }

    /// Sorts ids by drawing order (unknown first, by id).
    pub fn sort_by_order(&self, ids: &mut [ElementId]) {
        ids.sort_by_key(|i| (self.pos_of(*i), *i));
    }

    /// The device an element belongs to.
    pub fn device_of(&self, id: ElementId) -> Option<&Placement> {
        // a sheet built by hand (tests) has no per-element map: then through the parts of the devices
        if self.what.is_empty() {
            return self.devices.iter().find(|d| d.contains(id));
        }
        match self.what(id) {
            What::Device { dev, .. } => self.devices.get(*dev),
            _ => None,
        }
    }

    /// The placement an element is a part of: that of its device, or that of the tag text of a housing, which is no device.
    pub fn tagged_placement_of(&self, id: ElementId) -> Option<PlacementId> {
        self.device_of(id).and_then(|d| d.placement).or_else(|| self.loose_texts.iter().find(|t| t.id == id && t.field == Field::Tag).and_then(|t| t.placement))
    }

    /// An element that stands for the placement `p` on the sheet: a part of its device, or the tag text of a housing.
    pub fn element_of(&self, p: PlacementId) -> Option<ElementId> {
        let device = self.devices.iter().find(|d| d.placement == Some(p)).map(|d| d.id);
        device.or_else(|| self.loose_texts.iter().find(|t| t.field == Field::Tag && t.placement == Some(p)).map(|t| t.id))
    }

    /// Is the element a wire or a thin line (not form, not in a device)?
    pub fn is_line(&self, id: ElementId) -> bool {
        matches!(self.what(id), What::Wire(_) | What::Line(_))
    }

    /// Net (place in `nets`) of a wire, a junction or a pin.
    pub fn net_of(&self, id: ElementId) -> Option<usize> {
        self.net_index.get(&id).copied()
    }

    /// The potential each net gets from the names of the interruption points on it (`L1`, `N`, `PE`, `+24V`), in the
    /// order of `nets`; a net with several names takes the first in sort order.
    pub fn break_potentials(&self) -> Vec<Option<crate::Potential>> {
        let mut names: Vec<Vec<String>> = vec![Vec::new(); self.nets.len()];
        for d in self.devices.iter().filter(|d| d.class == Class::Break) {
            for p in d.pins.iter().filter(|p| !p.name.trim().is_empty()) {
                if let Some(n) = self.net_of(p.id).and_then(|n| names.get_mut(n)) {
                    n.push(p.name.trim().to_string());
                }
            }
        }
        names
            .into_iter()
            .map(|mut ns| {
                ns.sort();
                ns.first().and_then(|n| crate::Potential::from_stored_name(n))
            })
            .collect()
    }

    /// The conductor a wire piece belongs to.
    pub fn conductor_of(&self, wire: ElementId) -> Option<&crate::Conductor> {
        let net = self.nets.get(self.net_of(wire)?)?;
        net.conductors.iter().filter_map(|c| self.conductors.get(*c)).find(|c| c.wires.contains(&wire))
    }

    /// The conductors that hang on `x` (at an end or in the middle).
    pub fn conductors_at(&self, x: crate::End) -> impl Iterator<Item = &crate::Conductor> {
        self.conductors.iter().filter(move |c| c.touches(x))
    }

    /// The device on this sheet.
    pub fn placement(&self, placement: PlacementId) -> Option<&Placement> {
        self.devices.iter().find(|d| d.placement == Some(placement))
    }

    /// All device texts of a device: those in its group and loose ones belonging to it.
    pub fn texts_of(&self, placement: PlacementId) -> impl Iterator<Item = &DevText> {
        self.dev_texts().filter(move |t| t.placement == Some(placement))
    }

    /// All device texts of the sheet: those of the devices, then the loose ones.
    pub fn dev_texts(&self) -> impl Iterator<Item = &DevText> {
        self.devices.iter().flat_map(|d| d.texts.iter()).chain(self.loose_texts.iter())
    }

    /// Field of a device text (in the device or loose); `None` for everything else.
    pub fn field_of(&self, id: ElementId) -> Option<&Field> {
        match self.what(id) {
            What::Device { part: DevPart::Text(f), .. } => Some(f),
            What::Loose(i) => self.loose_texts.get(*i).map(|t| &t.field),
            _ => None,
        }
    }

    /// Device or locked symbol group an element belongs to.
    pub fn group_of(&self, id: ElementId) -> Option<&Placement> {
        self.device_of(id).or_else(|| self.locked_devices.iter().find(|d| d.contains(id)))
    }

    /// The elements with the whole device or locked group each belongs to, in drawing order; ids not on the sheet drop.
    pub fn expand_groups(&self, ids: &[ElementId]) -> Vec<ElementId> {
        let mut all: Vec<ElementId> = Vec::new();
        for &id in ids {
            match self.group_of(id) {
                Some(g) => all.extend(&g.members),
                None => all.push(id),
            }
        }
        let mut at: Vec<(usize, ElementId)> = all.into_iter().filter_map(|i| self.pos_of(i).map(|p| (p, i))).collect();
        at.sort_unstable();
        at.dedup();
        at.into_iter().map(|(_, i)| i).collect()
    }

    /// Device or locked symbol group of a placement.
    pub fn group_by_placement(&self, placement: PlacementId) -> Option<&Placement> {
        self.placement(placement).or_else(|| self.locked_devices.iter().find(|d| d.placement == Some(placement)))
    }

    /// Placement (in the project) of the first device one of the elements belongs to.
    pub fn placement_of(&self, ids: impl IntoIterator<Item = ElementId>) -> Option<PlacementId> {
        ids.into_iter().find_map(|i| self.device_of(i)).and_then(|d| d.placement)
    }

    /// Parts of a device on the sheet: the first element per field and the pins in order.
    pub fn parts_of(&self, placement: PlacementId) -> (std::collections::HashMap<Field, ElementId>, Vec<ElementId>) {
        let mut f = std::collections::HashMap::new();
        let mut pins = Vec::new();
        let mut all: Vec<&DevText> = self.texts_of(placement).collect();
        all.sort_by_key(|t| (self.pos_of(t.id), t.id));
        for t in all {
            if t.field == Field::Pin {
                pins.push(t.id);
            } else {
                f.entry(t.field.clone()).or_insert(t.id);
            }
        }
        (f, pins)
    }

    /// A pin: the pin itself.
    pub fn pin_at(&self, id: ElementId) -> Option<&Pin> {
        self.device_of(id).and_then(|d| d.pins.iter().find(|p| p.id == id))
    }

    /// Is the element a free text (not form, not in a device)?
    pub fn is_free_text(&self, id: ElementId) -> bool {
        matches!(self.what(id), What::Text(_))
    }

    /// Outline of an element: a device with all parts (whichever part is named), a wire or line by its ends, graphics
    /// by their corners, a point or text at its place. `None` for form, list fields and unknown ids.
    pub fn extent(&self, id: ElementId) -> Option<Rect> {
        let pt = |p: P| [p[0], p[1], p[0], p[1]];
        let span = |a: P, b: P| [a[0].min(b[0]), a[1].min(b[1]), a[0].max(b[0]), a[1].max(b[1])];
        if let Some(d) = self.device_of(id) {
            return Some(d.bbox.or(d.frame).unwrap_or(pt(d.at)));
        }
        match self.what(id) {
            What::Wire(i) => self.wires.get(*i).map(|w| span(w.a, w.b)),
            What::Line(i) | What::Shape(i) => self
                .shapes
                .get(*i)
                .and_then(|s| s.bbox.or(s.ends.map(|(a, b)| span(a, b))).or_else(|| s.points.iter().map(|p| pt(*p)).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]))),
            What::Graphic(i) => self.graphics.get(*i).map(|g| g.frame.map_or(pt(g.at), |f| [f[0].min(g.at[0]), f[1].min(g.at[1]), f[2].max(g.at[0]), f[3].max(g.at[1])])),
            What::Junction(i) => self.junctions.get(*i).map(|j| pt(j.at)),
            What::Text(i) => self.texts.get(*i).map(|t| pt(t.at)),
            What::Loose(i) => self.loose_texts.get(*i).and_then(|t| t.at).map(pt),
            _ => None,
        }
    }

    /// Elements not completely inside `area` (up to 0.5 pt): first the devices (once each, with their id), then
    /// wires, graphics, points and texts, each in drawing order. A moved device drags its wires along; the device is
    /// named first.
    pub fn outside(&self, area: Rect) -> Vec<ElementId> {
        let inside = |r: Rect| crate::fits(area, r);
        let mut out: Vec<ElementId> = self.devices.iter().filter(|d| self.extent(d.id).is_some_and(|r| !inside(r))).map(|d| d.id).collect();
        self.sort_by_order(&mut out);
        let others = self
            .wires
            .iter()
            .map(|w| w.id)
            .chain(self.shapes.iter().map(|s| s.id))
            .chain(self.graphics.iter().map(|g| g.id))
            .chain(self.junctions.iter().map(|j| j.id))
            .chain(self.texts.iter().map(|t| t.id))
            .chain(self.loose_texts.iter().map(|t| t.id));
        let mut rest: Vec<ElementId> = others.filter(|id| self.extent(*id).is_some_and(|r| !inside(r))).collect();
        self.sort_by_order(&mut rest);
        out.extend(rest);
        out
    }

    /// Start and end of a wire or thin line.
    pub fn line_ends(&self, id: ElementId) -> Option<(P, P)> {
        match self.what(id) {
            What::Wire(i) => self.wires.get(*i).map(|w| (w.a, w.b)),
            What::Line(i) => self.shapes.get(*i).and_then(|s| s.ends),
            _ => None,
        }
    }

    /// All lines (wires and thin lines) with id and ends, in drawing order.
    pub fn lines(&self) -> Vec<(ElementId, P, P)> {
        let mut v: Vec<(ElementId, P, P)> = self.wires.iter().map(|w| (w.id, w.a, w.b)).collect();
        v.extend(self.shapes.iter().filter(|s| s.kind == ShapeKind::Line).filter_map(|s| s.ends.map(|(a, b)| (s.id, a, b))));
        v.sort_by_key(|l| (self.pos_of(l.0), l.0));
        v
    }

    /// Devices of a class.
    pub fn of_class(&self, class: Class) -> impl Iterator<Item = &Placement> {
        self.devices.iter().filter(move |d| d.class == class)
    }

    /// Field devices.
    pub fn field_devices(&self) -> impl Iterator<Item = &Placement> {
        self.devices.iter().filter(|d| d.class.is_field())
    }

    /// Terminal rows: height and x of the terminals (insertion points), top to bottom, each row left to right.
    pub fn terminal_rows(&self) -> Vec<(f64, Vec<f64>)> {
        let mut rows: Vec<(f64, Vec<f64>)> = Vec::new();
        for d in self.of_class(Class::Terminal) {
            match rows.iter_mut().find(|r| (r.0 - d.at[1]).abs() < 0.5) {
                Some(r) => r.1.push(d.at[0]),
                None => rows.push((d.at[1], vec![d.at[0]])),
            }
        }
        rows.sort_by(|a, b| b.0.total_cmp(&a.0));
        for r in rows.iter_mut() {
            r.1.sort_by(f64::total_cmp);
        }
        rows
    }

    /// Sheet kind from the content: lists make a list sheet (by rule); else at least two symbols without kind, more than
    /// those with one, make a principle diagram (a single one, a logo or a stamp, does not); else a wiring diagram.
    pub fn estimated_kind(&self) -> Known<SheetKind> {
        if !self.tables.is_empty() {
            return Known::rule(SheetKind::List);
        }
        let plain = self.devices.iter().chain(&self.locked_devices).filter(|d| d.family.is_empty()).count();
        let kinded = self.devices.len() + self.locked_devices.len() - plain;
        Known::estimated(if plain >= 2 && plain > kinded { SheetKind::Principle } else { SheetKind::Electrical })
    }

    /// Terminal line as estimated: the row with the most terminals (at least two), the lowest one on a tie.
    pub fn estimated_terminal_line(&self) -> Option<Known<f64>> {
        let rows = self.terminal_rows();
        rows.iter().filter(|r| r.1.len() >= 2).max_by(|a, b| a.1.len().cmp(&b.1.len()).then(b.0.total_cmp(&a.0))).map(|r| Known::estimated(r.0))
    }

    /// Bands below the terminal line as drawn: per terminal of the line the nearest cable (same x) and field device (same
    /// x, below the cable); per band the distance most terminals share. `None` when a band is missing or the device does
    /// not lie below the cable.
    pub fn estimated_bands(&self) -> Option<Known<SheetBands>> {
        let k = self.terminal_line?.value;
        let mut cab: Vec<f64> = Vec::new();
        let mut dev: Vec<f64> = Vec::new();
        for x in self.terminal_line_xs() {
            let below = |want: &dyn Fn(&Placement) -> bool| {
                self.devices.iter().filter(|d| want(d) && (d.at[0] - x).abs() < 0.5 && d.at[1] < k - 0.5 && d.at[1] > k - 400.0).map(|d| k - d.at[1]).fold(f64::MAX, f64::min)
            };
            let c = below(&|d| d.class == Class::Cable);
            // field device: a device (except protection) or a switching device as main symbol, or a box as representation
            let d =
                below(&|d| (d.role == Role::Main && matches!(d.class, Class::Field(_) | Class::Equipment | Class::Coil | Class::Switch)) || (d.role == Role::Linked && d.class == Class::Equipment));
            if c < f64::MAX {
                cab.push(c);
            }
            if d < f64::MAX && (c == f64::MAX || d > c) {
                dev.push(d);
            }
        }
        match (most_shared_value(&mut cab), most_shared_value(&mut dev)) {
            (Some(cable), Some(device)) if device > cable => Some(Known::estimated(SheetBands { cable, device })),
            _ => None,
        }
    }

    /// The x of the terminals on the terminal line, left to right; empty without a terminal line.
    pub fn terminal_line_xs(&self) -> Vec<f64> {
        let Some(k) = self.terminal_line else { return vec![] };
        self.terminal_rows().into_iter().find(|r| (r.0 - k.value).abs() < 0.5).map(|r| r.1).unwrap_or_default()
    }

    /// All pins with their device.
    pub fn pins(&self) -> impl Iterator<Item = (&Placement, &Pin)> {
        self.devices.iter().flat_map(|d| d.pins.iter().map(move |p| (d, p)))
    }

    /// The lists of the sheet (without work fields).
    pub fn lists(&self) -> impl Iterator<Item = (&Table, ListOf)> {
        self.tables.iter().filter_map(|t| match t.kind {
            TableKind::List(of) => Some((t, of)),
            TableKind::Work => None,
        })
    }

    /// The work fields (cabinet views) of the sheet.
    pub fn works(&self) -> impl Iterator<Item = &Table> {
        self.tables.iter().filter(|t| t.kind == TableKind::Work)
    }

    /// Is the element part of the form?
    pub fn is_form(&self, id: ElementId) -> bool {
        self.form.binary_search(&id).is_ok()
    }
}

/// The value most others lie on (within 0.5), the smallest on a tie.
fn most_shared_value(v: &mut [f64]) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    let mut best: Option<(f64, usize)> = None;
    for x in v.iter() {
        let n = v.iter().filter(|y| (*y - x).abs() < 0.5).count();
        if best.is_none_or(|b| n > b.1) {
            best = Some((*x, n));
        }
    }
    best.map(|b| b.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FieldKind;

    fn e(n: u32) -> ElementId {
        ElementId::from_u32(n)
    }

    fn dev(first: u32, class: Class, role: Role, at: P) -> Placement {
        Placement {
            id: e(first),
            members: (first..=first + 2).map(e).collect(),
            symbol: e(first + 1),
            symbol_name: String::new(),
            scale: 100,
            article: String::new(),
            class,
            role,
            family: Default::default(),
            at,
            bbox: None,
            frame: None,
            placement: None,
            master: None,
            pins: vec![],
            texts: vec![],
        }
    }

    #[test]
    fn terminal_rows_and_queries() {
        let motor = Class::Field(FieldKind::Motor);
        let mut s = Sheet {
            devices: vec![
                dev(0, Class::Terminal, Role::Main, [120.0, 434.0]),
                dev(3, Class::Terminal, Role::Part, [100.0, 434.0]),
                dev(6, Class::Terminal, Role::Part, [400.0, 830.0]),
                dev(9, motor, Role::Main, [100.0, 274.0]),
            ],
            ..Default::default()
        };
        s.devices[0].texts.push(DevText { id: e(1), field: Field::Tag, text: " -X1\n".into(), size: 12.0, bold: false, font: String::new(), placement: None, align: None, at: None });
        assert_eq!(s.terminal_rows(), vec![(830.0, vec![400.0]), (434.0, vec![100.0, 120.0])]);
        assert_eq!(s.device_of(e(4)).map(|d| d.id), Some(e(3)));
        assert_eq!(s.devices[1].last(), e(5));
        assert_eq!(s.devices[0].tag(), "-X1");
        assert_eq!(s.field_devices().count(), 1);
        assert!(s.devices[1].role.is_part() && !s.devices[0].role.is_part());
        let w = Wire { id: e(20), a: [100.0, 434.0], b: [100.0, 274.0], width: 1.0 };
        assert!(w.vertical() && !w.horizontal() && w.ends_at([100.0, 274.0]));
        assert!(Class::Break.is_reference() && Class::PlcChannel.is_reference() && !Class::Equipment.is_reference());
    }

    #[test]
    fn symbols_without_kind_make_a_principle_diagram_when_they_are_more() {
        let plain = |first: u32| dev(first, Class::Other, Role::Other, [0.0, 0.0]);
        let kinded = |first: u32| Placement { family: Family::new("Ger_M"), ..dev(first, Class::Field(FieldKind::Motor), Role::Main, [0.0, 0.0]) };
        let kind = |devices: Vec<Placement>| Sheet { devices, ..Default::default() }.estimated_kind();
        assert_eq!(kind(vec![plain(0), plain(3)]), Known::estimated(SheetKind::Principle));
        assert_eq!(kind(vec![plain(0)]), Known::estimated(SheetKind::Electrical), "a single one is a logo");
        assert_eq!(kind(vec![plain(0), plain(3), kinded(6), kinded(9)]), Known::estimated(SheetKind::Electrical), "not more than devices");
        assert_eq!(kind(vec![]), Known::estimated(SheetKind::Electrical));
    }

    #[test]
    fn wires_overlap_only_on_a_common_stretch() {
        let w = |a: P, b: P| Wire { id: e(0), a, b, width: 1.0 };
        let rail = w([0.0, 4.0], [200.0, 4.0]);
        assert_eq!(rail.overlap(&w([120.0, 4.0], [170.0, 4.0])), 50.0, "inside");
        assert_eq!(w([170.0, 4.0], [120.0, 4.0]).overlap(&rail), 50.0, "either way round");
        assert_eq!(rail.overlap(&w([180.0, 4.0], [250.0, 4.0])), 20.0, "sticking out");
        assert_eq!(rail.overlap(&w([200.0, 4.0], [250.0, 4.0])), 0.0, "end to end");
        assert_eq!(rail.overlap(&w([100.0, 4.0], [100.0, 104.0])), 0.0, "a T");
        assert_eq!(rail.overlap(&w([0.0, 14.0], [200.0, 14.0])), 0.0, "parallel");
        assert!((w([0.0, 0.0], [10.0, 10.0]).overlap(&w([5.0, 5.0], [20.0, 20.0])) - 50f64.sqrt()).abs() < 1e-9, "slanted");
        assert_eq!(rail.overlap(&w([50.0, 4.0], [50.0, 4.0])), 0.0, "a wire without length");
    }

    fn text(id: u32, field: Field, device: i64) -> DevText {
        DevText { id: e(id), field, text: String::new(), size: 10.0, bold: false, font: String::new(), placement: Some(PlacementId::from_i64(device)), align: None, at: None }
    }

    #[test]
    fn locked_groups_and_parts_of_a_device() {
        let d = PlacementId::from_i64;
        let mut card = dev(0, Class::PlcModule, Role::Main, [100.0, 500.0]);
        card.placement = Some(d(7));
        card.texts = vec![text(2, Field::Text(4), 7), text(1, Field::Tag, 7), text(2, Field::Pin, 7)];
        let mut row = dev(10, Class::PlcModule, Role::LinkedPart, [140.0, 480.0]);
        row.placement = Some(d(8));
        let s = Sheet { devices: vec![card], locked_devices: vec![row], loose_texts: vec![text(20, Field::Desc, 7), text(21, Field::Pin, 7)], ..Default::default() };
        // locked group: no device, but readable as a group
        assert!(s.device_of(e(11)).is_none() && s.placement(d(8)).is_none());
        assert_eq!(s.group_of(e(11)).and_then(|x| x.placement), Some(d(8)));
        assert_eq!(s.group_by_placement(d(8)).map(|x| x.id), Some(e(10)));
        assert_eq!(s.placement_of([e(5), e(1)]), Some(d(7)));
        let (f, pins) = s.parts_of(d(7));
        assert_eq!((f.get(&Field::Tag), f.get(&Field::Text(4)), f.get(&Field::Desc)), (Some(&e(1)), Some(&e(2)), Some(&e(20))));
        assert_eq!(pins, vec![e(2), e(21)]);
        assert!(!s.has(e(0)), "ein von Hand gebautes Blatt hat keine Zuordnung je Element");
    }

    #[test]
    fn ids_are_not_places_in_the_drawing_order() {
        let mut s = Sheet::default();
        s.set_order(vec![e(5), e(2), e(9)]);
        s.what = vec![What::Other, What::Junction(0), What::Other];
        assert_eq!((s.pos_of(e(2)), s.at_pos(2), s.pos_of(e(1))), (Some(1), Some(e(9)), None));
        assert!(matches!(s.what(e(2)), What::Junction(0)) && s.has(e(9)) && !s.has(e(1)));
        let mut ids = vec![e(9), e(5), e(2)];
        s.sort_by_order(&mut ids);
        assert_eq!(ids, vec![e(5), e(2), e(9)]);
    }

    #[test]
    fn the_tag_text_of_a_housing_stands_for_its_placement() {
        let tag = |id: u32, field: Field, placement: Option<i64>| DevText {
            id: e(id),
            field,
            text: String::new(),
            size: 0.0,
            bold: false,
            font: String::new(),
            placement: placement.map(PlacementId::from_i64),
            align: None,
            at: None,
        };
        let mut device = dev(0, Class::Terminal, Role::Main, [0.0, 0.0]);
        device.placement = Some(PlacementId::from_i64(1));
        let s = Sheet { devices: vec![device], loose_texts: vec![tag(10, Field::Tag, Some(7)), tag(11, Field::Type, Some(7)), tag(12, Field::Tag, None)], ..Default::default() };
        // the part of a device and the tag text of a housing name their placement; other texts and loose ones do not
        assert_eq!(s.tagged_placement_of(e(1)), Some(PlacementId::from_i64(1)));
        assert_eq!(s.tagged_placement_of(e(10)), Some(PlacementId::from_i64(7)));
        assert_eq!((s.tagged_placement_of(e(11)), s.tagged_placement_of(e(12))), (None, None));
        assert_eq!(s.element_of(PlacementId::from_i64(1)), Some(e(0)));
        assert_eq!(s.element_of(PlacementId::from_i64(7)), Some(e(10)));
        assert_eq!(s.element_of(PlacementId::from_i64(8)), None);
    }
}
