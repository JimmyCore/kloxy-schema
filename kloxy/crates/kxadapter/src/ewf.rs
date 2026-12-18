//! The EWF adapter. Converts an EWF project into the kloxy format (`kxkxp`): every sheet with its elements, devices with
//! their parts, the device register, the definitions of the symbols in use and the potentials of the nets. What kloxy
//! cannot hold yet is kept as an element without type and named in the report. The other way, [`to_ewf`], writes a
//! kloxy schematic as a new EWF project through model operations.

use crate::{Converted, Report};
use kxewf::session::{PageSettings, Session};
use kxkxp::drawing::Drawing;
use kxkxp::file::{self, Item, Part, PinLabel, ProjectData, ProjectFile, SheetEntry, SheetFile, SheetHead};
use kxkxp::map;
use kxmodel::edit::{Appearance, Rgb, TextLook};
use kxmodel::{DevText, ElementId, Field, Graphic, Placement, Potential, Sheet, What};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

mod adapter;
mod cabinet;
pub mod companions;
mod form;
mod formbuild;
pub mod library;
mod list_templates;
mod lists;
mod loss;
mod plant;
mod project;
mod reader;
mod reread;
mod symbol;
mod template;
mod to_ewf;
mod twin;
mod wide;

pub use adapter::EwfAdapter;
pub use cabinet::{add_view, draw, draw_view};
pub use form::{form_def, form_sheet, open_form, read_form, save_form, write_form, FormOpen, FormRead};
pub use formbuild::{build_preset as build_form, bytes as form_bytes, ensure_default_form};
pub use kxewf::session::SymbolLookupFn;
pub use library::{read_library_symbol, symbol_lookup, write_library};
pub use list_templates::{template_page, templates};
pub use lists::{report_pdf, table_pages, table_pdf, PdfSheets};
pub use loss::{Loss, LossKind, LossList};
pub use project::{convert_project, devices_of, new_ewf_project, new_kxs_project, pages_of, set_sheet_paper};
pub use reader::{EwfForms, EwfSymbols};
pub use reread::{reread, resolve, Choice, Conflict, Reread, SheetChange, Taken};
pub use symbol::{definition_of, head_of, read_symbol, renumbered, same_symbol, symbol_prims, write_symbol, SymbolHead};
pub use template::{template_from_ewd, template_from_sheet, template_of, template_to_ewd};
pub use to_ewf::{folder_to_ewf, to_ewf};
pub use twin::{
    changed_sheets, hash_files, hash_twin, hash_twin_sheets, losses, open_sheet_twin, open_twin, record_prints, terminal_plan_stale, twin_path, write_back, write_back_with, EwfLink, Twin, TwinState,
    WriteBack, LINK_FILE,
};
pub use wide::{canonical_logo, logo_of, logo_rec, logo_same, received_of, received_rec, WidePrints};

/// Counts of things lost on a sheet, by German description.
#[derive(Default)]
struct Losses(BTreeMap<String, usize>);

impl Losses {
    fn add(&mut self, what: &str) {
        *self.0.entry(what.to_string()).or_default() += 1;
    }
}

fn look_of(t: Option<&TextLook>, size: f64, bold: bool, font: &str, align: Option<kxmodel::Align>) -> file::TextLook {
    let base = t.cloned().unwrap_or(TextLook { size, font: font.to_string(), bold, italic: false, color: Rgb::default(), align, turn: 0.0, line: 1.0, spacing: 0.0 });
    // size, weight, font and alignment as the model reads them, colour and italics from the drawing
    map::text_look_rec(&TextLook { size, bold, font: font.to_string(), align, ..base })
}

fn dev_look(t: &DevText, app: Option<&Appearance>) -> file::TextLook {
    look_of(app.and_then(|a| a.text.as_ref()), t.size, t.bold, &t.font, t.align)
}

fn stroke_of(app: Option<&Appearance>, width: f64) -> file::Stroke {
    let mut s = app.and_then(|a| a.stroke.clone()).unwrap_or_default();
    s.width = width;
    map::stroke_rec(&s)
}

