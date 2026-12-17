//! The sheets a list was written to (the table sheets) travel with the twin: they are kept in the project file beside the
//! EWF project, and what only the EWF project changed there is taken over.

use super::{changed, snapshot};
use kxadapter::ewf::companions::schema_path;
use kxadapter::ewf::{open_twin, reread, write_back, WriteBack};
use kxsdk::api::project::sidecar::{sidecar_path, KProject};

fn sidecar(p: &kxtest::Projekt) -> std::path::PathBuf {
    let s = kxewf::session::Session::open(p.path()).unwrap();
    sidecar_path(&schema_path(&s).expect("a project folder"))
}

#[test]
fn the_table_sheets_of_the_twin_are_written_into_the_project_file_by_sheet_number_and_nothing_else_changes() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-tables-write");
    let mut t = open_twin(p.path(), None).unwrap();
    let (a, b) = (t.project.sheet_numbered(101).expect("sheet 101"), t.project.sheet_numbered(102).expect("sheet 102"));
    let before = snapshot(p.path());
    assert!(t.project.set_table_sheets("parts", &[a, b]));
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert!(matches!(done, WriteBack::Done { saved: false, .. }), "{done:?}");
    let kp = KProject::load(&sidecar(&p)).expect("the project file");
    assert_eq!(kp.table_pages.get("parts"), Some(&vec![101, 102]));
    let names = changed(&before, &snapshot(p.path()));
    assert!(names.iter().all(|n| n.ends_with(".kx.json")), "only the project file changed: {names:?}");
    // the same marks again write nothing; marks taken away empty the file's part
    let again = snapshot(p.path());
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert_eq!(changed(&again, &snapshot(p.path())), Vec::<String>::new());
    t.project.set_table_sheets("parts", &[]);
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert!(KProject::load(&sidecar(&p)).expect("the project file").table_pages.is_empty());
}

#[test]
fn table_sheets_only_the_ewf_project_changed_are_taken_over_and_those_both_changed_stay() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-tables-reread");
    let mut t = open_twin(p.path(), None).unwrap();
    let path = sidecar(&p);
    // MacSchema's side: the project file marks a sheet as table sheet
    let mut kp = KProject::load(&path).unwrap_or_else(|| panic!("no project file"));
    kp.table_pages.insert("io".into(), vec![102]);
    kp.save(&path).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.project_taken.iter().any(|x| x == "Listenblätter"), "{r:?}");
    assert_eq!(t.project.table_sheets("io"), vec![t.project.sheet_numbered(102).unwrap()]);
    // both change it, differently: the twin keeps its own and says so
    t.project.set_table_sheets("io", &[t.project.sheet_numbered(101).unwrap()]);
    let mut kp = KProject::load(&path).unwrap();
    kp.table_pages.insert("io".into(), vec![103]);
    kp.save(&path).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.left.iter().any(|l| l.contains("Listen")), "{r:?}");
    assert_eq!(t.project.table_sheets("io"), vec![t.project.sheet_numbered(101).unwrap()]);
}
