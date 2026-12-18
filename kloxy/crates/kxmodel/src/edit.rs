//! Operations on the model: the one way to change a schematic.
//!
//! An [`Edit`] says what to change in domain terms, addressed by sheet id and element id, never by position or by an
//! object kind of a file format. A [`Store`] applies it and keeps up what follows from it (junctions of a new wire, the
//! tag record of a device, the pin names a list reads). The EWF session is one store, the kloxy format another; both
//! take the same operations, so the same sequence gives the same model in both.
//!
//! Rules (nothing beside the sheet, no nets joined by moving …) are not checked here: the layer above checks the whole
//! step after it ran and rolls it back.

use crate::{Align, CableAttrs, CableId, Core, ElementId, Field, Sheet, SheetId, TagId, P};

/// Colour as red, green, blue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Rgb(pub u8, pub u8, pub u8);

/// How a line, a wire or the outline of a shape is drawn.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Stroke {
    /// width in pt; 0 draws the thinnest line the output can
    pub width: f64,
    pub color: Rgb,
    /// lengths of dash and gap in pt, alternating; empty draws a solid line
    pub dash: Vec<f64>,
}

impl Stroke {
    /// Is this the stroke of a wire? At least 1 pt and not the short dash of a mechanical link; thinner or short-dashed
    /// strokes are drawn lines.
    pub fn reads_as_wire(&self) -> bool {
        self.width >= 0.99 && self.dash != [5.0, 3.0]
    }
}

/// Refusal of a look that would turn a wire into a drawn line or back (which would join or cut nets unseen).
pub fn wire_kind_change() -> EditError {
    EditError::Refused("Dieses Aussehen würde aus einer Leitung eine Linie machen oder umgekehrt; Leitungen sind mindestens 1 pt dick und nicht kurz gestrichelt.".into())
}

/// Refusal of a wire drawn with the stroke of a drawn line.
pub fn thin_wire() -> EditError {
    EditError::Refused("Eine Leitung ist mindestens 1 pt breit und nicht kurz gestrichelt (5_3); dünner wäre sie nur eine Linie.".into())
}

/// Refusal of a drawn line with the stroke of a wire.
pub fn thick_line() -> EditError {
    EditError::Refused("Eine Linie ab 1 pt Breite ist eine Leitung. Für eine Zeichenlinie eine dünnere Breite wählen.".into())
}

impl Default for Stroke {
    /// A solid black line of 1 pt, the width of a wire.
    fn default() -> Stroke {
        Stroke { width: 1.0, color: Rgb::default(), dash: Vec::new() }
    }
}

/// What the wires attached to moved elements do.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Wires {
    /// they follow: laid again from their fixed end to the new place (the store's [`Router`] finds the way), on the grid
    /// of the sheet, with junction dots where one ends on another wire
    Follow,
    /// they follow like [`Wires::Follow`], routed on `grid` (the grid the user works in), with junction dots only if `dots`
    FollowOn { grid: f64, dots: bool },
    /// they stay where they are and tear off
    Stay,
}

/// How a symbol is drawn and what it brings (pins, text fields, kind), in the format it was made in. The project keeps
/// the definitions of the symbols it uses, so it reads without the libraries.
#[derive(Clone, Debug, PartialEq)]
pub enum SymbolBody {
    /// a symbol file of EWF (`.ews`), as EWF copies it into the sheet
    Ewf(Vec<u8>),
    /// the definition of kloxy
    Own(std::sync::Arc<crate::symbol::SymbolDefinition>),
}

impl SymbolBody {
    /// The EWF file of the body; `None` for a body of another format.
    pub fn ewf(&self) -> Option<&[u8]> {
        match self {
            SymbolBody::Ewf(bytes) => Some(bytes),
            SymbolBody::Own(_) => None,
        }
    }
}

/// The definition of a symbol: its name, the library it comes from (none for a symbol the project made itself, a PLC
/// card or a typical part) and its body.
#[derive(Clone, Debug, PartialEq)]
pub struct SymbolDef {
    pub name: String,
    pub library: Option<String>,
    pub body: SymbolBody,
}

/// The symbol of a device to place.
#[derive(Clone, Debug, PartialEq)]
pub enum Symbol {
    /// by its name in the libraries the store knows (`ETR016`); the first library that has it
    Named(String),
    /// a definition the caller brings along
    Defined(std::sync::Arc<SymbolDef>),
}

impl Symbol {
    pub fn name(&self) -> &str {
        match self {
            Symbol::Named(n) => n,
            Symbol::Defined(d) => &d.name,
        }
    }
}

/// What the area of a figure is filled with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Fill {
    /// not filled: what lies below shows through
    #[default]
    None,
    /// the colour of the paper: covers what lies below
    Paper,
    Color(Rgb),
}

