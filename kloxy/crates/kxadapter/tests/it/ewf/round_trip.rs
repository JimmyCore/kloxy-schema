//! An EWF project converted to kloxy, written back as a new EWF project and converted to kloxy again reads the same,
//! sheet by sheet: devices, wires, junctions, free texts and shapes, the device register, the titles of the sheets.
//! Element ids and the form (frame, title block) are not compared: ids are made new, the form comes from the company.
//!
//! Four differences remain and are accepted, each named here and in the report of `to_ewf`:
//! - the frame object of a device group and the box around the group (`outline` of the device): EWF stores them from the
//!   moment the group is made, and they differ by a few points once its texts are set
//! - the width of the frame of a text (`outline` of a part): EWF fits it to the text when it is set; the original often
//!   keeps the width of the symbol. The edge the text is justified on stays, so the drawing is the same
//! - text alignment that the original does not state reads as left once the text was placed
//! - a part symbol (a further terminal) that has no main symbol in the original is hung on the nearest main symbol to its
//!   left by EWF when it is placed

use super::open;
use kxadapter::ewf as convert;
use kxkxp::file::{Item, ProjectData, SheetFile};
use kxmodel::Sheet;
use serde_json::Value;
use std::collections::HashMap;

fn r(x: f64) -> String {
    format!("{:.1}", (x * 10.0).round() / 10.0 + 0.0)
}

fn pt(p: kxmodel::P) -> String {
    format!("({},{})", r(p[0]), r(p[1]))
}

fn rect(b: Option<kxmodel::Rect>) -> String {
    b.map(|b| format!("[{},{},{},{}]", r(b[0]), r(b[1]), r(b[2]), r(b[3]))).unwrap_or_default()
}

/// The corner of a text box; only its height where the text is justified right or centred (the width is fitted).
fn corner(a: kxmodel::P, align: Option<kxmodel::Align>) -> String {
    match align {
        Some(kxmodel::Align::Right | kxmodel::Align::Center) => format!("(_,{})", r(a[1])),
        _ => pt(a),
    }
}

/// What a sheet shows, by kind, read from the model: no ids, no form.
#[derive(Debug, Default)]
struct Digest {
    devices: Vec<String>,
    wires: Vec<String>,
    junctions: Vec<String>,
    texts: Vec<String>,
    shapes: Vec<String>,
    /// what the geometry makes of the sheet
    nets: Vec<String>,
}

fn digest(m: &Sheet) -> Digest {
    let devices = m
        .devices
        .iter()
        .map(|d| {
            let pins: Vec<String> = d.pins.iter().map(|p| format!("{}@{}", p.name, pt(p.at))).collect();
            let texts: Vec<String> =
                d.texts.iter().map(|t| format!("{:?}={:?}@{} size={} bold={} font={}", t.field, t.text, t.at.map(|a| corner(a, t.align)).unwrap_or_default(), r(t.size), t.bold, t.font)).collect();
            format!(
                "{} sym={} scale={} article={:?} {:?}/{:?} at={} frame={} pins=[{}] texts=[{}]",
                d.tag(),
                d.symbol_name,
                d.scale,
                d.article,
                d.class,
                d.role,
                pt(d.at),
                rect(d.frame),
                pins.join(" "),
                texts.join(" ")
            )
        })
        .collect();
    let wires = m.wires.iter().map(|w| format!("{}-{} w={}", pt(w.a), pt(w.b), r(w.width))).collect();
    let junctions = m.junctions.iter().map(|j| pt(j.at)).collect();
    let texts = m.texts.iter().map(|t| format!("{:?}@{} size={} bold={} font={}", t.text, pt(t.at), r(t.size), t.bold, t.font)).collect();
    let shapes = m
        .shapes
        .iter()
        .map(|s| format!("{:?} box={} ends={:?} points={} filled={}", s.kind, rect(s.bbox), s.ends.map(|(a, b)| (pt(a), pt(b))), s.points.iter().map(|p| pt(*p)).collect::<String>(), s.filled))
        .collect();
    let nets = vec![
        format!("{} nets, {} conductors", m.nets.len(), m.conductors.len()),
        format!("kind {:?}, terminal line {:?}, bands {:?}", m.kind.value, m.terminal_line.as_ref().map(|k| k.value), m.bands.as_ref().map(|k| (k.value.cable, k.value.device))),
    ];
    Digest { devices, wires, junctions, texts, shapes, nets }
}