/// The parts of a placed symbol, in drawing order.
fn parts(d: &Placement, side: &HashSet<ElementId>, links: &HashMap<ElementId, ElementId>, app: &dyn Fn(ElementId) -> Option<Appearance>) -> Vec<Part> {
    let (first, last) = (d.id, d.last());
    let mut out = Vec::new();
    for m in &d.members {
        let a = app(*m);
        let outline = a.as_ref().and_then(|a| a.outline);
        let text = d.texts.iter().find(|t| t.id == *m);
        let pin = d.pins.iter().find(|p| p.id == *m);
        let label = |t: &DevText| PinLabel { text: t.text.clone(), at: t.at, area: a.as_ref().and_then(|a| a.text_box), look: dev_look(t, a.as_ref()) };
        let part = if *m == d.symbol {
            Part::Symbol { id: m.as_u32(), outline }
        } else if let Some(p) = pin {
            Part::Pin { id: m.as_u32(), name: p.name.clone(), at: p.at, label: text.map(label), outline }
        } else if let Some(t) = text.filter(|t| t.field == Field::Point && t.at.is_some()) {
            Part::Port { id: m.as_u32(), at: t.at.unwrap_or_default(), side: side.contains(m), link: links.get(m).map(|l| l.as_u32()), label: Some(label(t)), outline }
        } else if let Some(t) = text {
            Part::Text { id: m.as_u32(), field: map::field_rec(&t.field), text: t.text.clone(), at: t.at, look: dev_look(t, a.as_ref()), outline }
        } else if *m == first || *m == last {
            Part::Frame { id: m.as_u32(), outline }
        } else {
            Part::Other { id: m.as_u32(), outline }
        };
        out.push(part);
    }
    out
}

/// Device `d` as the project keeps it; `pose` is how it stands against the definition of its symbol.
fn device(
    d: &Placement,
    locked: bool,
    user_lock: bool,
    pose: (u8, bool),
    side: &HashSet<ElementId>,
    links: &HashMap<ElementId, ElementId>,
    app: &dyn Fn(ElementId) -> Option<Appearance>,
) -> file::Device {
    file::Device {
        id: d.id.as_u32(),
        placement: d.placement.map(|p| p.as_i64()),
        master: d.master.map(|p| p.as_i64()),
        symbol: kxmodel::scale::scaled_name(&d.symbol_name, d.scale),
        article: d.article.clone(),
        class: map::class_rec(d.class),
        role: map::role_rec(d.role),
        family: d.family.as_str().to_string(),
        at: d.at,
        turn: pose.0,
        mirror: pose.1,
        outline: d.bbox,
        frame: d.frame,
        locked,
        user_lock,
        parts: parts(d, side, links, app),
    }
}

/// Ports of the pass-through points and the second sides of terminals on a sheet, as the nets read them.
fn ports(doc: &kxewf::doc::Doc) -> (HashSet<ElementId>, HashMap<ElementId, ElementId>) {
    let g = kxewf::session::nets::page_graph(doc);
    let side: HashSet<ElementId> = g.pins.values().flatten().filter(|p| p.side).map(|p| p.obj).collect();
    let mut links = HashMap::new();
    for (a, b) in &g.links {
        if let (Some(x), Some(y)) = (g.ports.get(a), g.ports.get(b)) {
            links.insert(*x, *y);
            links.insert(*y, *x);
        }
    }
    (side, links)
}