/// A drawn figure without electrical meaning. `a` and `b` are opposite corners of its box.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Figure {
    Rect {
        a: P,
        b: P,
    },
    /// rectangle with round corners
    RoundRect {
        a: P,
        b: P,
    },
    /// ellipse in the box
    Oval {
        a: P,
        b: P,
    },
    /// quarter circle from `from` to `to`, its centre at the corner below or above `from` on the height of `to`
    Arc {
        from: P,
        to: P,
    },
    /// corners in order
    Polygon(Vec<P>),
    /// a line with an arrow head at `to`
    Arrow {
        from: P,
        to: P,
    },
}

/// One property of the look of elements. Lines, wires and figures take the line and fill properties, texts the text
/// properties; an element without the property is left as it is.
#[derive(Clone, Debug, PartialEq)]
pub enum Look {
    /// line width in pt
    LineWidth(f64),
    LineColor(Rgb),
    /// dash and gap lengths in pt, alternating; empty for solid
    Dash(Vec<f64>),
    Fill(Fill),
    /// the colour of the fill alone, whether the area is filled or not
    FillColor(Rgb),
    /// fills the area with the colour the element already has
    FillOwnColor,
    /// text height in pt
    TextSize(f64),
    TextColor(Rgb),
    Font(String),
    Bold(bool),
    Italic(bool),
    Align(Align),
}

/// How a text is drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct TextLook {
    /// height in pt
    pub size: f64,
    pub font: String,
    pub bold: bool,
    pub italic: bool,
    pub color: Rgb,
    pub align: Option<Align>,
    /// degrees counter-clockwise
    pub turn: f64,
    /// line spacing, 1 for single
    pub line: f64,
    /// character spacing as a fraction of the size
    pub spacing: f64,
}

/// How an element is drawn, in the terms of the operations: the stroke and fill of a wire, a line or a figure, the
/// figure itself, the look of a text. A store answers what it knows; an element has only what fits it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appearance {
    pub stroke: Option<Stroke>,
    pub fill: Fill,
    pub figure: Option<Figure>,
    pub text: Option<TextLook>,
    /// the box it covers on the sheet, x0, y0, x1, y1
    pub outline: Option<crate::Rect>,
    /// the box the text is set in, where the format keeps one: it may lie beside the point of a pin, so it is not always
    /// the outline
    pub text_box: Option<crate::Rect>,
}

/// Turning and mirroring: devices about their insertion point, other drawn elements about the middle of their common
/// box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Turn {
    /// a quarter turn counter-clockwise
    Left,
    Half,
    /// a quarter turn clockwise
    Right,
    /// left and right swapped
    MirrorX,
    /// top and bottom swapped
    MirrorY,
}

impl Turn {
    /// The turns that stand a symbol `quarters` quarter turns to the left after mirroring it, if `mirror`.
    pub fn pose(quarters: u8, mirror: bool) -> Vec<Turn> {
        let mut v = Vec::new();
        if mirror {
            v.push(Turn::MirrorX);
        }
        v.extend(std::iter::repeat_n(Turn::Left, usize::from(quarters % 4)));
        v
    }
}

/// How a placed device meets the wires its pins lie on.
#[derive(Clone, Debug, PartialEq)]
pub enum Splice {
    /// it sits in them: each wire is cut between its pins, except the wires in `keep`
    Cut { keep: Vec<ElementId> },
    /// it lies on top, no wire is cut
    Lay,
}

impl Default for Splice {
    fn default() -> Splice {
        Splice::Cut { keep: Vec::new() }
    }
}

