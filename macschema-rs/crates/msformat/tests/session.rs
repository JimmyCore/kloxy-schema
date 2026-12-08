//! End-to-end editing scenario on a copy of the sample project.

use msformat::library::{Library, SymbolFile};
use msformat::project::{rec_index, Project};
use msformat::session::Session;
use std::path::{Path, PathBuf};

fn vendor() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../vendor/ewf/referenz")
}

fn copy_dir(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst).unwrap();
    for e in std::fs::read_dir(src).unwrap().flatten() {
        let t = dst.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

fn sample_project() -> Option<PathBuf> {
    let p = vendor().join("MacSchema_Package/Inhalt in “Dokumente” bewegen/01_Schemas/01_Elektrotechnik/Schema_A3.ewf");
    p.exists().then_some(p)
}

#[test]
fn edit_project_and_reopen() {
    let Some(src) = sample_project() else { return };
    let base = std::env::temp_dir().join(format!("msformat-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let dir = base.join("Test.ewf");
    copy_dir(&src, &dir);

    let before = Project::open(&dir).unwrap();
    let findings_before = before.check().len();
    let n_sym_before = before.symbols().count();

    let lib = Library::open(&vendor().join("MacSchema_Data/Symbols.ewl"));
    let motor = SymbolFile::load(&lib.find("ETM019").expect("motor symbol")).unwrap();
    let klemme = SymbolFile::load(&lib.find("ETX009").expect("terminal")).unwrap();
    let klemme2 = SymbolFile::load(&lib.find("ETX010").expect("terminal 2")).unwrap();

    let mut s = Session::open(&dir).unwrap();
    s.ensure_loaded(11).unwrap();
    s.ensure_loaded(12).unwrap();
    let r = s.place_symbol(11, &motor, [1300.0, 400.0], None).unwrap();
    assert!(r.len() > 3);
    s.place_symbol(11, &klemme, [1300.0, 500.0], None).unwrap();
    s.place_symbol(11, &klemme2, [1320.0, 500.0], None).unwrap();
    s.add_line(11, [1300.0, 500.0], [1300.0, 400.0], &msformat::session::default_line_style());

    // delete first device on page 12
    let doc12 = s.doc(12).unwrap();
    let (gs, _) = doc12.groups()[0];
    s.delete_objects_slots(12, &[gs]);

    // new page from form
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    s.add_page(30, &form, "Neues Blatt").unwrap();
    let backup = s.save().unwrap();
    assert!(backup.is_some());

    // re-open and check
    let after = Project::open(&dir).unwrap();
    let ids: Vec<i64> = after.symbols().map(rec_index).collect();
    assert_eq!(ids, (1..=ids.len() as i64).collect::<Vec<_>>(), "Sym ids contiguous");
    assert!(after.page_by_num(30).is_some());
    let findings = after.check();
    assert!(findings.len() <= findings_before, "new inconsistencies: {findings:#?}");
    // motor (1) + terminal (1) + terminal (1) placed, at least one device deleted
    assert!(after.symbols().count() <= n_sym_before + 3);

    // the new terminal is linked to the first one (master) and has a Kle entry
    let last = after.symbols().last().unwrap();
    assert_eq!(last.get_str("kind").as_deref(), Some("mKle_X"));
    assert!(last.get_str("sym").is_some(), "sub terminal linked to master");
    assert!(last.get_str("kle").is_some());

    // every page still parses and round-trips
    for pg in &after.pages {
        let d = std::fs::read(after.page_path(pg.num)).unwrap();
        let doc = msformat::doc::Doc::parse(&d).unwrap();
        assert_eq!(doc.to_bytes(), d);
    }
    // render page 11 for visual inspection
    let doc = after.load_page(11).unwrap();
    let logos: Vec<_> = after.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
    std::fs::write(base.join("p11.svg"), msformat::svg::to_svg(&doc, &logos)).unwrap();
    let doc30 = after.load_page(30).unwrap();
    std::fs::write(base.join("p30.svg"), msformat::svg::to_svg(&doc30, &logos)).unwrap();
    eprintln!("output in {}", base.display());
}
