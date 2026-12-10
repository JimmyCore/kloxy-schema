//! From the EWF sheet to the model (`kxmodel::Sheet`). The only place where domain logic gets its view of a sheet from
//! the raw lines: object kinds (`Symb`, `sAns`, `Line` …), keys (`pt`, `line`, `rect`, `kind`, `sym`) and groups
//! (`SBeg` … `SEnd`) are read here, above only the model. What EWF does not store is estimated in `crate::estimate`.
//!
//! What is EWF stays here: symbol kind (`KindCode`) and its class, names of the object kinds (`kind_name`,
//! `field_kind`), frames as in the file and references to drawings are in the page table `Ewf` of a sheet, not in the
//! model. Whoever needs them writes EWF; domain logic asks `Class` and
//! `Role`.

use crate::devices::placement_id;
use crate::doc::{Doc, Obj};
use crate::style::{self, Attr};
use kxmodel::{
    Align, Class, DevPart, DevText, ElementId, Field, FieldKind, FormItem, FormKind, FreeText, Junction, ListOf, Pin, Placement, Role, Shape, ShapeKind, Sheet, Table, TableKind, What, Wire,
};
use std::collections::HashMap;

/// Symbol kind in its parts: `MGer_M` = role `Main`, family `Ger`, letter `M`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct KindCode {
    pub role: Role,
    /// `Ger`, `Kon`, `Kle`, `Kab`, `Abb`, `Mod`, `Zus` …
    pub family: String,
    /// after the underscore: `M`, `X`, `K`, `inp`, `nxt` …
    pub letter: String,
    /// the symbol kind as it is on the sheet (without spaces)
    pub raw: String,
}

impl KindCode {
    pub fn parse(kind: &str) -> KindCode {
        let raw = kind.trim().to_string();
        let mut chars = raw.chars();
        let role = match chars.next() {
            Some('M') => Role::Main,
            Some('m') => Role::Part,
            Some('L') => Role::Linked,
            Some('l') => Role::LinkedPart,
            _ => Role::Other,
        };
        let rest: &str = if role == Role::Other { &raw } else { &raw[1..] };
        let (family, letter) = match rest.split_once('_') {
            Some((f, l)) => (f.to_string(), l.to_string()),
            None => (rest.to_string(), String::new()),
        };
        KindCode { role, family, letter, raw }
    }

    /// Class of the device.
    pub fn class(&self) -> Class {
        match (self.family.as_str(), self.letter.as_str()) {
            ("Kle", _) => Class::Terminal,
            ("Kab", _) => Class::Cable,
            ("Ger", "F") | ("Kon", "Q") | ("Kon", "F") => Class::Protection,
            ("Kon", "K") => Class::Coil,
            ("Kon", _) => Class::Switch,
            ("Ger", "M") => Class::Field(FieldKind::Motor),
            ("Ger", "B") | ("Ger", "R") => Class::Field(FieldKind::Sensor),
            ("Ger", "Y") => Class::Field(FieldKind::Actuator),
            ("Ger", "E") => Class::Field(FieldKind::Heater),
            ("Ger", _) => Class::Equipment,
            ("Abb", "inp") | ("Abb", "out") => Class::PlcChannel,
            ("Abb", _) => Class::Break,
            ("Mod", _) => Class::PlcModule,
            _ => Class::Other,
        }
    }
}

/// Is the form field `key` (the key of a `FormKind::Field`) the title of the sheet?
pub fn is_title_field(key: &str) -> bool {
    key == "Pge_tit_0"
}

/// Field of a device text from its object kind (`sKen` …); `None` if it is none.
pub fn field_from_kind(kind: &str) -> Option<Field> {
    let k = kind.trim();
    if k == "Text" {
        return Some(Field::Label);
    }
    if !(k.len() == 4 && k.starts_with('s')) {
        return None;
    }
    Some(match k {
        "sKen" => Field::Tag,
        "sTyp" => Field::Type,
        "sBez" => Field::Desc,
        "sOrt" => Field::Place,
        "sLge" => Field::Location,
        "sAns" => Field::Pin,
        "sBem" => Field::Note,
        "sQue" => Field::Source,
        "sPnt" => Field::Point,
        other => match other.strip_prefix("sTx").and_then(|n| n.parse::<u8>().ok()) {
            Some(n) => Field::Text(n),
            None => Field::Other(other.to_string()),
        },
    })
}