/// One change of the schematic.
#[derive(Clone, Debug, PartialEq)]
pub enum Edit {
    /// A wire (a conductor) from `from` to `to`. Where it ends on another wire or crosses a pin a junction is set.
    /// `stroke`: `None` draws it like the wires of the project.
    AddWire { sheet: SheetId, from: P, to: P, stroke: Option<Stroke> },
    /// Several wire pieces, drawn in order (a run with corners, the wires of a feeder). With `junctions` the dots are
    /// set once for all pieces after the last; without, the caller sets them itself or wants none.
    AddWires { sheet: SheetId, pieces: Vec<(P, P)>, stroke: Option<Stroke>, junctions: bool },
    /// Wire pieces drawn like the wire `like`: every trait of its line, also those a [`Stroke`] does not carry (a
    /// continuation of a wire).
    AddWiresLike { sheet: SheetId, pieces: Vec<(P, P)>, like: ElementId, junctions: bool },
    /// Changes wires and lines as `plan` says: lines changed, removed and added in the style of their model, dots moved.
    /// With `junctions` dots where a new piece ends on another wire. Pieces that became zero-length or a straight plain
    /// bend are tidied.
    Rewire { sheet: SheetId, plan: crate::follow::WireEdit, junctions: bool },
    /// Splits the wire or line `wire` at `at` (on it, not at an end), a bend to grab: the second piece is new.
    SplitWire { sheet: SheetId, wire: ElementId, at: P },
    /// A line that is only drawing, not a conductor (a frame, a separator).
    AddLine { sheet: SheetId, from: P, to: P, stroke: Stroke },
    /// A junction dot on a wire.
    AddJunction { sheet: SheetId, at: P },
    /// A free text, `at` its lower left corner; lines split at `\n`.
    AddText { sheet: SheetId, at: P, text: String, size: f64 },
    /// A device of symbol `symbol`, its insertion point at `at`. Without `tag` it gets the next free one. It is turned by
    /// `turn` about its insertion point, then meets the wires as `splice` says.
    Place { sheet: SheetId, symbol: Symbol, at: P, tag: Option<String>, turn: Vec<Turn>, splice: Splice },
    /// Moves elements by `by`; a device moves as a whole when one of its parts is named.
    Move { sheet: SheetId, ids: Vec<ElementId>, by: P, wires: Wires },
    /// Moves exactly the named elements: a text or a pin name of a device alone, the device staying. A device moves
    /// only when all its parts are named.
    MoveParts { sheet: SheetId, ids: Vec<ElementId>, by: P, wires: Wires },
    /// A drawn figure.
    AddShape { sheet: SheetId, figure: Figure, stroke: Stroke, fill: Fill },
    /// Turns or mirrors elements (see [`Turn`]); wires on the pins of a turned device follow.
    Turn { sheet: SheetId, ids: Vec<ElementId>, turn: Turn },
    /// Changes one property of the look of elements.
    Restyle { sheet: SheetId, ids: Vec<ElementId>, look: Look },
    /// The frame of a rectangle, rounded rectangle, oval or quarter arc, or the box of a free text, gets the width and
    /// height `size` (at least 1 pt each); its lower left corner stays.
    Resize { sheet: SheetId, id: ElementId, size: [f64; 2] },
    /// Brings elements to the front or sends them to the back of the drawing order; a device goes as a whole.
    Order { sheet: SheetId, ids: Vec<ElementId>, front: bool },
    /// Deletes elements; a device goes as a whole when one of its parts is named.
    Delete { sheet: SheetId, ids: Vec<ElementId> },
    /// The tag of the device `device` (any of its parts); the store keeps the tag record and the contacts of a coil.
    SetTag { sheet: SheetId, device: ElementId, tag: String },
    /// Renames the device that `device` (any of its parts) shows: the device keeps its identity, every view of it on
    /// every sheet shows the new tag. A tag another device has is refused; a break may carry the tag of its source.
    RenameDevice { sheet: SheetId, device: ElementId, tag: String },
    /// Replaces the device `device` (any of its parts) by a device of `symbol` of the same group at the same place: its
    /// tag (for a symbol of the same kind), article, pin names and the texts of its fields stay, and wires stay joined
    /// where the new pins lie on them. A device with part symbols or contacts is refused.
    Swap { sheet: SheetId, device: ElementId, symbol: Symbol },
    /// Draws the device `device` (any of its parts) with `symbol` where it stands: placement, tag, strip, number, article,
    /// the texts of its fields, the pin names and the wires stay, only the drawing changes. The symbol must be of the same
    /// kind (family), have its pins where the device has them and no contact mirror, and the device none; otherwise the
    /// operation is refused and the sheet stays as it was. Unlike [`Edit::Swap`] it also takes a device with part symbols.
    Redraw { sheet: SheetId, device: ElementId, symbol: Symbol },
    /// Draws the device `device` (any of its parts) at `percent` of the size of its symbol (a step of
    /// [`crate::scale::STEPS`]) about its insertion point: the drawing, the frame and the places of the texts scale, the
    /// letters keep their size, and the wires on its pins follow them. Tag, article, texts and pin names stay. A step the
    /// symbol does not offer (its pins would leave the grid) or a device with contacts of a mirror is refused.
    Scale { sheet: SheetId, device: ElementId, percent: u32 },
    /// Makes the symbol `view` (any of its parts) a view of the device or cable `to`: a further terminal joins the
    /// device's strip, a contact goes to it and its contact mirror, a core to its cable, another part symbol shows its
    /// tag. A cable symbol shows only a cable, every other symbol only a device.
    Link { sheet: SheetId, view: ElementId, to: TagId },
    /// Splits a terminal strip: the further terminal `terminal` (a part symbol of a strip) and the terminals `rest` of the
    /// same strip, all on this sheet, become a strip of their own named `tag`; `terminal` is its main symbol and the
    /// others belong to it. The numbers of the terminals stay.
    SplitStrip { sheet: SheetId, terminal: ElementId, rest: Vec<ElementId>, tag: String },
    /// The article (type) of a device.
    SetArticle { sheet: SheetId, device: ElementId, article: String },
    /// The name of a pin (`1`, `13`, `L1`), as lists and cross references read it.
    SetPinName { sheet: SheetId, pin: ElementId, name: String },
    /// Another text field of a device (designation, function …). Tag and article have their own operation.
    SetDeviceText { sheet: SheetId, device: ElementId, field: Field, text: String },
    /// The text of a free text.
    SetFreeText { sheet: SheetId, text: ElementId, to: String },
    /// The text of any text element, whatever it belongs to (a second text of a device field, a text outside a group).
    SetText { sheet: SheetId, text: ElementId, to: String },
    /// The numbered free text `number` (1 to 9) the project keeps for the device that `device` (any of its parts) is part
    /// of, as lists read it; the text field of that number on the symbol shows it too.
    SetNumberedText { sheet: SheetId, device: ElementId, number: u8, text: String },
    /// Locks (`on`) or unlocks elements for the user: a locked element is neither moved, changed nor deleted until it
    /// is free again. A device locks as a whole when one of its parts is named; the form is locked by its nature and
    /// stays as it is.
    SetLock { sheet: SheetId, ids: Vec<ElementId>, on: bool },
    /// The cable core that carries the conductor `conductor` (any of its pieces); `None` takes it off. EWF draws a core
    /// as a core symbol on the conductor and refuses this.
    SetCore { sheet: SheetId, conductor: ElementId, core: Option<crate::CoreRef> },
    /// The colour of the conductor `conductor` (any of its pieces) as a person chose it; `None` takes the choice off, and
    /// the potential gives the colour again. EWF has no place for it and refuses this.
    SetConductorColor { sheet: SheetId, conductor: ElementId, color: Option<crate::CoreColor> },
    /// Links the PLC box `view` (any of its parts) with the channel row `row`, which may lie on another sheet: the box
    /// takes the tag of the row's card, its address, texts and terminals, each shows where the other is. Earlier partners
    /// of both are released. With `None` the box or channel row `view` is released from its partner (a box loses what it
    /// took from the channel, a row keeps its own).
    LinkChannel { sheet: SheetId, view: ElementId, row: Option<crate::PlacementId> },
    /// The symbol `row`, just placed, becomes channel `index` of the card `card`: it shows `address` and the terminal
    /// names `pins`. The order of the channels of a card is the order of their `index`.
    SeatChannel { sheet: SheetId, row: ElementId, card: crate::PlacementId, index: u16, address: String, pins: Vec<String> },
    /// Makes the principle symbol `view` (a symbol without a kind that draws pipe connections) a part symbol of the
    /// device of the main symbol `master`: it shares the tag, shows the location of the main symbol, its article and the
    /// numbered texts 1 to 3 of the device. A symbol that is a part of a device already moves to the new one.
    LinkPrinciple { sheet: SheetId, view: ElementId, master: crate::PlacementId },
    /// Takes the link of a principle symbol away again: it keeps its kind but has no device, no main symbol and no
    /// texts of the device; its fields are empty.
    UnlinkPrinciple { sheet: SheetId, view: ElementId },
    /// Adds text fields to the symbol `view` (any of its parts): each shows what that field of the symbol shows (the
    /// tag, the location of the main symbol with a slash, the article, a numbered text) and stands with its lower left
    /// corner at `at`. A field the symbol has already is left as it is.
    AddFields { sheet: SheetId, view: ElementId, fields: Vec<NewField> },
    /// What the data field `field` of the form shows on this sheet (a value of the field catalog, a fact of the book,
    /// or a field the person fills in). Its text follows when the fields are filled next.
    FieldKey { sheet: SheetId, field: ElementId, key: crate::form::FieldKey },
    /// Puts a data field showing `key` into the box `rect` (x0, y0, x1, y1) in text size `size`. On a form being edited
    /// it is free like the other parts; on a sheet it belongs to the form.
    AddFormField { sheet: SheetId, key: crate::form::FieldKey, rect: [f64; 4], size: f64 },
    /// Lays out `count` paths numbered from `first` (0 or 1) over the width of the frame: the path grid of the sheet,
    /// and the strip that shows it where there is one (found by its `Pge_path` fields and the numbers of the old paths):
    /// its dividers, fields and numbers are drawn anew in the look of the old ones. 1 to 40 paths.
    SetPathGrid { sheet: SheetId, first: i64, count: i64 },
}