/// The lines that differ between two lists, each with its number.
fn list_diff(name: &str, a: &[String], b: &[String], out: &mut Vec<String>) {
    if a == b {
        return;
    }
    let n = a.len().max(b.len());
    let wrong: Vec<String> = (0..n).filter(|i| a.get(*i) != b.get(*i)).take(3).map(|i| format!("  [{i}] first  {:?}\n       second {:?}", a.get(i), b.get(i))).collect();
    out.push(format!("{name} ({} / {}):\n{}", a.len(), b.len(), wrong.join("\n")));
}

fn differences(a: &Sheet, b: &Sheet) -> Vec<String> {
    let (x, y) = (digest(a), digest(b));
    let mut out = Vec::new();
    list_diff("devices", &x.devices, &y.devices, &mut out);
    list_diff("wires", &x.wires, &y.wires, &mut out);
    list_diff("junctions", &x.junctions, &y.junctions, &mut out);
    list_diff("texts", &x.texts, &y.texts, &mut out);
    list_diff("shapes", &x.shapes, &y.shapes, &mut out);
    list_diff("nets", &x.nets, &y.nets, &mut out);
    out
}

fn model(f: &SheetFile, data: &ProjectData) -> Sheet {
    kxkxp::model::sheet(f, data)
}

/// The alignment of the text of this value; left where the original does not say.
fn align(look: Option<&Value>) -> &str {
    look.and_then(|l| l.get("align")).and_then(Value::as_str).unwrap_or("left")
}

/// Numbers rounded to 0.1 pt, the keys that name ids of the project removed, and unstated alignments read as left.
fn plain(v: &mut Value) {
    match v {
        Value::Object(o) => {
            for k in ["id", "link", "placement", "master", "potential"] {
                o.remove(k);
            }
            if let Some(Value::Object(look)) = o.get_mut("look") {
                look.entry("align").or_insert(Value::from("left"));
            }
            o.values_mut().for_each(plain);
        }
        Value::Array(a) => a.iter_mut().for_each(plain),
        Value::Number(n) => {
            if let Some(x) = n.as_f64() {
                *v = serde_json::json!((x * 10.0).round() / 10.0 + 0.0);
            }
        }
        _ => {}
    }
}

/// Levels the accepted differences of a device: the group frame and the box around the group go; the frame of a text
/// keeps bottom, top and the edge the text is justified on (the middle for a centred one), but not its width.
fn accept(v: &mut Value) {
    if v["type"] != "device" {
        return;
    }
    v["outline"] = Value::Null;
    for p in v["parts"].as_array_mut().into_iter().flatten() {
        if p["part"] == "frame" {
            p["outline"] = Value::Null;
            continue;
        }
        let side = align(p.get("look").or_else(|| p.get("label").and_then(|l| l.get("look")))).to_string();
        let text = p["part"] == "text";
        if let Some(o) = p.get_mut("outline").and_then(Value::as_array_mut).filter(|o| o.len() == 4) {
            match side.as_str() {
                "right" => o[0] = Value::Null,
                "center" => {
                    let mid = (o[0].as_f64().unwrap_or(0.0) + o[2].as_f64().unwrap_or(0.0)) / 2.0;
                    o[0] = Value::Null;
                    o[2] = serde_json::json!((mid * 10.0).round() / 10.0 + 0.0);
                }
                _ => o[2] = Value::Null,
            }
        }
        // the corner of a justified text moves with its width
        if text && side != "left" {
            if let Some(a) = p.get_mut("at").and_then(Value::as_array_mut).filter(|a| a.len() == 2) {
                a[0] = Value::Null;
            }
        }
    }
}