/// Object kind of a field in EWF (`sKen` …), for write paths that still need raw lines.
pub fn field_kind(f: &Field) -> String {
    match f {
        Field::Tag => "sKen".into(),
        Field::Type => "sTyp".into(),
        Field::Desc => "sBez".into(),
        Field::Text(n) => format!("sTx{n}"),
        Field::Place => "sOrt".into(),
        Field::Location => "sLge".into(),
        Field::Pin => "sAns".into(),
        Field::Note => "sBem".into(),
        Field::Source => "sQue".into(),
        Field::Point => "sPnt".into(),
        Field::Label => "Text".into(),
        Field::Other(s) => s.clone(),
    }
}

/// What a list enumerates, from the family of its kind (`Kle_box_col_row` → `Kle`).
pub fn list_of(kind: &str) -> ListOf {
    match kind.trim().split('_').next().unwrap_or("") {
        "Pge" => ListOf::Pages,
        "Stk" => ListOf::Parts,
        "Kle" => ListOf::Terminals,
        "Kab" => ListOf::Cables,
        "Dev" => ListOf::Cabinet,
        _ => ListOf::Other,
    }
}

/// Renumbers list objects of kind `of`: the first shows entry `first`, every further one continues.
pub fn renumber_lists(doc: &mut Doc, of: ListOf, first: usize) {
    let mut next = first;
    for o in doc.objects.iter_mut().filter(|o| o.raw_kind() == "List" && list_of(&o.raw_get("kind").unwrap_or_default()) == of) {
        let rows = o.rec.lines.iter().filter(|l| l.key() == b"row").count();
        o.rec.set("first", &next.to_string());
        next += rows;
    }
}

fn table(o: &Obj, id: ElementId, work: bool) -> Table {
    let rows: Vec<i64> = o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str().trim().parse().unwrap_or(0)).collect();
    Table {
        id,
        kind: if work { TableKind::Work } else { TableKind::List(list_of(&o.raw_get("kind").unwrap_or_default())) },
        first: o.raw_int("first").unwrap_or(1).max(1) as usize,
        rows: rows.len(),
        filled: rows.iter().filter(|r| **r != 0).count(),
        place: if work { o.raw_get("ort").map(|v| v.trim().to_string()).unwrap_or_default() } else { String::new() },
    }
}

/// What a device has in addition in EWF.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EwfDevice {
    /// symbol kind (`MGer_M`)
    pub code: KindCode,
    /// reference to the drawing on the sheet (`Ext n`)
    pub ext: Option<i64>,
    /// frame of the group as it is in the file, as x0, y0, x1, y1
    pub bound: Option<kxmodel::Rect>,
}

/// Page table of a sheet: what EWF write paths need but the model does not know.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ewf {
    devices: HashMap<ElementId, EwfDevice>,
    rects: HashMap<ElementId, [f64; 4]>,
}

impl Ewf {
    /// EWF data of a device (id of the device, also of a locked group).
    pub fn device(&self, id: ElementId) -> Option<&EwfDevice> {
        self.devices.get(&id)
    }

    /// Symbol kind of a device (`MGer_M`), empty when it has none.
    pub fn kind(&self, id: ElementId) -> &str {
        self.devices.get(&id).map(|d| d.code.raw.as_str()).unwrap_or("")
    }

    /// Frame of an object as in the file: x, y, width, height (texts, symbols, form parts).
    pub fn rect(&self, id: ElementId) -> Option<[f64; 4]> {
        self.rects.get(&id).copied()
    }
}

/// Id of an object of the file: in EWF a number per object, given on loading and on inserting (`Obj::id`).
pub fn element_id(o: &Obj) -> ElementId {
    ElementId::from_u32(o.id)
}

/// Place of element `id` in the object list of the sheet.
pub fn slot_of(doc: &Doc, id: ElementId) -> Option<usize> {
    doc.slot_of(id.as_u32())
}

/// Id the AI and the UI see as the handle of an element (a number).
pub fn handle(id: ElementId) -> u64 {
    id.as_u32() as u64
}

/// Element of a handle of the AI or the UI (counterpart of `handle`).
pub fn from_handle(h: u64) -> Option<ElementId> {
    u32::try_from(h).ok().filter(|h| *h != 0).map(ElementId::from_u32)
}

/// Place in the object list for a handle; `None` if the element does not exist (any more).
pub fn slot_of_handle(doc: &Doc, h: u64) -> Option<usize> {
    from_handle(h).and_then(|id| slot_of(doc, id))
}

/// Handle of the object at place `slot` of the object list.
pub fn handle_at(doc: &Doc, slot: usize) -> Option<u64> {
    doc.ids().get(slot).map(|i| *i as u64)
}