/// A placed symbol whose pose is asked for.
enum Posed<'a> {
    Device(&'a Placement),
    Graphic(&'a Graphic),
}

/// How a placed symbol stands against the definition of its symbol; `None` when its drawing is no turn of it.
type PoseFn<'a> = dyn Fn(Posed) -> Option<(u8, bool)> + 'a;

/// The elements of one sheet. A potential that does not follow from the interruption points of its net is put on the
/// first wire piece of the net; `potentials` collects those, `named` the names of all.
fn sheet_items(
    m: &Sheet,
    doc: &kxewf::doc::Doc,
    app: &dyn Fn(ElementId) -> Option<Appearance>,
    pose: &PoseFn,
    potentials: &mut Vec<Potential>,
    named: &mut HashSet<String>,
    lost: &mut Losses,
) -> Vec<Item> {
    let (side, links) = ports(doc);
    let mut items = Vec::new();
    for (d, locked) in m.devices.iter().map(|d| (d, false)).chain(m.locked_devices.iter().map(|d| (d, true))) {
        let pose = pose(Posed::Device(d)).unwrap_or_else(|| {
            lost.add("Symbol, dessen Zeichnung keine Drehung seiner Definition ist");
            (0, false)
        });
        items.push(Item::Device(device(d, locked, !locked && m.user_locked.contains(&d.id), pose, &side, &links, app)));
    }
    let in_device: HashSet<ElementId> = m.devices.iter().chain(&m.locked_devices).flat_map(|d| d.members.iter().copied()).collect();
    let part: HashMap<ElementId, u32> = form_parts(m).into_iter().enumerate().map(|(k, id)| (id, k as u32)).collect();
    let mut net_potential: HashMap<ElementId, u32> = HashMap::new();
    let derived = m.break_potentials();
    for (net, derived) in m.nets.iter().zip(derived) {
        if let Some(p) = &net.potential {
            named.insert(p.name.value.clone());
        }
        if net.potential == derived {
            continue;
        }
        let (Some(p), Some(first)) = (&net.potential, net.wires.first()) else {
            if net.potential.is_some() {
                lost.add("Potential eines Netzes ohne Leitung");
            }
            continue;
        };
        let id = match potentials.iter().position(|x| x == p) {
            Some(i) => i as u32 + 1,
            None => {
                potentials.push(p.clone());
                potentials.len() as u32
            }
        };
        net_potential.insert(*first, id);
    }
    let conductor_attrs: HashMap<ElementId, &kxmodel::ConductorAttrs> = m.conductors.iter().map(|c| (c.id, &c.attrs)).collect();
    for (pos, id) in m.order.iter().enumerate() {
        if in_device.contains(id) {
            continue;
        }
        let n = id.as_u32();
        let a = app(*id);
        let outline = a.as_ref().and_then(|a| a.outline);
        let user_lock = m.user_locked.contains(id);
        let table = m.tables.iter().find(|t| t.id == *id);
        let item = match (&m.what[pos], table) {
            (What::Form, Some(t)) | (What::Table, Some(t)) => {
                Item::Table { id: n, table: map::table_kind_rec(t.kind), first: t.first, rows: t.rows, filled: t.filled, place: t.place.clone(), locked: m.what[pos] == What::Form, outline }
            }
            (What::Form, None) => {
                let f = m.form_items.iter().find(|f| f.id == *id);
                Item::Form {
                    id: n,
                    form: f.map(|f| map::form_kind_rec(&f.kind)).unwrap_or(file::FormKind::Other),
                    part: part.get(id).copied(),
                    text: f.and_then(|f| f.text.clone()),
                    outline,
                    look: None,
                }
            }
            (What::Wire(i), _) => {
                let w = &m.wires[*i];
                Item::Wire {
                    id: n,
                    a: w.a,
                    b: w.b,
                    stroke: stroke_of(a.as_ref(), w.width),
                    potential: net_potential.get(id).copied(),
                    conductor: conductor_attrs.get(id).and_then(|c| map::conductor_rec(c)),
                    user_lock,
                }
            }
            (What::Line(i), _) => {
                let s = &m.shapes[*i];
                let (from, to) = s.ends.unwrap_or_default();
                let width = a.as_ref().and_then(|a| a.stroke.as_ref()).map(|s| s.width).unwrap_or(0.0);
                Item::Line { id: n, a: from, b: to, stroke: stroke_of(a.as_ref(), width), outline: s.bbox, user_lock }
            }
            (What::Junction(i), _) => Item::Junction { id: n, at: m.junctions[*i].at, user_lock },
            (What::Graphic(i), _) => {
                let g = &m.graphics[*i];
                let (turn, mirror) = pose(Posed::Graphic(g)).unwrap_or_else(|| {
                    lost.add("Symbol, dessen Zeichnung keine Drehung seiner Definition ist");
                    (0, false)
                });
                Item::Graphic { id: n, symbol: g.symbol_name.clone(), at: g.at, turn, mirror, frame: g.frame, user_lock }
            }
            (What::Text(i), _) => {
                let t = &m.texts[*i];
                let drawn = a.as_ref().and_then(|a| a.text.as_ref());
                Item::Text {
                    id: n,
                    at: t.at,
                    text: t.text.clone(),
                    look: look_of(drawn, t.size, t.bold, &t.font, drawn.and_then(|d| d.align)),
                    area: a.as_ref().and_then(|a| a.text_box),
                    placement: t.placement.map(|p| p.as_i64()),
                    user_lock,
                }
            }
            (What::Loose(i), _) => {
                let t = &m.loose_texts[*i];
                Item::DeviceText {
                    id: n,
                    field: map::field_rec(&t.field),
                    text: t.text.clone(),
                    at: t.at,
                    look: dev_look(t, a.as_ref()),
                    area: a.as_ref().and_then(|a| a.text_box),
                    placement: t.placement.map(|p| p.as_i64()),
                    user_lock,
                }
            }
            (What::Shape(i), _) => {
                let s = &m.shapes[*i];
                let figure = match (&s.kind, a.as_ref().and_then(|a| a.figure.as_ref())) {
                    (kxmodel::ShapeKind::Poly, _) => Some(file::Figure::Polygon { points: s.points.clone() }),
                    (kxmodel::ShapeKind::Arrow, _) => s.ends.map(|(from, to)| file::Figure::Arrow { from, to }),
                    (_, f) => f.map(map::figure_rec),
                };
                match figure {
                    Some(figure) => {
                        let width = a.as_ref().and_then(|a| a.stroke.as_ref()).map(|s| s.width).unwrap_or(0.0);
                        let fill = a.as_ref().map(|a| map::fill_rec(a.fill)).unwrap_or(file::Fill::None);
                        // the model counts a figure as filled exactly when the file says so
                        let fill = match (s.filled, fill) {
                            (false, _) => file::Fill::None,
                            (true, file::Fill::None) => file::Fill::Paper,
                            (true, f) => f,
                        };
                        Item::Shape { id: n, figure, stroke: stroke_of(a.as_ref(), width), fill, fill_color: None, outline: s.bbox, user_lock }
                    }
                    None => {
                        lost.add(match s.kind {
                            kxmodel::ShapeKind::Arc => "Bogen, der kein Viertelkreis ist",
                            _ => "Figur ohne lesbare Form",
                        });
                        Item::Other { id: n }
                    }
                }
            }
            (What::Device { .. }, _) | (What::Table, None) | (What::Other, _) => {
                if m.what[pos] == What::Other {
                    lost.add("Element ohne Typ (z. B. Gruppe ohne Symbol)");
                }
                Item::Other { id: n }
            }
        };
        items.push(item);
    }
    items
}

/// The elements of a sheet that are parts of its form (not tables, not in a locked device), in drawing order.
fn form_parts(m: &Sheet) -> Vec<ElementId> {
    let in_device: HashSet<ElementId> = m.locked_devices.iter().flat_map(|d| d.members.iter().copied()).collect();
    m.order.iter().zip(&m.what).filter(|(id, w)| **w == What::Form && !in_device.contains(id) && !m.tables.iter().any(|t| t.id == **id)).map(|(id, _)| *id).collect()
}

/// The form of a sheet as the project keeps it, named after the paper format; `None` when the sheet has none.
fn form_rec(m: &Sheet, doc: &kxewf::doc::Doc, name: &str) -> Option<file::FormRec> {
    let parts = form_parts(m);
    let body = kxewf::formdef::form_definition(doc, &parts);
    let name = if name.trim().is_empty() { "Formular" } else { name.trim() };
    (!parts.is_empty()).then(|| file::FormRec { name: name.to_string(), format: "ewf".into(), body: body.iter().map(|b| *b as char).collect(), list_areas: Vec::new() })
}

fn sheet_head(m: &Sheet, number: i64, settings: PageSettings, created: String) -> SheetHead {
    SheetHead {
        id: m.id.as_u32(),
        number,
        next_id: m.next_id.as_u32(),
        header: map::header_rec(&m.header),
        kind: map::known_rec(&m.kind, |k| map::sheet_kind_rec(*k)),
        terminal_line_pt: m.terminal_line.as_ref().map(|k| map::known_rec(k, |x| *x)),
        bands: m.bands.as_ref().map(|k| map::known_rec(k, map::bands_rec)),
        wire_origin: map::origin_rec(m.wire_origin),
        plant: settings.anl,
        place: settings.ort,
        title: settings.title,
        index: settings.idx,
        created,
        form: None,
        order: m.order.iter().map(|i| i.as_u32()).collect(),
    }
}

/// The definition of the symbol of device `d` as the project keeps it: a definition, or the EWF symbol file as it is when
/// the model has no definition for it; `None` if its drawing is not readable.
fn symbol_rec(doc: &kxewf::doc::Doc, d: &Placement) -> Option<file::SymbolRec> {
    let body = kxewf::symio::symbol_definition(doc, d)?;
    let library = kxewf::symio::device_symbol(doc, d).map(|(lib, _)| lib).filter(|l| !l.is_empty());
    // a symbol drawn at another size is a definition of its own
    let name = kxmodel::scale::scaled_name(&d.symbol_name, d.scale);
    Some(match read_symbol(&body) {
        Ok(def) => file::SymbolRec::of(&name, library, def),
        Err(_) => file::SymbolRec::ewf(&name, library, &body),
    })
}

/// The pose of a placed symbol against the definition `defs` keeps of its symbol: the plain one when it has none.
fn posed(doc: &kxewf::doc::Doc, defs: &HashMap<&str, kxewf::library::SymbolFile>, p: Posed) -> Option<(u8, bool)> {
    match p {
        Posed::Device(d) => defs.get(kxmodel::scale::scaled_name(&d.symbol_name, d.scale).as_str()).map_or(Some((0, false)), |def| kxewf::symio::placed_pose(doc, d, def)),
        Posed::Graphic(g) => defs.get(g.symbol_name.as_str()).map_or(Some((0, false)), |def| kxewf::symio::graphic_pose(doc, g, def)),
    }
}

/// The definition of the symbol of graphic `g` as the project keeps it, like [`symbol_rec`]; `None` if its drawing is not
/// readable.
fn graphic_rec(doc: &kxewf::doc::Doc, g: &Graphic) -> Option<file::SymbolRec> {
    let body = kxewf::symio::graphic_definition(doc, g)?;
    let library = kxewf::symio::graphic_symbol(doc, g).map(|(lib, _)| lib).filter(|l| !l.is_empty());
    Some(match read_symbol(&body) {
        Ok(def) => file::SymbolRec::of(&g.symbol_name, library, def),
        Err(_) => file::SymbolRec::ewf(&g.symbol_name, library, &body),
    })
}

/// The definition of every symbol in use, by name, from its first placement.
fn symbols(s: &mut Session, pages: &[i64], lost: &mut Losses) -> Vec<file::SymbolRec> {
    let mut out: BTreeMap<String, file::SymbolRec> = BTreeMap::new();
    for page in pages {
        let (Some(doc), Some(m)) = (s.doc(*page), s.model(*page)) else { continue };
        for d in m.devices.iter().chain(&m.locked_devices) {
            let name = kxmodel::scale::scaled_name(&d.symbol_name, d.scale);
            if d.symbol_name.is_empty() || out.contains_key(&name) {
                continue;
            }
            match symbol_rec(doc, d) {
                Some(r) => {
                    out.insert(name, r);
                }
                None => lost.add("Symbol ohne lesbare Zeichnung"),
            }
        }
    }
    for page in pages {
        let (Some(doc), Some(m)) = (s.doc(*page), s.model(*page)) else { continue };
        for g in &m.graphics {
            if g.symbol_name.is_empty() || out.contains_key(&g.symbol_name) {
                continue;
            }
            match graphic_rec(doc, g) {
                Some(r) => {
                    out.insert(g.symbol_name.clone(), r);
                }
                None => lost.add("Symbol ohne lesbare Zeichnung"),
            }
        }
    }
    // the housing of a cabinet view is no device: the libraries have its drawing
    let devs = s.devices();
    for view in &s.cabinets().views {
        let Some(name) = devs.placement(view.housing).map(|p| p.symbol.clone()).filter(|n| !n.is_empty() && !out.contains_key(n)) else { continue };
        let file = s.symbol_lookup.as_ref().and_then(|find| find(&name));
        match file.map(|f| kxewf::symdef::definition_of(&f)) {
            Some(Ok(def)) => {
                out.insert(name.clone(), file::SymbolRec::of(&name, None, def));
            }
            _ => lost.add("Gehäuse einer Schaltschrank-Ansicht ohne lesbare Symbolzeichnung"),
        }
    }
    out.into_values().collect()
}

/// A placement of the register as the project keeps it, on sheet `sheet`.
fn placement_rec(p: &kxmodel::PlacementInfo, sheet: u32) -> file::PlacementRec {
    file::PlacementRec {
        id: p.id.as_i64(),
        device: p.device.map(|d| d.as_i64()),
        cable: p.cable.map(|c| c.as_i64()),
        sheet,
        location: p.location.clone(),
        class: map::class_rec(p.class),
        role: map::role_rec(p.role),
        letter: p.letter.clone(),
        symbol: p.symbol.clone(),
        title: p.name.clone(),
        article: p.article.clone(),
        pins: p.pins.clone(),
        master: p.master.map(|m| m.as_i64()),
        partner: p.partner.map(|m| m.as_i64()),
        card: p.card.map(|m| m.as_i64()),
        slots: p.slots.iter().map(|(kind, pl)| file::Slot { kind: kind.clone(), placement: pl.map(|x| x.as_i64()) }).collect(),
        texts: p.texts.iter().map(|(number, text)| file::NumberedText { number: *number, text: text.clone() }).collect(),
        terminal: p.terminal.as_ref().map(|k| map::known_rec(k, |t| map::terminal_rec(*t))),
        channel: p.channel.as_ref().map(map::channel_rec),
    }
}

/// The register of devices, cables and placements as records; placements name their sheet by id.
type Records = (Vec<file::DeviceRec>, Vec<file::CableRec>, Vec<file::PlacementRec>);

/// The device register as records; placements name their sheet by id.
/// What the project file next to the schematic keeps of the devices comes along.
fn register(s: &Session, numbers: &HashMap<i64, u32>, kp: Option<&kxsdk::api::project::sidecar::KProject>) -> Records {
    let reg = s.devices();
    let devices = reg
        .devices()
        .iter()
        .map(|d| file::DeviceRec {
            id: d.id.as_i64(),
            tag: d.tag.clone(),
            class: map::class_rec(d.class),
            plant: d.plant.clone(),
            place: d.place.clone(),
            attrs: kp.map(|k| map::attrs_rec(&k.attrs_of(d.id))).unwrap_or_default(),
        })
        .collect();
    let cables = reg.cables().iter().map(map::cable_rec).collect();
    let placements = reg.placements().iter().map(|p| placement_rec(p, numbers.get(&p.page).copied().unwrap_or(0))).collect();
    (devices, cables, placements)
}

/// The project name without the extension of its folder.
fn project_name(s: &Session) -> String {
    let t = s.title();
    match t.rsplit_once('.') {
        Some((name, ext)) if ext.eq_ignore_ascii_case("ewf") => name.to_string(),
        _ => t,
    }
}

/// The whole project in the kloxy format, with the project records of the project file next to it. Every sheet is read.
pub fn to_kloxy(s: &mut Session) -> Converted {
    let kp = companions::plant_file(s);
    to_kloxy_with(s, kp.as_ref())
}

/// [`to_kloxy`] with the project records `kp` instead of the project file: those of an open project, saved or not.
pub fn to_kloxy_with(s: &mut Session, kp: Option<&kxsdk::api::project::sidecar::KProject>) -> Converted {
    let pages = s.page_nums();
    for p in &pages {
        let _ = s.ensure_loaded(*p);
    }
    let mut lost = Losses::default();
    let mut potentials: Vec<Potential> = Vec::new();
    let mut named = HashSet::new();
    let mut sheets = Vec::new();
    let mut entries = Vec::new();
    let mut numbers = HashMap::new();
    let mut forms = Vec::new();
    let symbols = symbols(s, &pages, &mut lost);
    let defs: HashMap<&str, kxewf::library::SymbolFile> = symbols.iter().filter_map(|r| Some((r.name.as_str(), kxewf::session::store::read_symbol(&r.definition()?).ok()?))).collect();
    for page in &pages {
        let (Some(doc), Some(m)) = (s.doc(*page), s.model(*page)) else { continue };
        let looks = s.appearances(*page);
        let app = |id: ElementId| looks.get(&id).cloned();
        let pose = |p: Posed| posed(doc, &defs, p);
        let items = sheet_items(&m, doc, &app, &pose, &mut potentials, &mut named, &mut lost);
        entries.push(SheetEntry { id: m.id.as_u32(), number: *page });
        numbers.insert(*page, m.id.as_u32());
        let settings = s.page_settings(*page).unwrap_or_default();
        let mut head = sheet_head(&m, *page, settings, s.page_created(*page).unwrap_or_default());
        // the person's choice of the kind is set, not estimated
        if let Some(kind) = s.sheet_kind_override.get(page) {
            head.kind = map::known_rec(&kxmodel::Known::set(*kind), |k| map::sheet_kind_rec(*k));
        }
        head.form = form_rec(&m, doc, &m.header.format).map(|f| f.keep(&mut forms));
        sheets.push(SheetFile { head, items });
    }
    let (devices, cables, placements) = register(s, &numbers, kp);
    let potentials: Vec<file::PotentialRec> = potentials.iter().enumerate().map(|(i, p)| map::potential_rec(i as u32 + 1, p)).collect();
    let project = ProjectFile {
        format: file::FORMAT.into(),
        version: file::VERSION,
        name: project_name(s),
        next_sheet: entries.iter().map(|e| e.id).max().unwrap_or(0) + 1,
        next_placement: placements.iter().map(|p| p.id).max().unwrap_or(0) + 1,
        next_device: devices.iter().map(|d| d.id).chain(cables.iter().map(|c| c.id)).max().unwrap_or(0) + 1,
        next_potential: potentials.len() as u32 + 1,
        sheets: entries,
        tag_rule: file::TagRule { prefix: s.tag_format().prefix, upper: s.tag_format().upper },
        path_tags: kxsdk::api::pathtags::ewf_settings(&s.tag_format().mode, kp),
        texts: s.project_header(),
        levels: kp.map(wide::levels_rec).unwrap_or_default(),
        tag_profile: kp.map(|k| k.tag_profile.clone()).unwrap_or_default(),
        attributes: kp.map(wide::attributes_rec),
        received: kp.and_then(wide::received_rec),
        logo: s.logo().as_ref().map(wide::logo_rec),
        plc: kp.and_then(wide::plc_rec),
        generated: None,
        tables: kp
            .map(|k| k.table_pages.iter().map(|(key, nums)| (key.clone(), nums.iter().filter_map(|n| numbers.get(n).copied()).collect::<Vec<u32>>())).filter(|(_, v)| !v.is_empty()).collect())
            .unwrap_or_default(),
        cabinets: Some(s.cabinets()).filter(|c| !c.is_empty()),
        header: wide::ewf_header(s),
        settings: kp.map(|k| k.settings.clone()).unwrap_or_default(),
    };
    let mut notes: Vec<String> = lost.0.iter().map(|(what, n)| format!("{n} × {what}: als Element ohne Typ behalten")).collect();
    if sheets.iter().any(|f| f.head.wire_origin == file::Origin::Estimated) {
        notes.push("Leitungen und Linien nach Strichstärke unterschieden (geschätzt)".into());
    }
    let report = Report { sheets: sheets.len(), elements: sheets.iter().map(|f| f.head.order.len()).sum(), devices: devices.len(), symbols: symbols.len(), potentials: named.len(), notes };
    let plant = kp.map(|k| k.plant.clone()).unwrap_or_default();
    Converted {
        data: ProjectData {
            project,
            devices,
            cables,
            placements,
            potentials,
            symbols,
            forms,
            plant,
            checks: kp.map(|k| k.checks.clone()).unwrap_or_default(),
            objects: kp.map(|k| k.objects.clone()).unwrap_or_default(),
        },
        sheets,
        report,
    }
}

/// The elements `ids` of sheet `page` as a drawing ([`kxkxp::drawing::Drawing::of`]), read as the conversion reads the
/// sheet; `None` when the sheet is not there.
pub fn capture(s: &mut Session, page: i64, ids: &[ElementId]) -> Option<Drawing> {
    s.ensure_loaded(page).ok()?;
    // a symbol is defined by its first placement in the project, as the conversion keeps it
    let pages = s.page_nums();
    for p in &pages {
        let _ = s.ensure_loaded(*p);
    }
    let mut lost = Losses::default();
    let mut symbols = symbols(s, &pages, &mut lost);
    let defs: HashMap<&str, kxewf::library::SymbolFile> = symbols.iter().filter_map(|r| Some((r.name.as_str(), kxewf::session::store::read_symbol(&r.definition()?).ok()?))).collect();
    let (doc, m) = (s.doc(page)?, s.model(page)?);
    let looks = s.appearances(page);
    let app = |id: ElementId| looks.get(&id).cloned();
    let pose = |p: Posed| posed(doc, &defs, p);
    let items = sheet_items(&m, doc, &app, &pose, &mut Vec::new(), &mut HashSet::new(), &mut lost);
    let f = SheetFile { head: sheet_head(&m, page, PageSettings::default(), String::new()), items };
    let (devices, cables, placements) = register(s, &HashMap::from([(page, m.id.as_u32())]), None);
    let used: HashSet<String> = m.devices.iter().map(|d| kxmodel::scale::scaled_name(&d.symbol_name, d.scale)).chain(m.graphics.iter().map(|g| g.symbol_name.clone())).collect();
    symbols.retain(|r| used.contains(&r.name));
    let project = ProjectFile {
        format: file::FORMAT.into(),
        version: file::VERSION,
        name: String::new(),
        next_sheet: 0,
        next_placement: 0,
        next_device: 0,
        next_potential: 0,
        sheets: Vec::new(),
        tag_rule: file::TagRule { prefix: s.tag_format().prefix, upper: s.tag_format().upper },
        path_tags: None,
        texts: Default::default(),
        levels: Default::default(),
        tag_profile: String::new(),
        attributes: None,
        received: None,
        logo: None,
        plc: None,
        generated: None,
        tables: Default::default(),
        cabinets: None,
        header: None,
        settings: Default::default(),
    };
    Some(Drawing::of(
        &f,
        &ProjectData { project, devices, cables, placements, potentials: Vec::new(), symbols, forms: Vec::new(), plant: Default::default(), checks: Default::default(), objects: String::new() },
        ids,
    ))
}

/// A saved `.ewd` macro (or any single document) as a drawing: everything in it that is not the form.
pub fn macro_drawing(path: &Path) -> Result<Drawing, String> {
    let mut s = Session::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let page = *s.page_nums().first().ok_or("Das Makro hat kein Blatt.")?;
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let m = s.model(page).ok_or("Das Makro hat kein Blatt.")?;
    let ids: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.form.contains(id)).collect();
    let mut d = capture(&mut s, page, &ids).ok_or_else(|| "Das Makro lässt sich nicht lesen.".to_string())?;
    // a single document has no register of the project: the devices are read off the sheet
    let (devices, cables, placements) = macro_register(&m, &d);
    d.devices = devices;
    d.cables = cables;
    d.placements = placements;
    Ok(d)
}