/// A text field to add to a symbol: which one (tag, location, article or numbered text 1 to 3), where and how big.
#[derive(Clone, Debug, PartialEq)]
pub struct NewField {
    pub field: Field,
    pub at: P,
    pub size: f64,
}

impl Edit {
    /// The sheet the operation changes.
    pub fn sheet(&self) -> SheetId {
        match self {
            Edit::AddWire { sheet, .. }
            | Edit::AddWires { sheet, .. }
            | Edit::AddWiresLike { sheet, .. }
            | Edit::AddLine { sheet, .. }
            | Edit::AddJunction { sheet, .. }
            | Edit::AddText { sheet, .. }
            | Edit::Rewire { sheet, .. }
            | Edit::SplitWire { sheet, .. }
            | Edit::Place { sheet, .. }
            | Edit::Swap { sheet, .. }
            | Edit::Redraw { sheet, .. }
            | Edit::Scale { sheet, .. }
            | Edit::Move { sheet, .. }
            | Edit::MoveParts { sheet, .. }
            | Edit::AddShape { sheet, .. }
            | Edit::Turn { sheet, .. }
            | Edit::Restyle { sheet, .. }
            | Edit::Resize { sheet, .. }
            | Edit::Order { sheet, .. }
            | Edit::Delete { sheet, .. }
            | Edit::SetTag { sheet, .. }
            | Edit::RenameDevice { sheet, .. }
            | Edit::Link { sheet, .. }
            | Edit::SplitStrip { sheet, .. }
            | Edit::SetArticle { sheet, .. }
            | Edit::SetPinName { sheet, .. }
            | Edit::SetDeviceText { sheet, .. }
            | Edit::SetFreeText { sheet, .. }
            | Edit::SetText { sheet, .. }
            | Edit::SetNumberedText { sheet, .. }
            | Edit::LinkPrinciple { sheet, .. }
            | Edit::UnlinkPrinciple { sheet, .. }
            | Edit::AddFields { sheet, .. }
            | Edit::SetLock { sheet, .. }
            | Edit::SetCore { sheet, .. }
            | Edit::SetConductorColor { sheet, .. }
            | Edit::LinkChannel { sheet, .. }
            | Edit::SeatChannel { sheet, .. }
            | Edit::FieldKey { sheet, .. }
            | Edit::AddFormField { sheet, .. }
            | Edit::SetPathGrid { sheet, .. } => *sheet,
        }
    }
}