/// Conversion between handle (list place, as tools, selection and UI carry it) and id on the model of the sheet:
/// `h.eid(&m)`, `id.slot_in(&m)`. Only while tools carry list places; every use is one to move to ids
/// (`tests/it/architektur/rohzugriffe.rs` counts them).
pub trait Slot: Copy {
    /// id of the element (one that does not exist when the place is empty)
    fn eid(self, m: &Sheet) -> ElementId;
    /// place in the object list of the sheet (`usize::MAX` when the element does not exist)
    fn slot_in(self, m: &Sheet) -> usize;
}

impl Slot for usize {
    fn eid(self, m: &Sheet) -> ElementId {
        m.at_pos(self).unwrap_or_default()
    }
    fn slot_in(self, _: &Sheet) -> usize {
        self
    }
}

impl Slot for ElementId {
    fn eid(self, _: &Sheet) -> ElementId {
        self
    }
    fn slot_in(self, m: &Sheet) -> usize {
        m.pos_of(self).unwrap_or(usize::MAX)
    }
}

fn pt(o: &Obj) -> Option<[f64; 2]> {
    o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])
}

fn font(o: &Obj) -> String {
    o.style.get(Attr::Tfont).unwrap_or("").trim().to_string()
}

fn rect4(o: &Obj) -> Option<[f64; 4]> {
    o.raw_nums("rect").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[2], v[3]])
}

/// How the text is set: by its justification as the style gives it at this object.
fn align(o: &Obj) -> Option<Align> {
    match o.style.tjust() {
        0 => Some(Align::Left),
        1 => Some(Align::Center),
        2 => Some(Align::Right),
        _ => None,
    }
}

fn dev_text(o: &Obj, id: ElementId, field: Field, text: String) -> DevText {
    let at = pt(o).or_else(|| o.raw_nums("rect").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]]));
    DevText { id, field, text, size: o.style.tsize(), bold: o.style.tface() & 1 == 1, font: font(o), placement: o.raw_int("sym").filter(|x| *x > 0).map(placement_id), align: align(o), at }
}

/// Corners of a polygon (`pt` per corner).
fn points(o: &Obj) -> Vec<[f64; 2]> {
    o.rec.lines.iter().filter(|l| l.key() == b"pt").filter_map(|l| crate::num::parse_nums(l.value()).get(..2).map(|v| [v[0], v[1]])).collect()
}

/// Is the area filled (`fkind` not empty and not 0)?
fn filled(o: &Obj) -> bool {
    o.style.get(Attr::Fkind).is_some_and(|v| !(v.trim() == "0" || v.trim().is_empty()))
}

fn device(doc: &Doc, ids: &[ElementId], first: usize, last: usize, ewf: &mut Ewf) -> Option<Placement> {
    let id = |i: usize| ids[i];
    let objs = &doc.objects[first..=last];
    let symbol = (first..=last).find(|i| style::base_kind(&doc.objects[*i].raw_kind()) == "Symb")?;
    let sy = &doc.objects[symbol];
    let code = KindCode::parse(&sy.raw_get("kind").unwrap_or_default());
    let at = pt(sy)?;
    let bound = objs[0].raw_nums("bound").filter(|v| v.len() >= 4).map(|v| [v[0], v[1], v[0] + v[2], v[1] + v[3]]);
    let mut pins = Vec::new();
    let mut texts = Vec::new();
    let mut bbox: Option<kxmodel::Rect> = None;
    for (k, o) in objs.iter().enumerate() {
        let obj = first + k;
        let kind = o.raw_kind();
        if !matches!(style::base_kind(&kind), "SBeg" | "SEnd") {
            if let Some(b) = o.bbox() {
                bbox = Some(match bbox {
                    None => b,
                    Some(a) => [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])],
                });
            }
        }
        // device texts (`sKen` …); an ordinary text in the symbol counts as its own field (`Field::Label`)
        let Some(field) = field_from_kind(style::base_kind(&kind)) else { continue };
        let text = o.text().unwrap_or_default();
        if field == Field::Pin {
            if let Some(p) = pt(o) {
                pins.push(Pin { id: id(obj), name: text.trim().to_string(), at: p });
            }
        }
        texts.push(dev_text(o, id(obj), field, text));
    }
    // the id of the library symbol is in the reference to the drawing (`Ext n` with `symbol FHP008`)
    let symbol_name = sy.raw_int("ext").and_then(|e| doc.ext(e)).and_then(|x| x.get_str("symbol")).or_else(|| sy.raw_get("symbol")).map(|s| s.trim().to_string()).unwrap_or_default();
    let article = sy.raw_get("typ").map(|s| s.trim().to_string()).unwrap_or_default();
    let (class, role) = (code.class(), code.role);
    ewf.devices.insert(id(first), EwfDevice { code, ext: sy.raw_int("ext"), bound });
    Some(Placement {
        id: id(first),
        members: (first..=last).map(id).collect(),
        symbol: id(symbol),
        symbol_name,
        article,
        class,
        role,
        at,
        bbox,
        frame: rect4(sy).map(|r| [r[0].min(r[0] + r[2]), r[1].min(r[1] + r[3]), r[0].max(r[0] + r[2]), r[1].max(r[1] + r[3])]),
        placement: sy.raw_int("sym").filter(|x| *x > 0).map(placement_id),
        master: sy.raw_int("ref").filter(|r| *r > 0).map(placement_id),
        pins,
        texts,
    })
}

