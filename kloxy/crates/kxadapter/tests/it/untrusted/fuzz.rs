//! Mutation fuzzing through the adapter: one file of the sample project damaged in a seeded way, then the project read
//! and converted (EWF) or opened and drawn (kloxy), which must return an error or a result, never panic or hang.

use kxadapter::ewf as convert;
use kxewf::session::Session;
use kxmodel::edit::Store;
use kxmodel::SheetId;
use kxtest::fuzz;
use std::path::Path;
use std::time::Duration;

/// Time one input may take. The conversion of the sample takes a fraction of a second even in a debug build.
const LIMIT: Duration = Duration::from_secs(20);

/// What the app does with an EWF project it is given: open, load every sheet, convert it.
fn convert_ewf(dir: &Path) {
    let mut s = match Session::open(dir) {
        Ok(v) => v,
        Err(_) => return,
    };
    let c = convert::to_kloxy(&mut s);
    let _ = (c.report.sheets, kxkxp::model::devices(&c.data).placements().len());
    for f in &c.sheets {
        let _ = kxkxp::model::sheet(f, &c.data);
    }
}

/// What the app does with a kloxy project: open, draw and read the model of every sheet.
fn open_kloxy(dir: &Path) {
    let mut p = match convert::open_kxs(dir, None) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ids: Vec<u32> = p.folder.data.project.sheets.iter().map(|s| s.id).collect();
    for id in ids {
        let id = SheetId::from_u32(id);
        let _ = Store::sheet(&p, id).map(|m| m.devices.len());
        let _ = p.draw(id);
        let _ = p.wire_geometry(id);
    }
    let _ = p.load_all();
}

fn damaged(dir: &Path, file: &str, name: &str, cases: usize, seed: u64, keep: usize, reader: fn(&Path)) -> fuzz::Found {
    let target = dir.join(file);
    let original = std::fs::read(&target).unwrap();
    let root = dir.to_path_buf();
    let found = fuzz::run(name, std::slice::from_ref(&original), keep, cases, seed, LIMIT, {
        let target = target.clone();
        move |data| {
            std::fs::write(&target, data).unwrap();
            reader(&root);
        }
    });
    std::fs::write(&target, &original).unwrap();
    found
}

fn ewf_files(cases: usize, seed: u64) -> fuzz::Found {
    let p = kxtest::Projekt::mehrzweckhalle("fuzz-convert");
    let mut found = fuzz::Found::default();
    for (n, file) in ["main.ewm", "0100.ewd", "0102.ewd", "0104.ewd"].iter().enumerate() {
        found.merge(damaged(p.path(), file, &format!("convert-{file}"), cases, seed + n as u64, kxewf::raw::HEADER_LEN, convert_ewf));
    }
    found
}

fn kloxy_files(cases: usize, seed: u64) -> fuzz::Found {
    let p = kxtest::Projekt::mehrzweckhalle("fuzz-kxs");
    let mut s = Session::open(p.path()).expect("sample project");
    let dir = p.dir().join("Mehrzweckhalle_Nord.kxs");
    convert::write_kxs(&mut s, &dir).expect("written");
    let mut found = fuzz::Found::default();
    for (n, file) in ["project.json", "placements.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/100.jsonl", "sheets/102.jsonl"].iter().enumerate() {
        found.merge(damaged(&dir, file, &format!("open-{}", file.replace('/', "-")), cases, seed + n as u64, 0, open_kloxy));
    }
    found
}

#[test]
fn a_damaged_ewf_project_converts_or_is_refused() {
    ewf_files(8, 1).assert_none("adapter-ewf", 1);
}

#[test]
fn a_damaged_kloxy_project_opens_or_is_refused() {
    kloxy_files(20, 2).assert_none("adapter-kxs", 2);
}

#[test]
#[ignore = "tief: 600 damaged inputs per file converted or opened through the adapter, a few minutes"]
fn tief_damaged_projects_never_panic() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (cases, seed) = (env("KXFUZZ_CASES", 600) as usize, env("KXFUZZ_SEED", 7));
    let mut found = ewf_files(cases, seed);
    found.merge(kloxy_files(cases, seed + 100));
    found.assert_none("adapter-deep", seed);
}