/// What an operation made new, in drawing order: the new device with its parts, the pieces of a new wire with their
/// junctions, a new text. Empty when it only changed or deleted.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    pub new: Vec<ElementId>,
}

/// Why an operation could not run. The text is German, for user and AI.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditError {
    /// the sheet is not in the project or not loaded
    NoSheet(SheetId),
    /// an element is not on the sheet (deleted, or on another sheet)
    NoElement(ElementId),
    /// the element is there but the operation does not fit it (a pin name for a wire, a tag for a free text)
    WrongElement(ElementId, &'static str),
    /// the libraries know no symbol of that name
    NoSymbol(String),
    /// anything else the store cannot do
    Refused(String),
}

impl std::fmt::Display for EditError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EditError::NoSheet(s) => write!(f, "Das Blatt {s} gibt es nicht oder es ist nicht geladen."),
            EditError::NoElement(e) => write!(f, "Das Element {e} gibt es auf dem Blatt nicht (gelöscht oder auf einem anderen Blatt)."),
            EditError::WrongElement(e, what) => write!(f, "Das Element {e} ist {what}."),
            EditError::NoSymbol(s) => write!(f, "Das Symbol «{s}» gibt es in den Bibliotheken nicht."),
            EditError::Refused(t) => f.write_str(t),
        }
    }
}

impl std::error::Error for EditError {}

/// The German sentence, for callers that report errors as text.
impl From<EditError> for String {
    fn from(e: EditError) -> String {
        e.to_string()
    }
}

/// The way of a wire that follows a move, from its fixed end `a` to the new place `c` of its moved end; `axis`: the wire
/// was axis-parallel and should stay so.
pub type FollowFn<'a> = Box<dyn Fn(P, P, bool) -> Vec<P> + 'a>;

/// Finds the ways of the wires that follow a move. The store has one plugged in from above (the domain layer knows the
/// nets to keep clear of); without one the wires take the plain L-shape.
pub trait Router: Send + Sync {
    /// Ways for the wires that follow when `moved` moves by `by` on `sheet` (the model before the move).
    fn follow<'a>(&'a self, sheet: &Sheet, moved: &[ElementId], by: P, grid: f64) -> FollowFn<'a>;
}

/// A place the schematic lives in, changed only through operations.
pub trait Store {
    /// Stores with a placement transaction run the callback once on that transaction.
    /// None means no transaction support and leaves the caller to use ordinary edits.
    fn batch_placements(&mut self, _sheet: SheetId, _draw: &mut dyn FnMut(&mut dyn Store)) -> Option<Result<(), EditError>> {
        None
    }

    /// Applies `edit` and keeps up what follows from it.
    fn apply(&mut self, edit: &Edit) -> Result<Applied, EditError>;
    /// The model of a sheet as it is now.
    fn sheet(&self, sheet: SheetId) -> Option<std::sync::Arc<Sheet>>;
}

/// A store that tells how its elements are drawn, in the terms of the operations.
pub trait Looks {
    /// The look of every element of `sheet` that has one, by id (see [`Appearance`]); empty for a sheet that is not loaded.
    fn appearances(&self, sheet: SheetId) -> std::collections::HashMap<ElementId, Appearance>;
}

/// A form: the frame, title block and data fields a new sheet gets, in the format it was made in.
#[derive(Clone, Debug, PartialEq)]
pub struct FormDef {
    pub name: String,
    pub body: SymbolBody,
}

/// What the head of a sheet says about it, as the book lists it and its form shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeadData {
    pub title: String,
    /// plant (`=`) and place (`+`) without their sign
    pub plant: String,
    pub place: String,
    /// revision index; empty is written as `-`, the index before the first revision
    pub index: String,
    /// day the sheet was made, `yyyy-mm-dd`; empty: not known, setting it leaves the day as it is
    pub created: String,
}