/// The model of a sheet. Devices are the open symbol groups; locked groups and objects belong to the form.
pub fn sheet(doc: &Doc) -> Sheet {
    read(doc).0
}

/// The EWF page table of a sheet (symbol kinds, frames as in the file, references to drawings).
pub fn ewf(doc: &Doc) -> Ewf {
    read(doc).1
}

/// Model and EWF page table of a sheet in one pass.
pub fn read(doc: &Doc) -> (Sheet, Ewf) {
    let ids: Vec<ElementId> = doc.ids().into_iter().map(ElementId::from_u32).collect();
    let id = |i: usize| ids[i];
    let mut ewf = Ewf::default();
    for (i, o) in doc.objects.iter().enumerate() {
        if let Some(r) = rect4(o) {
            ewf.rects.insert(id(i), r);
        }
    }
    let mut s = Sheet { id: doc.sheet_id(), next_id: ElementId::from_u32(doc.next_free_id()), header: doc.header(), what: vec![What::Other; doc.objects.len()], ..Default::default() };
    s.set_order(ids.clone());
    let mut in_group = vec![false; doc.objects.len()];
    for (a, b) in doc.all_groups() {
        for g in in_group.iter_mut().take(b + 1).skip(a) {
            *g = true;
        }
        if doc.objects[a].is_locked() {
            // locked symbol group: form, but readable as a device (e.g. channel rows of a PLC card)
            if let Some(d) = device(doc, &ids, a, b, &mut ewf) {
                s.locked_devices.push(d);
            }
            continue;
        }
        if let Some(d) = device(doc, &ids, a, b, &mut ewf) {
            let dev = s.devices.len();
            for i in a..=b {
                let part = if id(i) == d.symbol {
                    DevPart::Symbol
                } else if let Some(t) = d.texts.iter().find(|t| t.id == id(i)) {
                    DevPart::Text(t.field.clone())
                } else if i == a || i == b {
                    DevPart::Frame
                } else {
                    DevPart::Other
                };
                s.what[i] = What::Device { dev, part };
            }
            s.devices.push(d);
        }
    }
    for (i, o) in doc.objects.iter().enumerate() {
        // lists (as EWF writes them, without lock mark) and work fields: the sheet is a list sheet. A cabinet view
        // also counts in a group and in the form (EWF often stores the work field like that)
        let kind = o.raw_kind();
        let work = style::base_kind(&kind) == "Work";
        if kind == "List" || work {
            s.tables.push(table(o, id(i), work));
        }
        if o.is_locked() {
            s.what[i] = What::Form;
            s.form.push(id(i));
            if let Some(b) = o.bbox() {
                s.form_boxes.push(b);
            }
            let fk = if kind.starts_with("Feld") {
                FormKind::Field(o.raw_get("kind").unwrap_or_default().trim().to_string())
            } else if kind.starts_with("Logo") {
                FormKind::Logo
            } else {
                FormKind::Other
            };
            s.form_items.push(FormItem { id: id(i), kind: fk, text: o.text() });
            continue;
        }
        if in_group[i] {
            continue;
        }
        match style::base_kind(&kind) {
            "Line" => {
                let Some(v) = o.raw_nums("line").filter(|v| v.len() >= 4) else { continue };
                if kind.ends_with("_arr") {
                    // arrow (graphics, e.g. direction in the principle diagram): neither wire nor line to connect
                    s.what[i] = What::Shape(s.shapes.len());
                    s.shapes.push(Shape { id: id(i), kind: ShapeKind::Arrow, bbox: o.bbox(), ends: Some(([v[0], v[1]], [v[2], v[3]])), points: vec![], filled: filled(o) });
                } else if crate::session::nets::is_wire(o) {
                    s.what[i] = What::Wire(s.wires.len());
                    s.wires.push(Wire { id: id(i), a: [v[0], v[1]], b: [v[2], v[3]], width: o.style.lsize() });
                } else {
                    s.what[i] = What::Line(s.shapes.len());
                    s.shapes.push(Shape { id: id(i), kind: ShapeKind::Line, bbox: o.bbox(), ends: Some(([v[0], v[1]], [v[2], v[3]])), points: vec![], filled: false });
                }
            }
            "List" | "Work" => s.what[i] = What::Table,
            "Point" => {
                if let Some(p) = pt(o) {
                    s.what[i] = What::Junction(s.junctions.len());
                    s.junctions.push(Junction { id: id(i), at: p });
                }
            }
            "Text" => {
                // an empty text is still a text on the sheet
                let Some(r) = o.raw_nums("rect").filter(|v| v.len() >= 2) else { continue };
                s.what[i] = What::Text(s.texts.len());
                s.texts.push(FreeText {
                    id: id(i),
                    text: o.text().unwrap_or_default(),
                    at: [r[0], r[1]],
                    size: o.style.tsize(),
                    bold: o.style.tface() & 1 == 1,
                    font: font(o),
                    placement: o.raw_int("sym").filter(|x| *x > 0).map(placement_id),
                });
            }
            k if field_from_kind(k).is_some() => {
                // a device text without a group
                let field = field_from_kind(k).unwrap_or(Field::Other(k.to_string()));
                s.what[i] = What::Loose(s.loose_texts.len());
                s.loose_texts.push(dev_text(o, id(i), field, o.text().unwrap_or_default()));
            }
            k @ ("Rect" | "RRect" | "Oval" | "Poly" | "Arc") => {
                let kind = match k {
                    "Rect" => ShapeKind::Rect,
                    "RRect" => ShapeKind::RoundRect,
                    "Oval" => ShapeKind::Oval,
                    "Poly" => ShapeKind::Poly,
                    _ => ShapeKind::Arc,
                };
                s.what[i] = What::Shape(s.shapes.len());
                let points = if kind == ShapeKind::Poly { points(o) } else { vec![] };
                s.shapes.push(Shape { id: id(i), kind, bbox: o.bbox(), ends: None, points, filled: filled(o) });
            }
            _ => {}
        }
    }
    s.form.sort();
    // conductors and nets: for EWF read from the geometry, by the rules of the nets
    (s.conductors, s.nets, s.net_index) = crate::session::nets::conductors(&crate::session::nets::page_graph(doc));
    crate::estimate::apply(&mut s, doc);
    (s, ewf)
}

