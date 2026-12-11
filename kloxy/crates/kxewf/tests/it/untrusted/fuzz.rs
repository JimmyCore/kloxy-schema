//! Mutation fuzzing of the EWF readers: real files damaged in a seeded way, each fed to a reader that must return (an
//! error or a result), never panic or hang. A short run is in every check; the long one is a deep probe.

use kxewf::doc::Doc;
use kxewf::library::SymbolFile;
use kxewf::project::Project;
use kxewf::raw::{RawFile, HEADER_LEN};
use kxewf::session::Session;
use kxtest::fuzz;
use std::path::Path;
use std::time::Duration;

/// Time one input may take in the short run. A real page reads in milliseconds even in a debug build.
const LIMIT: Duration = Duration::from_secs(10);

fn pages(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "ewd"))
        .map(|e| (e.file_name().to_string_lossy().to_string(), std::fs::read(e.path()).unwrap()))
        .collect();
    v.sort();
    v
}

/// A few symbol files of the foreign library, spread over its folders.
fn symbols() -> Vec<Vec<u8>> {
    fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
        let rd = match std::fs::read_dir(dir) {
            Ok(v) => v,
            Err(_) => return,
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(&p, out);
            } else if p.extension().is_some_and(|x| x == "ews") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(&kxtest::vendor("MacSchema_Package/Inhalt in “Dokumente” bewegen/03_Symbole/Symbols alt.ewl"), &mut files);
    files.sort();
    assert!(files.len() > 50, "symbol library too small: {}", files.len());
    files.iter().step_by(files.len() / 8).take(8).map(|p| std::fs::read(p).unwrap()).collect()
}

/// Everything a page is read for.
fn read_page(data: &[u8]) {
    let doc = match Doc::parse(data) {
        Ok(v) => v,
        Err(_) => return,
    };
    let _ = doc.header();
    let _ = doc.object_keys();
    let _ = doc.groups();
    let (sheet, ewf) = kxewf::model::read(&doc);
    let _ = (sheet.devices.len(), ewf.kind(kxmodel::ElementId::from_u32(1)).len());
    let _ = kxewf::draw::doc_items(&doc, &());
    let _ = kxewf::session::nets::page_graph(&doc);
    let _ = doc.to_bytes();
}

fn read_project_file(data: &[u8]) {
    let p = match Project::parse(Path::new("."), data) {
        Ok(v) => v,
        Err(_) => return,
    };
    let _ = (p.symbols().count(), p.kens().count(), p.next_sym_index(), p.header("name"));
    let _ = p.check_with(&|_| None);
    let _ = kxewf::devices::read(&p);
}

fn read_symbol(data: &[u8]) {
    let s = match SymbolFile::parse(data) {
        Ok(v) => v,
        Err(_) => return,
    };
    let _ = (s.id(), s.name(), s.kind(), s.frame(), s.pins(), s.is_device(), s.ext_record());
    let _ = kxewf::draw::symbol_prims(&s, [0.0, 0.0]);
    let _ = kxewf::symdraw::parse_shapes(&s.graphic);
}

fn read_raw(data: &[u8]) {
    if let Ok(f) = RawFile::parse(data) {
        // what parses is written back byte for byte
        assert!(f.to_bytes() == data, "raw round trip");
    }
}

/// What the app does with a project: open, load every sheet, ask for the models and the lists.
fn read_session(dir: &Path) {
    let mut s = match Session::open(dir) {
        Ok(v) => v,
        Err(_) => return,
    };
    for n in s.page_nums() {
        let _ = s.ensure_loaded(n);
    }
    for n in s.page_nums() {
        let _ = s.model(n).map(|m| m.devices.len());
        let _ = s.page_links(n);
    }
    let _ = (s.devices(), s.index(), s.check());
    let _ = s.potentials();
    let _ = s.check_connections();
    let _ = s.compute_terminal_links();
}

fn short(name: &str, seeds: &[Vec<u8>], keep: usize, cases: usize, reader: impl Fn(&[u8]) + Send + Sync + 'static) {
    let found = fuzz::run(name, seeds, keep, cases, 20261211, LIMIT, reader);
    found.assert_none(name, 20261211);
}

