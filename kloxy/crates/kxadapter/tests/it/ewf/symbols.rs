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

mod project {
    use super::super::parity::{both, compare, spot, PAGE};
    use kxadapter::ewf::{open_kxs, read_symbol, write_kxs, write_symbol};
    use kxewf::library::{Library, SymbolFile};
    use kxewf::session::Session;
    use kxkxp::file::SymbolRec;
    use kxmodel::edit::{Edit, Splice, Store, Symbol, SymbolBody, SymbolDef};
    use std::sync::Arc;

    #[test]
    fn a_converted_project_keeps_definitions_not_symbol_files() {
        let p = kxtest::Projekt::mehrzweckhalle("symdef-convert");
        let mut s = Session::open(p.path()).expect("sample project");
        let dir = p.dir().join("sample.kxs");
        write_kxs(&mut s, &dir).expect("converted");
        let folder = kxkxp::Folder::open(&dir).expect("opens");
        assert_eq!(folder.data.project.version, kxkxp::file::VERSION);
        assert!(folder.data.symbols.len() > 5, "{} symbols kept", folder.data.symbols.len());
        for r in &folder.data.symbols {
            assert!(r.definition.is_some() && r.format.is_empty() && r.body.is_empty(), "{} is kept as a definition", r.name);
        }
        let text = std::fs::read_to_string(dir.join("symbols.jsonl")).unwrap();
        assert!(!text.contains("\"format\""), "no EWF symbol file in symbols.jsonl");
    }

    #[test]
    fn a_project_of_version_one_is_upgraded_when_it_opens() {
        let p = kxtest::Projekt::mehrzweckhalle("symdef-upgrade");
        let mut s = Session::open(p.path()).expect("sample project");
        let dir = p.dir().join("old.kxs");
        write_kxs(&mut s, &dir).expect("converted");
        // the project as version 1 wrote it: every symbol an EWF file
        let mut old = kxkxp::Folder::open(&dir).unwrap();
        let defs: Vec<_> = old.data.symbols.iter().map(|r| (r.name.clone(), r.library.clone(), r.definition.clone().unwrap())).collect();
        old.data.symbols = defs.iter().map(|(n, l, d)| SymbolRec::ewf(n, l.clone(), &write_symbol(d))).collect();
        old.data.project.version = 1;
        old.save().unwrap();
        assert!(std::fs::read_to_string(dir.join("symbols.jsonl")).unwrap().contains("\"format\":\"ewf\""));
        let mut k = open_kxs(&dir, None).expect("opens");
        assert!(k.folder.data.symbols.iter().all(|r| r.definition.is_some() && r.body.is_empty()));
        assert_eq!(k.folder.data.project.version, kxkxp::file::VERSION);
        // what the project keeps reads as before
        for ((name, _, def), r) in defs.iter().zip(&k.folder.data.symbols) {
            assert_eq!(&r.name, name);
            assert_eq!(r.definition.as_ref().unwrap(), &read_symbol(&write_symbol(def)).unwrap(), "{name}");
        }
        k.folder.save().unwrap();
        let text = std::fs::read_to_string(dir.join("symbols.jsonl")).unwrap();
        assert!(!text.contains("\"format\""), "saved as definitions");
        assert!(std::fs::read_to_string(dir.join("project.json")).unwrap().contains(&format!("\"version\":{}", kxkxp::file::VERSION)));
    }

    #[test]
    fn placing_from_a_definition_and_from_the_ewf_file_gives_the_same_sheet() {
        let (mut s, mut k, sheet, _p) = both("symdef-place");
        let lib = Library::open(&kxtest::vendor("MacSchema_Data/Symbols.ewl"));
        let o = spot(&s, 0.0, 0.0);
        for (n, id) in ["ETK001", "ETX001", "ETX002", "ETM005"].into_iter().enumerate() {
            let file = SymbolFile::load(&lib.find(id).unwrap_or_else(|| panic!("{id} in the vendor library"))).unwrap();
            let ewf = Arc::new(kxewf::session::store::definition(&file, None));
            let own = Arc::new(SymbolDef { name: id.into(), library: None, body: SymbolBody::Own(Arc::new(read_symbol(&file.raw.to_bytes()).unwrap())) });
            let at = [o[0] + 40.0 * n as f64, o[1]];
            // the EWF store from the file and the kloxy store from the definition, then the other way round
            for (a, b, dy) in [(&ewf, &own, 0.0), (&own, &ewf, 60.0)] {
                let place = |d: &Arc<SymbolDef>| Edit::Place { sheet, symbol: Symbol::Defined(d.clone()), at: [at[0], at[1] + dy], tag: None, turn: vec![], splice: Splice::default() };
                let (x, y) = (s.apply(&place(a)), k.apply(&place(b)));
                assert_eq!(x, y, "the answer for {id}");
                compare(&s, &k, sheet, &format!("placing {id}"));
            }
        }
        assert_eq!(PAGE, 102);
        assert!(Store::sheet(&k, sheet).unwrap().devices.len() > 8);
    }
}