/// The paths at which two values differ, with both values.
fn value_diff(path: &str, a: &Value, b: &Value, out: &mut Vec<String>) {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => {
            for k in x.keys().chain(y.keys().filter(|k| !x.contains_key(*k))) {
                value_diff(&format!("{path}.{k}"), x.get(k).unwrap_or(&Value::Null), y.get(k).unwrap_or(&Value::Null), out);
            }
        }
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                value_diff(&format!("{path}[{i}]"), p, q, out);
            }
        }
        _ if a != b => out.push(format!("{path}: {a} / {b}")),
        _ => {}
    }
}

/// The elements of a sheet as the file holds them, in drawing order, without ids and without the form.
fn elements(f: &SheetFile) -> Vec<Value> {
    let by_id: HashMap<u32, &Item> = f.items.iter().map(|i| (i.id(), i)).collect();
    f.head
        .order
        .iter()
        .filter_map(|id| by_id.get(id))
        .filter(|i| !matches!(i, Item::Form { .. } | Item::Table { locked: true, .. } | Item::Device(kxkxp::file::Device { locked: true, .. })))
        .map(|i| {
            let mut v = serde_json::to_value(i).expect("serializes");
            plain(&mut v);
            accept(&mut v);
            v
        })
        .collect()
}

/// The differences between the elements of two sheets as the files hold them.
fn element_diff(a: &SheetFile, b: &SheetFile, out: &mut Vec<String>) {
    let (x, y) = (elements(a), elements(b));
    if x.len() != y.len() {
        out.push(format!("elements as stored: {} / {}", x.len(), y.len()));
    }
    for (i, (p, q)) in x.iter().zip(&y).enumerate() {
        let mut d = Vec::new();
        value_diff("", p, q, &mut d);
        out.extend(d.into_iter().map(|d| format!("element {i} ({}): {d}", p["type"])));
    }
}

/// The register of devices and placements without ids: each placement in the order of the sheets and of the drawing,
/// links to other placements by that order, its device by tag.
fn register(data: &ProjectData, sheets: &[SheetFile]) -> Vec<String> {
    let by_id: HashMap<u32, &SheetFile> = sheets.iter().map(|f| (f.head.id, f)).collect();
    let mut order: Vec<i64> = Vec::new();
    for e in &data.project.sheets {
        let Some(f) = by_id.get(&e.id) else { continue };
        let items: HashMap<u32, &Item> = f.items.iter().map(|i| (i.id(), i)).collect();
        order.extend(f.head.order.iter().filter_map(|id| items.get(id)).filter_map(|i| if let Item::Device(d) = i { d.placement } else { None }));
    }
    let number: HashMap<i64, usize> = order.iter().enumerate().map(|(i, p)| (*p, i)).collect();
    let tags: HashMap<i64, &str> = data.devices.iter().map(|d| (d.id, d.tag.as_str())).collect();
    let cables: HashMap<i64, &str> = data.cables.iter().map(|c| (c.id, c.tag.as_str())).collect();
    let sheet_numbers: HashMap<u32, i64> = data.project.sheets.iter().map(|e| (e.id, e.number)).collect();
    let link = |v: &mut Value, key: &str| {
        if let Some(id) = v.get(key).and_then(Value::as_i64) {
            v[key] = number.get(&id).map_or(Value::Null, |n| Value::from(*n));
        }
    };
    let mut lines: Vec<(usize, String)> = data
        .placements
        .iter()
        .filter_map(|p| {
            let at = number.get(&p.id).copied()?;
            let mut v = serde_json::to_value(p).expect("serializes");
            v["id"] = Value::from(at);
            v["sheet"] = Value::from(sheet_numbers.get(&p.sheet).copied().unwrap_or(0));
            v["device"] = p.device.and_then(|d| tags.get(&d)).map_or(Value::Null, |t| Value::from(*t));
            v["cable"] = p.cable.and_then(|c| cables.get(&c)).map_or(Value::Null, |t| Value::from(*t));
            for k in ["master", "partner", "card"] {
                link(&mut v, k);
            }
            if let Some(slots) = v.get_mut("slots").and_then(Value::as_array_mut) {
                slots.iter_mut().for_each(|s| link(s, "placement"));
            }
            Some((at, v.to_string()))
        })
        .collect();
    lines.sort();
    let mut out: Vec<String> = lines.into_iter().map(|l| l.1).collect();
    let mut devices: Vec<(String, String)> =
        data.devices.iter().map(|d| (d.tag.clone(), serde_json::json!({ "tag": d.tag, "class": format!("{:?}", d.class), "plant": d.plant, "place": d.place }).to_string())).collect();
    devices.sort();
    out.extend(devices.into_iter().map(|d| d.1));
    out
}

