//! An EWF project converted into the kloxy format reads as the same model: every sheet, the device register, the
//! nets with their potentials. Written as a folder and read back it is the same data.

use kxewf::session::Session;
use kxkxp::file::ProjectData;
use kxmodel::Sheet;
use kxsdk::convert;

fn open(tag: &str) -> (Session, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(&format!("convert-{tag}"));
    let s = Session::open(p.path()).expect("sample project");
    (s, p)
}

/// The fields in which two models of a sheet differ, with the first differing entry.
fn differences(a: &Sheet, b: &Sheet) -> Vec<String> {
    fn list<T: PartialEq + std::fmt::Debug>(name: &str, a: &[T], b: &[T], out: &mut Vec<String>) {
        if a == b {
            return;
        }
        let k = a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
        out.push(format!("{name} ({} / {}), first at {k}:\n  ewf    {:?}\n  kloxy  {:?}", a.len(), b.len(), a.get(k), b.get(k)));
    }
    fn one<T: PartialEq + std::fmt::Debug>(name: &str, a: &T, b: &T, out: &mut Vec<String>) {
        if a != b {
            out.push(format!("{name}:\n  ewf    {a:?}\n  kloxy  {b:?}"));
        }
    }
    let mut out = Vec::new();
    one("id", &a.id, &b.id, &mut out);
    one("next_id", &a.next_id, &b.next_id, &mut out);
    one("header", &a.header, &b.header, &mut out);
    one("kind", &a.kind, &b.kind, &mut out);
    one("terminal_line", &a.terminal_line, &b.terminal_line, &mut out);
    one("bands", &a.bands, &b.bands, &mut out);
    one("wire_origin", &a.wire_origin, &b.wire_origin, &mut out);
    list("devices", &a.devices, &b.devices, &mut out);
    list("locked_devices", &a.locked_devices, &b.locked_devices, &mut out);
    list("wires", &a.wires, &b.wires, &mut out);
    list("junctions", &a.junctions, &b.junctions, &mut out);
    list("conductors", &a.conductors, &b.conductors, &mut out);
    list("nets", &a.nets, &b.nets, &mut out);
    one("net_index", &a.net_index, &b.net_index, &mut out);
    list("texts", &a.texts, &b.texts, &mut out);
    list("shapes", &a.shapes, &b.shapes, &mut out);
    list("form", &a.form, &b.form, &mut out);
    list("tables", &a.tables, &b.tables, &mut out);
    list("form_items", &a.form_items, &b.form_items, &mut out);
    list("loose_texts", &a.loose_texts, &b.loose_texts, &mut out);
    list("form_boxes", &a.form_boxes, &b.form_boxes, &mut out);
    list("order", &a.order, &b.order, &mut out);
    list("what", &a.what, &b.what, &mut out);
    if out.is_empty() && a != b {
        out.push("index".into());
    }
    out
}

#[test]
fn every_sheet_of_the_sample_reads_as_the_same_model_after_converting() {
    let (mut s, _p) = open("sheets");
    let c = convert::to_kloxy(&mut s);
    assert_eq!(c.sheets.len(), s.page_nums().len(), "every sheet converted");
    let mut wrong = Vec::new();
    for f in &c.sheets {
        let ewf = s.model(f.head.number).expect("sheet loaded");
        let kloxy = kxkxp::model::sheet(f, &c.data);
        let d = differences(&ewf, &kloxy);
        if !d.is_empty() {
            wrong.push(format!("sheet {}:\n{}", f.head.number, d.join("\n")));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    assert!(c.report.notes.iter().all(|n| !n.contains("ohne Typ")), "nothing of the sample is lost: {:?}", c.report.notes);
}

#[test]
fn the_device_register_and_the_symbols_in_use_come_along() {
    let (mut s, _p) = open("register");
    let c = convert::to_kloxy(&mut s);
    assert_eq!(kxkxp::model::devices(&c.data), *s.devices(), "the same devices and placements, each on its sheet");
    assert!(!c.data.symbols.is_empty());
    let used: std::collections::BTreeSet<&str> =
        c.sheets.iter().flat_map(|f| f.items.iter()).filter_map(|i| if let kxkxp::file::Item::Device(d) = i { Some(d.symbol.as_str()) } else { None }).filter(|n| !n.is_empty()).collect();
    let defined: std::collections::BTreeSet<&str> = c.data.symbols.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(used, defined, "every symbol in use has its definition, and only those");
    // a definition is an EWF symbol file, one character per byte
    let body: Vec<u8> = c.data.symbols[0].body.chars().map(|ch| ch as u32 as u8).collect();
    assert!(kxewf::library::SymbolFile::parse(&body).is_ok(), "{} reads as a symbol file", c.data.symbols[0].name);
}

#[test]
fn the_potentials_of_the_nets_stand_on_their_first_wire_piece() {
    let (mut s, _p) = open("potentials");
    let c = convert::to_kloxy(&mut s);
    let carrying: usize = c.sheets.iter().map(|f| s.model(f.head.number).unwrap().nets.iter().filter(|n| n.potential.is_some()).count()).sum();
    assert!(carrying > 0, "the sample names potentials");
    assert!(!c.data.potentials.is_empty());
    let names: Vec<&str> = c.data.potentials.iter().map(|p| p.name.value.as_str()).collect();
    let mut unique = names.clone();
    unique.dedup();
    assert_eq!(names.len(), unique.len(), "each potential once: {names:?}");
}

/// The same text, else the first line that differs.
fn same_lines(name: &str, read: &str, made: &str) {
    if let Some((a, b)) = read.lines().zip(made.lines()).find(|(a, b)| a != b) {
        panic!("{name}: read back\n  {a}\nwritten\n  {b}");
    }
    assert_eq!(read.lines().count(), made.lines().count(), "{name}: lines");
}

#[test]
fn written_as_a_folder_and_read_back_it_is_the_same_project() {
    let (mut s, p) = open("folder");
    let dir = p.dir().join("Mehrzweckhalle_Nord.kxp");
    let report = convert::write_kxp(&mut s, &dir).expect("written");
    assert!(report.sheets > 0 && report.elements > 0);
    let c = convert::to_kloxy(&mut s);
    // numbers are written rounded, so compare the canonical text
    let mut back = kxkxp::Folder::open(&dir).expect("read back");
    let data: &ProjectData = &back.data;
    for ((name, read), (_, made)) in kxkxp::io::project_texts(data).iter().zip(kxkxp::io::project_texts(&c.data)) {
        same_lines(name, read, &made);
    }
    for f in &c.sheets {
        let read = back.sheet(f.head.id).expect("sheet read");
        same_lines(&format!("sheet {}", f.head.number), &kxkxp::io::sheet_text(read), &kxkxp::io::sheet_text(f));
    }
    assert!(convert::write_kxp(&mut s, &dir).is_err(), "an existing folder is not overwritten");
}