/// A change of the book of a project: sheets come and go, their heads change. The data fields of every form follow
/// ([`crate::form::field_text`]).
#[derive(Clone, Debug, PartialEq)]
pub enum SheetEdit {
    /// A new sheet `number` on `form`, named `title`; it gets plant and place of the sheet before it.
    Add { number: i64, title: String, form: std::sync::Arc<FormDef> },
    /// Deletes a sheet with the devices on it; references to them from other sheets are cleared.
    Delete { sheet: SheetId },
    /// Sets the head data of a sheet.
    SetHead { sheet: SheetId, head: HeadData },
    /// Sets plant and/or place (`None` keeps the value, an empty one removes it) of `sheets`; the devices that have a
    /// placement on them take the same plant and place.
    SetPlace { sheets: Vec<SheetId>, plant: Option<String>, place: Option<String> },
    /// Copies a sheet with its devices as new sheet `number` named `title`. `swaps` replace whole words in every text of
    /// the copy and in the numbered texts of its devices ([`crate::words::swap_words`]); a tag that starts with the
    /// number of the sheet takes the new one, and so does one that starts with the number of a sheet in `along` (old →
    /// new, the sheets copied together with this one). The devices are placed anew: a tag of a device already in the
    /// project is that device, links go only to devices copied along.
    Copy { sheet: SheetId, number: i64, title: String, swaps: Vec<(String, String)>, along: Vec<(i64, i64)> },
    /// Gives a sheet another number: the path texts, locations and cross references that show the number follow. A number
    /// that is taken or out of range is refused.
    Renumber { sheet: SheetId, number: i64 },
    /// Draws a sheet on another form: the frame, title block and fields of `form` take the place of the old ones, paper and
    /// path grid come from it, the drawing stays where it is. Devices take the path they now lie in, and what shows
    /// their place follows.
    SetForm { sheet: SheetId, form: std::sync::Arc<FormDef> },
    /// Pairs all break points of the project again ([`crate::breaks::pair`]) and writes on each the location of its
    /// counterpart on the other sheet.
    LinkBreaks,
}

/// A change of the register of a project that no sheet has to hold: cables, drawn or not.
#[derive(Clone, Debug, PartialEq)]
pub enum RegisterEdit {
    /// A new cable `tag` in `plant` and `place` with the data `attrs`, not drawn yet. A tag another device or cable has
    /// there is refused.
    AddCable { tag: String, plant: String, place: String, attrs: CableAttrs },
    /// The data of a cable and of its single cores become `attrs` and `cores`.
    SetCable { cable: CableId, attrs: CableAttrs, cores: Vec<Core> },
    /// The tag of a cable; every view of it shows the new one. A tag another device or cable has is refused.
    RenameCable { cable: CableId, tag: String },
    /// Deletes a cable with its views on every sheet (cable symbol and cores); the wires stay.
    DeleteCable { cable: CableId },
}

/// A sheet of the book.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SheetInfo {
    pub number: i64,
    pub title: String,
}

/// The book of a project: its sheets in order, changed only through [`SheetEdit`].
pub trait Book {
    /// The sheets in the order of the book.
    fn sheets(&self) -> Vec<SheetInfo>;
    /// The id of sheet `number`, read first when it was not read yet.
    fn open_sheet(&mut self, number: i64) -> Option<SheetId>;
    /// The id of sheet `number` when the book has it, without reading anything.
    fn sheet_of(&self, number: i64) -> Option<SheetId>;
    /// Is sheet `number` a principle diagram (the choice of the person counts first, then the title, then the drawing)?
    fn is_principle(&self, number: i64) -> bool;
    /// The tag of placement `sym` as sheet `page` shows it, one line (`-K1`), or `Sym 12` when it has none.
    fn tag_of(&self, sym: crate::PlacementId, page: i64) -> String;
    /// The head data of a sheet.
    fn head(&self, sheet: SheetId) -> Option<HeadData>;
    /// What a new sheet takes to be drawn on the form of `sheet` (frame, title block, data fields); [`Book::form`] is the
    /// same form as the layout the lists are placed on.
    fn form_definition(&mut self, sheet: SheetId) -> Option<std::sync::Arc<FormDef>>;
    /// The form the sheet is drawn on, with the list areas the project keeps for it.
    fn form(&self, sheet: SheetId) -> Option<crate::form::layout::Form>;
    /// The break points of the project on its sheets.
    fn break_points(&self) -> Vec<crate::breaks::BreakPoint>;
    /// Applies `edit`; gives the new sheet of [`SheetEdit::Add`].
    fn apply_sheet(&mut self, edit: &SheetEdit) -> Result<Option<SheetId>, EditError>;
    /// Applies `edit`; gives the new cable of [`RegisterEdit::AddCable`].
    fn apply_register(&mut self, edit: &RegisterEdit) -> Result<Option<CableId>, EditError>;
    /// The devices of the project with all their placements.
    fn devices(&self) -> std::sync::Arc<crate::Devices>;
    /// The cabinet views of the project and the dimensions of its device types; the sheets that carry a view are read
    /// first when they were not read yet.
    fn cabinets(&mut self) -> crate::Cabinets;
    /// Applies `edit` on the cabinet views.
    fn apply_cabinet(&mut self, edit: &crate::CabinetEdit) -> Result<(), EditError>;
}