/// The register records of the devices and cables on a sheet that stands alone: a device or cable is its main symbol,
/// its parts follow the tag of their main.
fn macro_register(m: &Sheet, d: &Drawing) -> Records {
    let wanted: HashSet<i64> = d.items.iter().filter_map(|i| if let Item::Device(x) = i { x.placement } else { None }).collect();
    let by_id: HashMap<i64, &Placement> = m.devices.iter().filter_map(|p| Some((p.placement?.as_i64(), p))).collect();
    let main_of = |p: &Placement| p.master.map(|x| x.as_i64()).filter(|x| by_id.contains_key(x)).or_else(|| p.placement.map(|x| x.as_i64()));
    let mut devices: Vec<file::DeviceRec> = Vec::new();
    let mut cables: Vec<file::CableRec> = Vec::new();
    let mut placements = Vec::new();
    for (id, p) in by_id.iter().filter(|(id, _)| wanted.contains(id)) {
        let main = main_of(p).unwrap_or(*id);
        // the register keeps a tag without its prefix
        let tag = by_id.get(&main).map(|x| x.tag().trim_start_matches('-').to_string()).unwrap_or_default();
        let is_cable = p.class == kxmodel::Class::Cable;
        if !tag.is_empty() && is_cable && !cables.iter().any(|x| x.id == main) {
            cables.push(file::CableRec { id: main, tag, ..Default::default() });
        } else if !tag.is_empty() && !is_cable && !devices.iter().any(|x| x.id == main) {
            devices.push(file::DeviceRec { id: main, tag, class: map::class_rec(p.class), plant: String::new(), place: String::new(), attrs: Default::default() });
        }
        placements.push(file::PlacementRec {
            id: *id,
            device: devices.iter().any(|x| x.id == main).then_some(main),
            cable: cables.iter().any(|x| x.id == main).then_some(main),
            sheet: 0,
            location: String::new(),
            class: map::class_rec(p.class),
            role: map::role_rec(p.role),
            letter: String::new(),
            symbol: p.symbol_name.clone(),
            title: String::new(),
            article: p.article.clone(),
            pins: p.pins.iter().map(|x| x.name.clone()).collect(),
            master: p.master.map(|x| x.as_i64()),
            partner: None,
            card: None,
            slots: Vec::new(),
            texts: Vec::new(),
            terminal: None,
            channel: None,
        });
    }
    devices.sort_by_key(|x| x.id);
    cables.sort_by_key(|x| x.id);
    placements.sort_by_key(|x| x.id);
    (devices, cables, placements)
}