#[test]
fn a_damaged_page_never_panics() {
    let seeds: Vec<Vec<u8>> = pages(&kxtest::mehrzweckhalle()).into_iter().map(|p| p.1).collect();
    short("ewf-page", &seeds, HEADER_LEN, 300, read_page);
}

#[test]
fn a_damaged_project_file_never_panics() {
    let seeds: Vec<Vec<u8>> = (0..=3).map(|n| std::fs::read(kxtest::repo().join(format!("marketing/demo-aufnahmen/projekt/stand-{n}/Mehrzweckhalle_Nord.ewf/main.ewm"))).unwrap()).collect();
    short("ewf-project", &seeds, HEADER_LEN, 300, read_project_file);
}

#[test]
fn a_damaged_symbol_file_never_panics() {
    short("ewf-symbol", &symbols(), HEADER_LEN, 300, read_symbol);
}

#[test]
fn a_damaged_raw_file_is_written_back_unchanged_or_refused() {
    let mut seeds = symbols();
    seeds.extend(pages(&kxtest::mehrzweckhalle()).into_iter().map(|p| p.1));
    short("ewf-raw", &seeds, HEADER_LEN, 300, read_raw);
}

/// One file of a project folder damaged, then the whole project opened as the app does.
fn damaged_project(file: &str, cases: usize, seed: u64) -> fuzz::Found {
    let p = kxtest::Projekt::mehrzweckhalle("fuzz-session");
    let target = p.path().join(file);
    let original = std::fs::read(&target).unwrap();
    let dir = p.path().to_path_buf();
    let name = format!("ewf-session-{file}");
    let found = fuzz::run(&name, std::slice::from_ref(&original), HEADER_LEN, cases, seed, LIMIT, {
        let target = target.clone();
        move |data| {
            std::fs::write(&target, data).unwrap();
            read_session(&dir);
        }
    });
    std::fs::write(&target, &original).unwrap();
    found
}

#[test]
fn a_damaged_project_opens_or_is_refused() {
    let mut found = damaged_project("main.ewm", 60, 1);
    found.merge(damaged_project("0102.ewd", 60, 2));
    found.merge(damaged_project("0100.ewd", 40, 3));
    found.assert_none("ewf-session", 1);
}

/// The long run: many more inputs and other seeds. `KXFUZZ_CASES` (inputs per reader) and `KXFUZZ_SEED` change it.
fn deep(name: &str, seeds: &[Vec<u8>], reader: impl Fn(&[u8]) + Send + Sync + 'static) -> fuzz::Found {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    fuzz::run(name, seeds, HEADER_LEN, env("KXFUZZ_CASES", 20_000) as usize, env("KXFUZZ_SEED", 7), LIMIT, reader)
}

#[test]
#[ignore = "tief: 20000 damaged inputs per reader (pages, project file, symbols, raw), a few minutes"]
fn tief_damaged_files_never_panic() {
    let pages: Vec<Vec<u8>> = pages(&kxtest::mehrzweckhalle()).into_iter().map(|p| p.1).collect();
    let mains: Vec<Vec<u8>> = (0..=3).map(|n| std::fs::read(kxtest::repo().join(format!("marketing/demo-aufnahmen/projekt/stand-{n}/Mehrzweckhalle_Nord.ewf/main.ewm"))).unwrap()).collect();
    let mut all = symbols();
    all.extend(pages.iter().cloned());
    let mut found = deep("ewf-page-deep", &pages, read_page);
    found.merge(deep("ewf-project-deep", &mains, read_project_file));
    found.merge(deep("ewf-symbol-deep", &symbols(), read_symbol));
    found.merge(deep("ewf-raw-deep", &all, read_raw));
    found.assert_none("ewf-deep", 7);
}

#[test]
#[ignore = "tief: damaged project folders opened as the app does, a few minutes"]
fn tief_damaged_projects_open_or_are_refused() {
    let n = std::env::var("KXFUZZ_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let mut found = fuzz::Found::default();
    for (file, seed) in [("main.ewm", 11), ("0001.ewd", 12), ("0100.ewd", 13), ("0101.ewd", 14), ("0102.ewd", 15), ("0103.ewd", 16), ("0104.ewd", 17), ("0105.ewd", 18)] {
        found.merge(damaged_project(file, n, seed));
    }
    found.assert_none("ewf-session-deep", 11);
}