/// A whole schematic: its book of sheets and the store that changes them.
pub trait Schematic: Store + Book {}

impl<T: Store + Book + ?Sized> Schematic for T {}

/// A store that keeps undo steps: a mark of its state, and what changed since a mark.
pub trait History {
    type Mark;
    type Step: Undo<Self>;
    fn mark(&self) -> Self::Mark;
    /// What changed from `mark` to now.
    fn since(&self, mark: &Self::Mark) -> Self::Step;
    /// Are the two marks the same state? A sheet that was only read in between does not count as a change.
    fn same_state(a: &Self::Mark, b: &Self::Mark) -> bool;
    /// All the way back to `mark`, also what counts as unsaved: afterwards nothing is to save that was not at the mark.
    fn rewind(&mut self, mark: Self::Mark);
    /// What happened since `mark` as operations of the model: sheets new, gone or renamed, the operations per sheet.
    fn changes_since(&self, mark: &Self::Mark) -> Vec<crate::op::Change>;
    /// The sheets (number, title) at `mark`.
    fn sheets_at(mark: &Self::Mark) -> Vec<(i64, String)>;
    /// The model of sheet `page` at `mark`; `None` for a sheet that did not exist then.
    fn model_at(&self, mark: &Self::Mark, page: i64) -> Option<std::sync::Arc<Sheet>>;
    /// The sheets that changed since `mark`, ascending, also those that came; not those that went.
    fn changed_pages(&self, mark: &Self::Mark) -> Vec<i64>;
    /// After a change was taken back: whatever is exactly as at `mark` is no longer marked as changed.
    fn settle(&mut self, _mark: &Self::Mark) {}
}

/// What changed between two states of a store, by id. `revert` goes back, `apply` forward. Both keep what someone else
/// did since (the AI proposal next to the user's work): only this change goes or comes; what both changed stays as it is
/// now, and the count of such pieces is returned.
pub trait Undo<S: ?Sized> {
    fn revert(&self, store: &mut S) -> usize;
    fn apply(&self, store: &mut S) -> usize;
    /// What the change did, as operations of the model.
    fn changes(&self) -> Vec<crate::op::Change>;
    /// The elements the change made new, deleted or changed, per sheet number; a sheet it brought or took with all of its
    /// elements.
    fn touched(&self) -> Vec<(i64, ElementId)>;
    fn is_empty(&self) -> bool;
}

/// Drawing order after a merge: the order now without `drop`; what `bring` brings back goes behind its nearest
/// predecessor in `to` that is still there (else to the front).
pub fn merge_order<K: Clone + Eq + std::hash::Hash>(cur: &[K], drop: &std::collections::HashSet<K>, bring: &std::collections::HashSet<K>, to: &[K]) -> Vec<K> {
    let mut out: Vec<K> = cur.iter().filter(|i| !drop.contains(i) && !bring.contains(i)).cloned().collect();
    for (k, id) in to.iter().enumerate().filter(|(_, i)| bring.contains(i)) {
        let at = to[..k].iter().rev().find_map(|p| out.iter().position(|x| x == p)).map(|i| i + 1).unwrap_or(0);
        out.insert(at, id.clone());
    }
    out
}