/// What the sample is made of, so the comparison cannot pass over an empty project.
fn assert_substantial(c: &kxadapter::Converted) {
    let count = |f: &dyn Fn(&Item) -> bool| c.sheets.iter().flat_map(|s| &s.items).filter(|i| f(i)).count();
    assert!(count(&|i| matches!(i, Item::Device(d) if !d.locked)) > 50, "the sample has devices");
    assert!(count(&|i| matches!(i, Item::Wire { .. })) > 50, "and wires");
    assert!(count(&|i| matches!(i, Item::Junction { .. })) > 5, "and junctions");
    assert!(count(&|i| matches!(i, Item::Text { .. })) > 0, "and free texts");
    assert!(count(&|i| matches!(i, Item::Shape { .. } | Item::Line { .. })) > 0, "and drawn shapes");
}

/// Sheet numbers with their titles.
type Titles = Vec<(i64, String)>;

/// The sample as kloxy, as a new EWF project and as kloxy again, with the report of the conversion and the sheet lists.
struct Round {
    first: kxadapter::Converted,
    second: kxadapter::Converted,
    report: kxadapter::Report,
    titles: (Titles, Titles),
    project: kxtest::Projekt,
}

/// The form the new project gets its sheets from.
fn form() -> std::path::PathBuf {
    kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp")
}

fn round(tag: &str) -> Round {
    let (mut s, p) = open(tag);
    let first = convert::to_kloxy(&mut s);
    let form = form();
    let target = p.dir().join("Round.ewf");
    let (mut back, report) = convert::to_ewf(&first.data, &first.sheets, p.path(), &form, &target).expect("written");
    let second = convert::to_kloxy(&mut back);
    Round { first, second, report, titles: (s.page_list(), back.page_list()), project: p }
}

