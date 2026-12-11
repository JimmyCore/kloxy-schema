//! Mutation fuzzing of the kloxy readers: written files damaged in a seeded way, each fed to the readers, which must
//! return an error or a result, never panic or hang.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::drawing::Drawing;
use kxkxp::store::Project;
use kxkxp::template::SheetTemplate;
use kxkxp::Folder;
use kxmodel::edit::Store;
use kxmodel::{ElementId, SheetId};
use kxtest::fuzz;
use std::path::Path;
use std::time::Duration;

/// Time one input may take. A real project reads in milliseconds even in a debug build.
const LIMIT: Duration = Duration::from_secs(10);

/// What a project is read for: the book, every sheet, its model and picture, the register.
fn read_folder(dir: &Path) {
    let folder = match Folder::open(dir) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut p = Project::new(folder);
    let _ = p.load_all();
    let ids: Vec<u32> = p.folder.data.project.sheets.iter().map(|s| s.id).collect();
    for id in ids {
        let id = SheetId::from_u32(id);
        let _ = Store::sheet(&p, id).map(|m| (m.devices.len(), m.what.len()));
        let _ = p.draw(id);
        let _ = p.wire_geometry(id);
        let _ = p.folder.stored(id.as_u32());
    }
    let _ = kxkxp::model::devices(&p.folder.data);
}

fn saved(tag: &str) -> Dir {
    let d = Dir::new(tag);
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    d
}

fn damaged_file(file: &str, cases: usize, seed: u64) -> fuzz::Found {
    let d = saved(&format!("fuzz-{}", file.replace('/', "-")));
    let target = d.path().join(file);
    let original = std::fs::read(&target).unwrap();
    let dir = d.path().to_path_buf();
    let name = format!("kxs-{}", file.replace('/', "-"));
    let found = fuzz::run(&name, std::slice::from_ref(&original), 0, cases, seed, LIMIT, {
        let target = target.clone();
        move |data| {
            std::fs::write(&target, data).unwrap();
            read_folder(&dir);
        }
    });
    std::fs::write(&target, &original).unwrap();
    found
}

/// The kept drawing of a part of the sheet.
fn drawing_text() -> String {
    let f = sheet(2, 102);
    let ids: Vec<ElementId> = f.head.order.iter().map(|i| ElementId::from_u32(*i)).collect();
    Drawing::of(&f, &project(), &ids).to_text()
}

#[test]
fn a_damaged_project_file_opens_or_is_refused() {
    damaged_file("project.json", 150, 1).assert_none("kxs-project", 1);
}

#[test]
fn a_damaged_register_opens_or_is_refused() {
    let mut found = damaged_file("devices.jsonl", 60, 2);
    found.merge(damaged_file("placements.jsonl", 60, 3));
    found.merge(damaged_file("potentials.jsonl", 40, 4));
    found.merge(damaged_file("symbols.jsonl", 40, 5));
    found.assert_none("kxs-register", 2);
}

#[test]
fn a_damaged_sheet_file_opens_or_is_refused() {
    damaged_file("sheets/102.jsonl", 200, 6).assert_none("kxs-sheet", 6);
}

#[test]
fn a_damaged_drawing_is_read_or_refused() {
    let found = fuzz::run("kxd", &[drawing_text().into_bytes()], 0, 300, 7, LIMIT, |data| {
        if let Ok(d) = Drawing::from_text(&String::from_utf8_lossy(data)) {
            let _ = (d.bbox(), d.to_text());
        }
    });
    found.assert_none("kxd", 7);
}

#[test]
fn a_damaged_template_is_read_or_refused() {
    let template = SheetTemplate { title: "Steuerung".into(), form: project().forms.first().cloned(), drawing: Drawing::from_text(&drawing_text()).unwrap(), ..Default::default() };
    let found = fuzz::run("kxt", &[template.to_text().into_bytes()], 0, 300, 8, LIMIT, |data| {
        if let Ok(t) = SheetTemplate::from_text(&String::from_utf8_lossy(data)) {
            let _ = (t.drawing.bbox(), t.to_text());
        }
    });
    found.assert_none("kxt", 8);
}

#[test]
#[ignore = "tief: 5000 damaged inputs per file of a project and per drawing, a few minutes"]
fn tief_damaged_files_never_panic() {
    let env = |k: &str, d: u64| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (cases, seed) = (env("KXFUZZ_CASES", 5000) as usize, env("KXFUZZ_SEED", 7));
    let mut found = fuzz::Found::default();
    for (n, file) in ["project.json", "devices.jsonl", "placements.jsonl", "potentials.jsonl", "symbols.jsonl", "forms.jsonl", "sheets/101.jsonl", "sheets/102.jsonl"].iter().enumerate() {
        found.merge(damaged_file(file, cases, seed + n as u64));
    }
    found.merge(fuzz::run("kxt-deep", &[SheetTemplate::default().to_text().into_bytes()], 0, cases, seed, LIMIT, |data| {
        let _ = SheetTemplate::from_text(&String::from_utf8_lossy(data));
    }));
    found.merge(fuzz::run("kxd-deep", &[drawing_text().into_bytes()], 0, cases, seed, LIMIT, |data| {
        let _ = Drawing::from_text(&String::from_utf8_lossy(data));
    }));
    found.assert_none("kxs-deep", seed);
}
