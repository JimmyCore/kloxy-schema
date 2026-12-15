//! An EWF project converted into the kloxy format reads as the same model: every sheet, the device register, the
//! nets with their potentials. Written as a folder and read back it is the same data.

use super::{differences, open};
use kxadapter::ewf as convert;
use kxkxp::file::ProjectData;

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
    // a symbol is kept as a definition, which writes a symbol file again
    let kept = c.data.symbols[0].definition.as_ref().expect("kept as a definition");
    assert!(c.data.symbols[0].body.is_empty());
    assert!(kxewf::library::SymbolFile::parse(&convert::write_symbol(kept)).is_ok(), "{} reads as a symbol file", c.data.symbols[0].name);
}

#[test]
fn the_outline_of_a_device_is_the_box_of_its_parts_but_the_frame() {
    let (mut s, _p) = open("outlines");
    let c = convert::to_kloxy(&mut s);
    let mut wrong = Vec::new();
    for d in c.sheets.iter().flat_map(|f| f.items.iter()).filter_map(|i| if let kxkxp::file::Item::Device(d) = i { Some(d) } else { None }).filter(|d| !d.locked) {
        let parts = d.parts.iter().filter(|p| !matches!(p, kxkxp::file::Part::Frame { .. })).filter_map(|p| p.outline());
        let union = parts.reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]);
        if union != d.outline {
            wrong.push(format!("device {}: {:?} but its parts cover {:?}", d.id, d.outline, union));
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn potentials_that_follow_from_the_interruption_points_are_not_stored_twice() {
    let (mut s, _p) = open("potentials");
    let c = convert::to_kloxy(&mut s);
    let carrying: usize = c.sheets.iter().map(|f| s.model(f.head.number).unwrap().nets.iter().filter(|n| n.potential.is_some()).count()).sum();
    assert!(carrying > 0, "the sample names potentials");
    assert!(c.report.potentials > 0, "the report names them");
    // in EWF every potential comes from an interruption point, and the kloxy model reads it from there too
    assert!(c.data.potentials.is_empty(), "{:?}", c.data.potentials);
    assert!(c.sheets.iter().flat_map(|f| &f.items).all(|i| !matches!(i, kxkxp::file::Item::Wire { potential: Some(_), .. })));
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
    let dir = p.dir().join("Mehrzweckhalle_Nord.kxs");
    let report = convert::write_kxs(&mut s, &dir).expect("written");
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
    assert!(convert::write_kxs(&mut s, &dir).is_err(), "an existing folder is not overwritten");
}

#[test]
fn a_project_folder_is_converted_listed_and_read_for_its_devices_without_a_session() {
    let (s, p) = open("folder-api");
    let dir = p.dir().join("Kopie.kxs");
    let report = convert::convert_project(p.path(), &dir).expect("converted");
    assert!(report.sheets > 0 && kxkxp::Folder::open(&dir).is_ok());
    assert!(convert::convert_project(p.path(), &dir).is_err(), "an existing folder is not overwritten");
    let pages = convert::pages_of(p.path()).expect("pages");
    assert_eq!(pages.iter().map(|x| x.0).collect::<Vec<_>>(), s.page_list().iter().map(|x| x.0).collect::<Vec<_>>());
    assert_eq!(*convert::devices_of(p.path()).expect("devices"), *s.devices());
}