#[test]
fn the_sample_reads_the_same_after_going_to_ewf_and_back() {
    let Round { first: c1, second: c2, report, project: _p, .. } = round("round");
    assert_substantial(&c1);
    assert_eq!(c1.sheets.len(), c2.sheets.len(), "every sheet comes back");
    let mut wrong = Vec::new();
    for f1 in &c1.sheets {
        let f2 = c2.sheets.iter().find(|f| f.head.number == f1.head.number).expect("sheet by number");
        let mut d = differences(&model(f1, &c1.data), &model(f2, &c2.data));
        element_diff(f1, f2, &mut d);
        if !d.is_empty() {
            wrong.push(format!("sheet {}:\n{}", f1.head.number, d.join("\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    let notes = report.notes.join("\n");
    for named in ["Formular", "Rahmen jeder Gerätegruppe", "4 × Teilsymbol ohne Hauptsymbol"] {
        assert!(
            notes.contains(named),
            "the accepted differences are named in the report, {named}:
{notes}"
        );
    }
    assert_eq!(report.notes.len(), 3, "nothing else is lost on the sample: {notes}");
    assert_eq!(report.sheets, c1.sheets.len());
    assert_eq!(report.devices, c1.sheets.iter().flat_map(|s| &s.items).filter(|i| matches!(i, Item::Device(d) if !d.locked)).count(), "every device is placed");
}

#[test]
fn the_device_register_the_titles_and_the_symbols_come_back() {
    let Round { first: c1, second: c2, titles, project: _p, .. } = round("register");
    assert_eq!(titles.0, titles.1, "sheet numbers and titles");
    let (a, b) = (register(&c1.data, &c1.sheets), register(&c2.data, &c2.sheets));
    assert!(a.len() > 50, "the sample has a register");
    let mut wrong = Vec::new();
    if a.len() != b.len() {
        wrong.push(format!("register: {} / {} lines", a.len(), b.len()));
    }
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        let (x, mut y): (Value, Value) = (serde_json::from_str(x).expect("json"), serde_json::from_str(y).expect("json"));
        // accepted: a further terminal without a main terminal is hung on the nearest one to its left when it is placed
        if x["class"] == "terminal" && x["role"] == "part" && x["master"].is_null() {
            for k in ["device", "master"] {
                y[k] = x[k].clone();
            }
        }
        let mut d = Vec::new();
        value_diff("", &x, &y, &mut d);
        let who = format!("{} {} {}", x["symbol"], x["sheet"], x["location"]);
        wrong.extend(d.into_iter().map(|d| format!("register line {i} ({who}): {d}")));
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    let names = |c: &kxadapter::Converted| c.data.symbols.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
    assert_eq!(names(&c1), names(&c2), "the symbols in use");
}

#[test]
fn the_facts_the_forms_show_come_back() {
    let Round { first: c1, second: c2, project: _p, .. } = round("facts");
    let facts = |f: &SheetFile| (f.head.number, f.head.title.clone(), f.head.plant.clone(), f.head.place.clone(), f.head.index.clone(), f.head.created.clone());
    let (a, b): (Vec<_>, Vec<_>) = (c1.sheets.iter().map(facts).collect(), c2.sheets.iter().map(facts).collect());
    assert!(a.iter().all(|f| !f.1.is_empty() && f.5.len() == 10), "the sample has titles and days: {a:?}");
    assert_eq!(a, b, "title, plant, place, index and day of every sheet");
    assert!(c1.data.project.texts.iter().any(|t| !t.is_empty()), "the sample has project texts");
    assert_eq!(c1.data.project.texts, c2.data.project.texts);
}

#[test]
fn the_comparison_notices_a_changed_tag_and_a_moved_wire() {
    let Round { first: c1, project: _p, .. } = round("blind");
    let sheet = c1.sheets.iter().find(|f| f.head.number == 102).expect("sheet 102");
    let mut other = sheet.clone();
    let wire = other.items.iter_mut().find_map(|i| if let Item::Wire { a, .. } = i { Some(a) } else { None }).expect("a wire");
    wire[0] += 10.0;
    let mut d = Vec::new();
    element_diff(sheet, &other, &mut d);
    assert_eq!(d.len(), 1, "{d:?}");
    let tag = other
        .items
        .iter_mut()
        .filter_map(|i| if let Item::Device(dev) = i { Some(dev) } else { None })
        .flat_map(|dev| dev.parts.iter_mut())
        .find_map(|p| if let kxkxp::file::Part::Text { text, field, .. } = p { (field == "tag").then_some(text) } else { None })
        .expect("a tag");
    tag.push('x');
    let (x, y) = (model(sheet, &c1.data), model(&other, &c1.data));
    assert!(!differences(&x, &y).is_empty(), "the changed tag shows in the model");
}

#[test]
fn what_ewf_cannot_hold_is_named_in_the_report_and_the_rest_is_written() {
    use kxkxp::file::{Known, Origin};
    let (mut s, project) = open("losses");
    let mut c = convert::to_kloxy(&mut s);
    let form = form();
    let sheet = c.sheets.iter_mut().find(|f| f.head.number == 102).expect("sheet 102");
    let wire = sheet.items.iter_mut().find_map(|i| if let Item::Wire { conductor, .. } = i { Some(conductor) } else { None }).expect("a wire");
    let core = kxkxp::file::CoreRefRec { cable: 1, core: "3".into() };
    *wire = Some(kxkxp::file::ConductorRec { cross_section_mm2: Some(Known { value: 2.5, origin: Origin::Set }), color: None, core: Some(Known { value: core, origin: Origin::Set }) });
    let extra = [
        Item::Other { id: 9001 },
        Item::Table { id: 9002, table: kxkxp::file::TableKind::Parts, first: 0, rows: 3, filled: 0, place: String::new(), locked: false, outline: None },
        Item::DeviceText {
            id: 9003,
            field: "tag".into(),
            text: "-X".into(),
            at: None,
            look: kxkxp::file::TextLook { size_pt: 9.0, font: String::new(), bold: false, italic: false, color: "#000000".into(), align: None, turn_deg: 0.0, line_spacing: 1.0, char_spacing: 0.0 },
            area: None,
            placement: None,
            user_lock: false,
        },
        Item::Text {
            id: 9004,
            at: [100.0, 100.0],
            text: "gedreht".into(),
            look: kxkxp::file::TextLook {
                turn_deg: 90.0,
                ..kxkxp::file::TextLook { size_pt: 9.0, font: String::new(), bold: false, italic: false, color: "#000000".into(), align: None, turn_deg: 0.0, line_spacing: 1.0, char_spacing: 0.0 }
            },
            area: None,
            placement: None,
            user_lock: false,
        },
    ];
    sheet.head.order.extend(extra.iter().map(Item::id));
    sheet.items.extend(extra);
    let gone = c.data.symbols.remove(0).name;
    let without: usize = c.sheets.iter().flat_map(|f| &f.items).filter(|i| matches!(i, Item::Device(d) if !d.locked && d.symbol == gone)).count();
    assert!(without > 0, "the sample uses {gone}");
    let (_back, report) = convert::to_ewf(&c.data, &c.sheets, project.path(), &form, &project.dir().join("Lost.ewf")).expect("written");
    let notes = report.notes.join("\n");
    for what in ["Formular", "Aderquerschnitt", "Kabelader am Leiter", "Element ohne Typ", "Liste oder Arbeitsfeld", "Gerätetext ohne Gerät", "Gerät ohne Symbolzeichnung", "Drehung"] {
        assert!(notes.contains(what), "{what} is named in:\n{notes}");
    }
    assert!(notes.contains(&format!("{without} × Gerät ohne Symbolzeichnung")), "{notes}");
    assert!(report.devices > 0, "the other devices are written");
}

#[test]
fn a_kloxy_folder_on_disk_becomes_an_ewf_project_that_opens_again() {
    let (mut s, p) = open("folder");
    let dir = p.dir().join("Mehrzweckhalle_Nord.kxs");
    convert::write_kxs(&mut s, &dir).expect("written");
    let mut folder = kxkxp::Folder::open(&dir).expect("read back");
    let form = form();
    let target = p.dir().join("FromFolder.ewf");
    let (back, report) = convert::folder_to_ewf(&mut folder, p.path(), &form, &target).expect("written");
    assert_eq!(report.sheets, s.page_nums().len());
    let reopened = kxewf::session::Session::open(&target).expect("opens");
    assert_eq!(reopened.page_list(), s.page_list(), "the saved project has the sheets and titles");
    assert_eq!(back.page_list(), s.page_list());
    assert!(convert::to_ewf(&folder.data, &[], p.path(), &form, &p.dir().join("Empty.ewf")).is_err(), "a project without sheets is refused");
    assert!(convert::folder_to_ewf(&mut folder, p.path(), &form, &target).is_err(), "an existing project is not overwritten");
}

#[test]
fn turned_and_mirrored_devices_keep_their_pose() {
    use kxmodel::edit::{Edit, Store, Turn};
    let (mut s, p) = open("pose");
    s.ensure_loaded(102).expect("loaded");
    let sheet = s.sheet_id(102).expect("sheet 102");
    let before = s.model(102).expect("model");
    let picked: Vec<(kxmodel::ElementId, Option<kxmodel::Rect>)> = before.devices.iter().filter(|d| d.pins.len() > 1).take(5).map(|d| (d.symbol, d.frame)).collect();
    assert_eq!(picked.len(), 5, "sheet 102 has devices with pins");
    for ((id, _), turn) in picked.iter().zip([Turn::Left, Turn::Half, Turn::Right, Turn::MirrorX, Turn::MirrorY]) {
        s.apply(&Edit::Turn { sheet, ids: vec![*id], turn }).expect("turned");
    }
    let after = s.model(102).expect("model");
    assert!(picked.iter().filter(|(id, frame)| after.device_of(*id).is_some_and(|d| d.frame != *frame)).count() >= 2, "turning changed the frames");

    let c1 = convert::to_kloxy(&mut s);
    let target = p.dir().join("Posed.ewf");
    let (mut back, report) = convert::to_ewf(&c1.data, &c1.sheets, p.path(), &form(), &target).expect("written");
    assert!(!report.notes.iter().any(|n| n.contains("Lage eines Geräts")), "{:?}", report.notes);
    let c2 = convert::to_kloxy(&mut back);
    let (f1, f2) = (c1.sheets.iter().find(|f| f.head.number == 102).unwrap(), c2.sheets.iter().find(|f| f.head.number == 102).unwrap());
    let mut d = differences(&model(f1, &c1.data), &model(f2, &c2.data));
    element_diff(f1, f2, &mut d);
    assert!(
        d.is_empty(),
        "{}",
        d.join(
            "
"
        )
    );
}

#[test]
fn devices_drawn_at_another_size_keep_their_size() {
    use kxewf::library::{Library, SymbolFile};
    let (mut s, p) = open("size");
    s.ensure_loaded(102).expect("loaded");
    let lib = kxtest::vendor("MacSchema_Data/Symbols.ewl");
    let lookup: kxewf::session::SymbolLookupFn = std::sync::Arc::new(move |id: &str| Library::open(&lib).find(id).and_then(|f| SymbolFile::load(&f).ok()));
    s.symbol_lookup = Some(lookup.clone());
    // the first devices the libraries let scale, at 150 and 200 %
    let candidates: Vec<kxmodel::ElementId> = s.model(102).expect("model").devices.iter().filter(|d| d.pins.len() > 1).map(|d| d.symbol).collect();
    let mut sizes = [150, 200].into_iter();
    let mut done = Vec::new();
    for id in candidates {
        let Some(percent) = sizes.clone().next() else { break };
        if s.scale_device(102, id, percent).is_ok() {
            done.push(percent);
            sizes.next();
        }
    }
    assert_eq!(done, [150, 200], "two devices of sheet 102 could be scaled");

    let c1 = convert::to_kloxy(&mut s);
    let names: Vec<&str> = c1.data.symbols.iter().map(|r| r.name.as_str()).collect();
    assert!(names.iter().any(|n| n.ends_with("@150")) && names.iter().any(|n| n.ends_with("@200")), "scaled definitions are kept under their own names: {names:?}");
    let target = p.dir().join("Sized.ewf");
    let (mut back, report) = convert::to_ewf(&c1.data, &c1.sheets, p.path(), &form(), &target).expect("written");
    assert!(!report.notes.iter().any(|n| n.contains("Grösse")), "{:?}", report.notes);
    back.symbol_lookup = Some(lookup);
    let c2 = convert::to_kloxy(&mut back);
    let (f1, f2) = (c1.sheets.iter().find(|f| f.head.number == 102).unwrap(), c2.sheets.iter().find(|f| f.head.number == 102).unwrap());
    let (m1, m2) = (model(f1, &c1.data), model(f2, &c2.data));
    assert_eq!(m1.devices.iter().filter(|d| d.scale != 100).map(|d| d.scale).collect::<Vec<_>>(), [150, 200], "the kloxy model has the sizes");
    let mut d = differences(&m1, &m2);
    element_diff(f1, f2, &mut d);
    assert!(d.is_empty(), "{}", d.join("\n"));
}