/// Name of the object kind in EWF, stable over reading and writing (for hit lists, jump marks and the AI tools):
/// `Symb`, `SBeg`, `SEnd`, the field of a device text (`sKen` …), `Line`, `Point`, `Text`, `Feld`,
/// `Logo`, `Form` …
pub fn kind_name(m: &Sheet, id: ElementId) -> String {
    match m.what(id) {
        What::Form => match m.form_items.iter().find(|f| f.id == id).map(|f| &f.kind) {
            Some(FormKind::Field(_)) => "Feld".into(),
            Some(FormKind::Logo) => "Logo".into(),
            _ => "Form".into(),
        },
        What::Device { dev, part } => match part {
            DevPart::Symbol => "Symb".into(),
            DevPart::Text(f) => field_kind(f),
            DevPart::Frame if m.devices.get(*dev).is_some_and(|d| d.last() == id) => "SEnd".into(),
            DevPart::Frame => "SBeg".into(),
            DevPart::Other => "Teil".into(),
        },
        What::Wire(_) | What::Line(_) => "Line".into(),
        What::Junction(_) => "Point".into(),
        What::Text(_) => "Text".into(),
        What::Loose(i) => m.loose_texts.get(*i).map(|t| field_kind(&t.field)).unwrap_or_default(),
        What::Shape(i) => match m.shapes.get(*i).map(|s| &s.kind) {
            Some(ShapeKind::Rect) => "Rect".into(),
            Some(ShapeKind::RoundRect) => "RRect".into(),
            Some(ShapeKind::Oval) => "Oval".into(),
            Some(ShapeKind::Poly) => "Poly".into(),
            Some(ShapeKind::Arc) => "Arc".into(),
            Some(ShapeKind::Arrow) => "Line_arr".into(),
            _ => "Shape".into(),
        },
        What::Table => "List".into(),
        What::Other => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxmodel::FieldKind;

    fn sample(page: i64) -> Option<Doc> {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = crate::session::Session::open(&p).ok()?;
        s.ensure_loaded(page).ok()?;
        s.doc(page).cloned()
    }

    #[test]
    fn the_model_of_a_sheet_matches_its_raw_lines() {
        let doc = sample(102).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 102");
        let m = sheet(&doc);
        // every open symbol group is a device
        assert_eq!(m.devices.len(), doc.groups().len());
        // power section: three motors, three motor protection switches, a terminal row with twelve terminals
        assert_eq!(m.field_devices().filter(|d| d.class == Class::Field(FieldKind::Motor)).count(), 3);
        assert_eq!(m.of_class(Class::Protection).count(), 3);
        assert_eq!(m.terminal_rows(), vec![(730.0, vec![380.0, 400.0, 420.0, 440.0, 780.0, 800.0, 820.0, 840.0, 1180.0, 1200.0, 1220.0, 1240.0])]);
        let q = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("Motorschutz -102Q2");
        let x = ewf(&doc);
        assert_eq!((q.at, x.kind(q.id), q.role), ([400.0, 860.0], "MKon_Q", Role::Main));
        assert_eq!(x.rect(q.symbol), rect4(&doc.objects[m.pos_of(q.symbol).unwrap()]));
        assert!(q.pins.len() >= 6 && q.placement.is_some(), "{q:?}");
        // the rails are wires, form and wires apart
        assert!(m.wires.iter().filter(|w| w.horizontal() && (w.a[1] - 1000.0).abs() < 0.5).count() >= 1);
        assert!(!m.form.is_empty() && m.form.iter().all(|i| doc.objects[m.pos_of(*i).unwrap()].is_locked()));
        assert!(m.has(element_id(&doc.objects[doc.objects.len() - 1])) && m.order.len() == doc.objects.len());
        // nothing twice: every object in at most one element
        let mut seen = vec![0u8; doc.objects.len()];
        for i in m.devices.iter().flat_map(|d| d.members.iter().copied()) {
            seen[m.pos_of(i).unwrap()] += 1;
        }
        for i in m.wires.iter().map(|w| w.id).chain(m.junctions.iter().map(|j| j.id)).chain(m.texts.iter().map(|t| t.id)).chain(m.shapes.iter().map(|s| s.id)).chain(m.form.iter().copied()) {
            seen[m.pos_of(i).unwrap()] += 1;
        }
        assert!(seen.iter().all(|n| *n <= 1));
        // per object what it is, matching the lists
        assert_eq!(m.what.len(), doc.objects.len());
        for w in &m.wires {
            assert_eq!(m.what(w.id), &What::Wire(m.wires.iter().position(|x| x.id == w.id).unwrap()));
        }
        for (k, d) in m.devices.iter().enumerate() {
            assert!(matches!(m.what(d.symbol), What::Device { dev, part: DevPart::Symbol } if *dev == k));
            assert_eq!(m.device_of(d.id).map(|x| x.id), Some(d.id));
        }
        assert!(m.form.iter().all(|i| m.what(*i) == &What::Form));
        assert_eq!(m.lines().len(), m.wires.len() + m.shapes.iter().filter(|s| s.kind == ShapeKind::Line).count());
    }

    #[test]
    fn ids_stay_with_their_objects_when_others_are_removed_or_copied() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        let mut s = crate::session::Session::open(&p).expect("Beispielprojekt");
        s.ensure_loaded(102).unwrap();
        let m = s.model(102).unwrap();
        let q = m.devices.iter().find(|d| d.tag() == "-102Q2").expect("-102Q2").clone();
        let first = m.devices.iter().find(|d| d.id != q.id && m.pos_of(d.id) < m.pos_of(q.id)).expect("ein Gerät davor").clone();
        let before = m.pos_of(q.id).unwrap();
        // delete a device before it: -102Q2 moves forward but keeps its id
        let (a, b) = (m.pos_of(first.id).unwrap(), m.pos_of(first.last()).unwrap());
        s.doc_mut(102).unwrap().objects.drain(a..=b);
        let m = s.model(102).unwrap();
        let q2 = m.devices.iter().find(|d| d.tag() == "-102Q2").unwrap();
        assert_eq!((q2.id, q2.symbol), (q.id, q.symbol));
        assert_eq!(m.pos_of(q.id), Some(before - (b - a + 1)));
        assert!(!m.has(first.id), "die Kennung des gelöschten Geräts gibt es nicht mehr");
        assert_eq!(slot_of(s.doc(102).unwrap(), q.symbol), m.pos_of(q.symbol));
        // a copy gets a new id, already before the sheet is changed the next time
        let copy = s.doc(102).unwrap().objects[m.pos_of(q.symbol).unwrap()].clone();
        s.doc_mut(102).unwrap().objects.push(copy);
        let doc = s.doc(102).unwrap();
        let ids = doc.ids();
        let mut seen = ids.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), ids.len(), "jede Kennung einmal");
        let new = ElementId::from_u32(*ids.last().unwrap());
        assert!(new != q.symbol && slot_of(doc, new) == Some(doc.objects.len() - 1));
        assert_eq!(handle_at(doc, doc.objects.len() - 1), Some(handle(new)));
        assert_eq!(slot_of_handle(doc, handle(q.symbol)), slot_of(doc, q.symbol));
        // the next change fixes the ids, the same ones
        s.doc_mut(102).unwrap();
        assert_eq!(s.doc(102).unwrap().objects.iter().map(|o| o.id).collect::<Vec<_>>(), ids);
    }

    #[test]
    fn locked_groups_are_devices_to_look_up_and_cabinet_views_name_their_place() {
        let mut doc = sample(102).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 102");
        let open = sheet(&doc);
        // a group locked like the fixed interruption points in the form (`SBeg_lck` … `SEnd`)
        let (a, _) = doc.groups()[0];
        doc.objects[a].rec.head = crate::raw::Line::new("Obj SBeg_lck");
        let m = sheet(&doc);
        assert_eq!((m.devices.len(), m.locked_devices.len()), (open.devices.len() - 1, 1));
        assert_eq!(m.locked_devices[0], open.devices[0]);
        assert!(m.locked_devices[0].placement.is_some() && m.devices.iter().all(|d| d.placement != m.locked_devices[0].placement));
        // a cabinet view (work field) with its place
        let mut w = Obj::new("Work", crate::style::Style::initial());
        w.rec.lines.push(crate::raw::Line::new("ort  +S1 "));
        doc.objects.push(w);
        let m = sheet(&doc);
        let views = |m: &Sheet| m.works().map(|t| (t.id, t.place.clone())).collect::<Vec<_>>();
        assert_eq!(views(&m), vec![(m.at_pos(doc.objects.len() - 1).unwrap(), "+S1".to_string())]);
        // also in a group, as EWF often stores the work field (EWF sample project, place 3E2)
        let mut g = Obj::new("SBeg", crate::style::Style::initial());
        g.rec.lines.push(crate::raw::Line::new("bound 0 0 10 10"));
        let mut w = Obj::new("Work", crate::style::Style::initial());
        w.rec.lines.push(crate::raw::Line::new("ort 3E2"));
        doc.objects.extend([g, w, Obj::new("SEnd", crate::style::Style::initial())]);
        let m = sheet(&doc);
        assert_eq!(views(&m).last(), Some(&(m.at_pos(doc.objects.len() - 2).unwrap(), "3E2".to_string())));
        // also in the form (locked)
        let mut w = Obj::new("Work_lck", crate::style::Style::initial());
        w.rec.lines.push(crate::raw::Line::new("ort +S9"));
        doc.objects.push(w);
        let m = sheet(&doc);
        assert_eq!(views(&m).last().map(|v| v.1.as_str()), Some("+S9"));
    }

    #[test]
    fn pins_and_texts_keep_names_and_fonts() {
        let doc = sample(104).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 104");
        let m = sheet(&doc);
        let sensors: Vec<&Placement> = m.field_devices().filter(|d| d.class == Class::Field(FieldKind::Sensor)).collect();
        assert_eq!(sensors.len(), 2);
        assert!(sensors.iter().all(|d| d.at[1] == 704.0 && d.pins.len() >= 2));
        // the terminals carry their number as pin
        let numbers: Vec<String> = m.of_class(Class::Terminal).filter_map(|d| d.pins.first().map(|p| p.name.clone())).collect();
        assert!(numbers.iter().all(|n| !n.is_empty()), "{numbers:?}");
        assert!(m.devices.iter().flat_map(|d| d.texts.iter()).all(|t| t.size > 0.0));
    }

    #[test]
    fn devices_know_their_library_symbol_frame_and_text_points() {
        let doc = sample(102).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 102");
        let m = sheet(&doc);
        // the id of the library symbol is in the reference to the drawing (`Ext n`), not at the symbol
        assert!(m.devices.iter().all(|d| !d.symbol_name.is_empty()), "{:?}", m.devices.iter().map(|d| &d.symbol_name).collect::<Vec<_>>());
        for d in &m.devices {
            let r = rect4(&doc.objects[m.pos_of(d.symbol).unwrap()]).expect("Symbol mit Rahmen");
            assert_eq!(d.frame, Some([r[0], r[1], r[0] + r[2], r[1] + r[3]]));
            // a pin is at its point
            for p in &d.pins {
                assert_eq!(d.texts.iter().find(|t| t.id == p.id).and_then(|t| t.at), Some(p.at));
            }
        }
    }

    #[test]
    fn filled_polygons_keep_their_corners() {
        let doc = sample(100).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 100");
        let m = sheet(&doc);
        let polys: Vec<&Shape> = m.shapes.iter().filter(|x| x.kind == ShapeKind::Poly).collect();
        assert!(!polys.is_empty());
        for p in polys {
            let n = doc.objects[m.pos_of(p.id).unwrap()].rec.lines.iter().filter(|l| l.key() == b"pt").count();
            assert_eq!(p.points.len(), n);
        }
    }

    #[test]
    fn lists_and_cabinet_views_are_tables() {
        let mut doc = sample(102).expect("Beispielprojekt Mehrzweckhalle Nord, Blatt 102");
        assert!(sheet(&doc).tables.is_empty());
        let list = |kind: &str, first: usize, rows: &[i64]| {
            let mut o = Obj::new("List", crate::style::Style::initial());
            o.rec.set("kind", kind);
            o.rec.set("first", &first.to_string());
            o.rec.lines.extend(rows.iter().map(|r| crate::raw::Line::new(format!("row {r}"))));
            o
        };
        doc.objects.push(list("Kle_box_col_row", 1, &[4, 0, 7]));
        doc.objects.push(list("Kle_box_col_row", 4, &[9, 9]));
        let mut work = Obj::new("Work", crate::style::Style::initial());
        work.rec.set("ort", " +UV1 ");
        doc.objects.push(work);
        let m = sheet(&doc);
        let lists: Vec<(usize, usize, usize, ListOf)> = m.lists().map(|(t, of)| (t.first, t.rows, t.filled, of)).collect();
        assert_eq!(lists, vec![(1, 3, 2, ListOf::Terminals), (4, 2, 2, ListOf::Terminals)]);
        assert_eq!(m.works().map(|t| t.place.as_str()).collect::<Vec<_>>(), vec!["+UV1"]);
        assert!(m.tables.iter().all(|t| m.what(t.id) == &What::Table));
        // renumbered: the second continues after the first
        renumber_lists(&mut doc, ListOf::Terminals, 11);
        assert_eq!(sheet(&doc).lists().map(|(t, _)| t.first).collect::<Vec<_>>(), vec![11, 14]);
        assert_eq!((list_of("Pge_box_col"), list_of("Stk_box_col"), list_of("Kab_box_col_row"), list_of("Xyz")), (ListOf::Pages, ListOf::Parts, ListOf::Cables, ListOf::Other));
    }

    #[test]
    fn symbol_kinds_become_classes() {
        let c = |k: &str| KindCode::parse(k).class();
        assert_eq!(c("MKle_X"), Class::Terminal);
        assert_eq!(c("mKle_X"), Class::Terminal);
        assert_eq!(c("MKab_W"), Class::Cable);
        assert_eq!(c(" MGer_M "), Class::Field(FieldKind::Motor));
        assert_eq!(c("MGer_R"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_B"), Class::Field(FieldKind::Sensor));
        assert_eq!(c("MGer_Y"), Class::Field(FieldKind::Actuator));
        assert_eq!(c("MGer_E"), Class::Field(FieldKind::Heater));
        assert_eq!(c("MGer_F"), Class::Protection);
        assert_eq!(c("mGer_F"), Class::Protection);
        assert_eq!(c("MKon_Q"), Class::Protection);
        assert_eq!(c("MKon_K"), Class::Coil);
        assert_eq!(c("LKon_NS"), Class::Switch);
        assert_eq!(c("LAbb_inp"), Class::PlcChannel);
        assert_eq!(c("lAbb_nxt"), Class::Break);
        assert_eq!(c("MMod_D"), Class::PlcModule);
        assert_eq!(c("LGer"), Class::Equipment);
        assert_eq!(c("MGer_T"), Class::Equipment);
        assert_eq!(c("MZus"), Class::Other);
        let k = KindCode::parse("mKab_W");
        assert_eq!((k.role, k.family.as_str(), k.letter.as_str(), k.role.is_part()), (Role::Part, "Kab", "W", true));
    }

    #[test]
    fn device_texts_have_a_field() {
        assert_eq!(field_from_kind("sKen"), Some(Field::Tag));
        assert_eq!(field_from_kind("sTx2"), Some(Field::Text(2)));
        assert_eq!(field_from_kind("sTx4"), Some(Field::Text(4)));
        assert_eq!(field_from_kind("sXyz"), Some(Field::Other("sXyz".into())));
        assert_eq!(field_from_kind("Text"), Some(Field::Label));
        assert_eq!(field_from_kind("Symb"), None);
        for f in ["sKen", "sTyp", "sBez", "sTx1", "sTx4", "sOrt", "sLge", "sAns", "sBem", "sQue", "sPnt", "Text"] {
            assert_eq!(field_kind(&field_from_kind(f).unwrap()), f);
        }
    }
}