/// Is `dir` a kloxy schematic folder (it has a `project.json`)?
pub fn is_kxs(dir: &Path) -> bool {
    dir.join(kxkxp::io::PROJECT).is_file()
}

/// The kloxy schematic at `dir` opened for work, brought to the current version: every sheet read, symbols found in `lookup`'s libraries and drawn from
/// the kept definitions, forms read and drawn as EWF does, wires that follow a move routed.
pub fn open_kxs(dir: &Path, lookup: Option<kxewf::session::SymbolLookupFn>) -> Result<kxkxp::store::Project, String> {
    let mut folder = kxkxp::Folder::open(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    // a project of version 1 keeps EWF symbol files: they become definitions now, the next save writes them
    kxkxp::upgrade::symbols_of_v2(&mut folder.data, &read_symbol);
    kxkxp::upgrade::locks_of_v3(&mut folder.data);
    let mut p = kxkxp::store::Project::new(folder);
    p.load_all().map_err(|e| format!("{}: {e}", dir.display()))?;
    p.set_symbols(Some(std::sync::Arc::new(EwfSymbols::new(lookup))));
    p.set_forms(Some(std::sync::Arc::new(EwfForms)));
    p.set_router(Some(std::sync::Arc::new(kxsdk::api::wiring::follow::Routing)));
    Ok(p)
}

/// Converts the project and writes it as a `.kxs` folder at `dir`, which must not exist yet.
pub fn write_kxs(s: &mut Session, dir: &Path) -> Result<Report, String> {
    let kp = companions::plant_file(s);
    write_kxs_with(s, kp.as_ref(), dir)
}

/// [`write_kxs`] with the project records `kp` instead of the project file.
pub fn write_kxs_with(s: &mut Session, kp: Option<&kxsdk::api::project::sidecar::KProject>, dir: &Path) -> Result<Report, String> {
    if dir.exists() {
        return Err(format!("{} gibt es schon.", dir.display()));
    }
    let c = to_kloxy_with(s, kp);
    let mut folder = kxkxp::Folder::create(dir, c.data);
    for sheet in c.sheets {
        folder.put_sheet(sheet);
    }
    folder.save().map_err(|e| format!("Das KXS-Schema liess sich nicht schreiben: {e}"))?;
    Ok(c.report)
}