/// The plain L-shape for a following wire, without knowledge of the sheet: the longer leg first.
pub fn plain_follow(a: P, c: P, axis: bool) -> Vec<P> {
    if !axis || crate::same(a, c) || (a[0] - c[0]).abs() < 0.01 || (a[1] - c[1]).abs() < 0.01 {
        return vec![a, c];
    }
    let corner = if (c[0] - a[0]).abs() >= (c[1] - a[1]).abs() { [c[0], a[1]] } else { [a[0], c[1]] };
    vec![a, corner, c]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_wire_stroke_is_at_least_one_point_and_not_short_dashed() {
        assert!(Stroke::default().reads_as_wire());
        assert!(!Stroke { width: 0.5, ..Stroke::default() }.reads_as_wire());
        assert!(!Stroke { dash: vec![5.0, 3.0], ..Stroke::default() }.reads_as_wire());
        assert!(Stroke { dash: vec![4.0, 2.0], ..Stroke::default() }.reads_as_wire());
    }

    #[test]
    fn merge_order_keeps_the_others_and_brings_back_at_the_old_neighbour() {
        let bring: HashSet<u32> = [2].into();
        let drop: HashSet<u32> = [7].into();
        // before 1 2 3, the change deleted 2 and added 7; someone else added 9
        assert_eq!(merge_order(&[1, 3, 7, 9], &drop, &bring, &[1, 2, 3]), vec![1, 2, 3, 9]);
        // without a predecessor to the front
        assert_eq!(merge_order(&[3, 9], &HashSet::new(), &[1].into(), &[1, 3]), vec![1, 3, 9]);
    }

    #[test]
    fn every_operation_names_its_sheet() {
        let s = SheetId::from_u32(7);
        let e = ElementId::from_u32(3);
        let all = [
            Edit::AddWire { sheet: s, from: [0.0, 0.0], to: [10.0, 0.0], stroke: None },
            Edit::AddWires { sheet: s, pieces: vec![([0.0, 0.0], [10.0, 0.0])], stroke: None, junctions: false },
            Edit::AddWiresLike { sheet: s, pieces: vec![([0.0, 0.0], [10.0, 0.0])], like: e, junctions: false },
            Edit::AddLine { sheet: s, from: [0.0, 0.0], to: [10.0, 0.0], stroke: Stroke::default() },
            Edit::AddJunction { sheet: s, at: [0.0, 0.0] },
            Edit::AddText { sheet: s, at: [0.0, 0.0], text: "a".into(), size: 3.5 },
            Edit::Place { sheet: s, symbol: Symbol::Named("ETR016".into()), at: [0.0, 0.0], tag: None, turn: vec![], splice: Splice::default() },
            Edit::Move { sheet: s, ids: vec![e], by: [10.0, 0.0], wires: Wires::Follow },
            Edit::MoveParts { sheet: s, ids: vec![e], by: [10.0, 0.0], wires: Wires::FollowOn { grid: 2.5, dots: false } },
            Edit::AddShape { sheet: s, figure: Figure::Oval { a: [0.0, 0.0], b: [10.0, 5.0] }, stroke: Stroke::default(), fill: Fill::None },
            Edit::Turn { sheet: s, ids: vec![e], turn: Turn::Left },
            Edit::Restyle { sheet: s, ids: vec![e], look: Look::Bold(true) },
            Edit::Order { sheet: s, ids: vec![e], front: true },
            Edit::Delete { sheet: s, ids: vec![e] },
            Edit::SetTag { sheet: s, device: e, tag: "-K1".into() },
            Edit::RenameDevice { sheet: s, device: e, tag: "-K2".into() },
            Edit::Swap { sheet: s, device: e, symbol: Symbol::Named("ETR016".into()) },
            Edit::Redraw { sheet: s, device: e, symbol: Symbol::Named("ETR016".into()) },
            Edit::Scale { sheet: s, device: e, percent: 150 },
            Edit::Link { sheet: s, view: e, to: TagId::Device(crate::DeviceId::from_i64(1)) },
            Edit::SplitStrip { sheet: s, terminal: e, rest: vec![e], tag: "-X5".into() },
            Edit::SetArticle { sheet: s, device: e, article: "A9F".into() },
            Edit::SetPinName { sheet: s, pin: e, name: "13".into() },
            Edit::SetDeviceText { sheet: s, device: e, field: Field::Desc, text: "Pumpe".into() },
            Edit::SetFreeText { sheet: s, text: e, to: "b".into() },
            Edit::SetText { sheet: s, text: e, to: "c".into() },
            Edit::SetNumberedText { sheet: s, device: e, number: 1, text: "d".into() },
            Edit::SetLock { sheet: s, ids: vec![e], on: true },
            Edit::LinkChannel { sheet: s, view: e, row: Some(crate::PlacementId::from_i64(2)) },
            Edit::SeatChannel { sheet: s, row: e, card: crate::PlacementId::from_i64(3), index: 0, address: "AS1.Slot00.DI00".into(), pins: vec!["1".into()] },
            Edit::LinkPrinciple { sheet: s, view: e, master: crate::PlacementId::from_i64(4) },
            Edit::UnlinkPrinciple { sheet: s, view: e },
            Edit::AddFields { sheet: s, view: e, fields: vec![NewField { field: Field::Tag, at: [0.0, 0.0], size: 9.0 }] },
            Edit::FieldKey { sheet: s, field: e, key: crate::form::FieldKey::Free },
            Edit::AddFormField { sheet: s, key: crate::form::FieldKey::Free, rect: [0.0, 0.0, 60.0, 12.0], size: 12.0 },
            Edit::SetPathGrid { sheet: s, first: 1, count: 8 },
        ];
        assert!(all.iter().all(|x| x.sheet() == s));
    }

    #[test]
    fn the_plain_follow_takes_the_longer_leg_first() {
        assert_eq!(plain_follow([0.0, 0.0], [100.0, 30.0], true), vec![[0.0, 0.0], [100.0, 0.0], [100.0, 30.0]]);
        assert_eq!(plain_follow([0.0, 0.0], [10.0, 30.0], true), vec![[0.0, 0.0], [0.0, 30.0], [10.0, 30.0]]);
        assert_eq!(plain_follow([0.0, 0.0], [10.0, 30.0], false), vec![[0.0, 0.0], [10.0, 30.0]]);
        assert_eq!(plain_follow([0.0, 0.0], [0.0, 30.0], true), vec![[0.0, 0.0], [0.0, 30.0]]);
    }
}
