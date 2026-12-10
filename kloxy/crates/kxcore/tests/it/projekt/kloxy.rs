//! The command that converts the open project into the kloxy format.

use kxcore::{exec, Workspace};

#[test]
fn the_project_is_converted_next_to_itself_and_never_over_an_existing_one() {
    let p = kxtest::Projekt::mehrzweckhalle("tokloxy");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let r = exec(&mut w, "file.tokloxy");
    assert!(r.ok, "{}", r.message);
    let dir = p.path().with_extension("kxs");
    assert!(r.message.contains("In kloxy umgewandelt"), "{}", r.message);
    let back = kxkxp::Folder::open(&dir).expect("a kloxy schematic");
    assert_eq!(back.data.project.sheets.len(), w.doc.session.as_ref().unwrap().page_nums().len());
    let again = exec(&mut w, "file.tokloxy");
    assert!(!again.ok && again.message.contains("gibt es schon"), "{}", again.message);
}
