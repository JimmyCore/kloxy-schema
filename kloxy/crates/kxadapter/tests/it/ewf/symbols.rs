//! EWF symbol files and kloxy symbol definitions: every symbol of the libraries and of the sample project reads into a
//! definition and writes back as an EWF symbol file with the same model.

use kxadapter::ewf::{read_symbol, write_symbol};
use kxewf::draw::symbol_prims;
use kxewf::library::SymbolFile;
use kxewf::session::xref::library_slots;
use kxewf::session::Session;
use std::path::{Path, PathBuf};

fn symbol_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a library folder").flatten() {
        let p = e.path();
        if p.is_dir() {
            symbol_files(&p, out);
        } else if p.extension().is_some_and(|x| x == "ews") {
            out.push(p);
        }
    }
}

/// Numbers rounded to two decimals: the format keeps four, a few symbols have more.
fn rounded(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let (mut out, mut i) = (String::new(), 0);
    while i < b.len() {
        if b[i].is_ascii_digit() {
            let start = i;
            while i < b.len() && (b[i].is_ascii_digit() || b[i] == '.') {
                i += 1;
            }
            let t: String = b[start..i].iter().collect();
            match t.parse::<f64>() {
                Ok(v) if t.contains('.') => out.push_str(&format!("{:.2}", (v * 100.0).round() / 100.0)),
                _ => out.push_str(&t),
            }
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

/// What the rest of the program sees of a symbol, in named parts: the picture with its texts, the pins, the contact
/// slots, the kind, the frame, the article group and whether it makes a device.
fn seen(f: &SymbolFile) -> Vec<(&'static str, Vec<String>)> {
    let prims = symbol_prims(f, [0.0, 0.0]);
    let spec = kxewf::symwrite::spec_from_file(f);
    let fields: Vec<_> = spec.fields.iter().map(|x| (x.kind.clone(), x.rect, x.size, x.just, x.sample.clone())).collect();
    let pins: Vec<_> = spec.pins.iter().map(|x| (x.name.clone(), x.pt, x.rect, x.size, x.just)).collect();
    let head = format!("{} {} {} {:?} {} {}", f.id(), f.name(), f.kind(), f.frame(), f.is_device(), spec.typ);
    let one = |k, v: String| (k, vec![rounded(&v)]);
    let mut out =
        vec![one("head", head), one("ports", format!("{:?}", spec.ports)), one("slots", format!("{:?}", library_slots(f))), one("fields", format!("{fields:?}")), one("pins", format!("{pins:?}"))];
    // the drawing in its order; the texts of the objects as a set, their order in the file is not a drawing order
    let mut stream = Vec::new();
    kxewf::draw::stream_prims(&f.graphic, [0.0, 0.0], &mut stream);
    let mut all: Vec<String> = prims.iter().map(|p| rounded(&format!("{p:?}"))).collect();
    let mut texts = all.split_off(stream.len());
    texts.sort();
    all.extend(texts);
    out.push(("picture", all));
    out
}

/// Reads, writes and reads again; the definition and what is seen of the symbol stay the same.
fn round_trip(bytes: &[u8], what: &str) -> bool {
    let first = read_symbol(bytes).unwrap_or_else(|e| panic!("{what}: {e}"));
    let written = write_symbol(&first);
    let again = read_symbol(&written).unwrap_or_else(|e| panic!("{what} written: {e}"));
    assert_eq!(first, again, "{what}: the definition after writing and reading again");
    let (a, b) = (SymbolFile::parse(bytes).unwrap(), SymbolFile::parse(&written).unwrap());
    for ((part, x), (_, y)) in seen(&a).into_iter().zip(seen(&b)) {
        let at = x.iter().zip(&y).position(|(p, q)| p != q).or((x.len() != y.len()).then(|| x.len().min(y.len())));
        if let Some(k) = at {
            panic!(
                "{what}: {part} differ at {k} ({} / {})
  file    {:?}
  written {:?}",
                x.len(),
                y.len(),
                x.get(k),
                y.get(k)
            );
        }
    }
    assert_eq!(write_symbol(&again), written, "{what}: the same definition gives the same bytes");
    kxewf::symio::same_symbol(bytes, &written)
}

fn library_files() -> Vec<PathBuf> {
    let mut files = Vec::new();
    symbol_files(&kxtest::vendor("MacSchema_Data"), &mut files);
    assert!(files.len() > 2000, "{} symbol files in the vendor libraries", files.len());
    files.sort();
    files
}

#[test]
fn a_sample_of_the_library_symbols_round_trips() {
    let files = library_files();
    let sample: Vec<_> = files.iter().step_by(25).collect();
    for f in &sample {
        round_trip(&std::fs::read(f).unwrap(), &f.display().to_string());
    }
    assert!(sample.len() > 80, "{} symbols", sample.len());
}

#[test]
#[ignore = "tief: all 2889 symbol files of the vendor libraries, about 40 s"]
fn tief_every_symbol_of_the_libraries_round_trips() {
    let files = library_files();
    let same = files.iter().filter(|f| round_trip(&std::fs::read(f).unwrap(), &f.display().to_string())).count();
    println!("{} symbol files, {} with the bytes of the original (header date and secs aside)", files.len(), same);
}

#[test]
fn every_symbol_of_the_sample_project_round_trips() {
    let p = kxtest::Projekt::mehrzweckhalle("symdef-sample");
    let mut s = Session::open(p.path()).expect("sample project");
    let mut n = 0;
    for page in s.page_nums() {
        s.ensure_loaded(page).unwrap();
        let (doc, m) = (s.doc(page).unwrap(), s.model(page).unwrap());
        for d in m.devices.iter().chain(&m.locked_devices) {
            if let Some(bytes) = kxewf::symio::symbol_definition(doc, d) {
                round_trip(&bytes, &format!("sheet {page}, {}", d.symbol_name));
                n += 1;
            }
        }
    }
    assert!(n > 20, "{n} symbols of the sample project");
}
