//! The own project articles and data points of a schematic without a project: a file of their own that exists only while
//! there are some, read back as written, and a change of them is an undo step.

use crate::format::fixture::{project, sheet, Dir};
use kxkxp::store::Project;
use kxkxp::Folder;
use kxmodel::edit::{History, Undo};

const OWN: &str = "kloxy-project 1\nproject_article 1 article=\"KS-M20\" quantity=4\n";

fn saved(d: &Dir) -> Folder {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    Folder::open(d.path()).unwrap()
}

#[test]
fn own_objects_have_a_file_only_while_there_are_some() {
    let d = Dir::new("objects-file");
    let mut p = Project::new(saved(&d));
    assert!(p.own_objects().is_empty() && !d.path().join("objects.kxp").exists(), "a schematic without own objects has no file");
    assert!(p.set_own_objects(OWN.into()));
    assert!(!p.set_own_objects(OWN.into()), "the same text changes nothing");
    let saved = p.folder.save().unwrap();
    assert!(saved.written.contains(&"objects.kxp".to_string()), "{saved:?}");
    let again = Project::new(Folder::open(d.path()).unwrap());
    assert_eq!(again.own_objects(), OWN, "the text reopens as it was");

    assert!(p.set_own_objects("  \n".into()), "a blank text takes them away");
    let saved = p.folder.save().unwrap();
    assert!(saved.removed.contains(&"objects.kxp".to_string()), "{saved:?}");
    assert!(!d.path().join("objects.kxp").exists());
}

#[test]
fn a_change_of_the_own_objects_is_an_undo_step() {
    let d = Dir::new("objects-undo");
    let mut p = Project::new(saved(&d));
    let start = p.mark();
    p.set_own_objects(OWN.into());
    let step = p.since(&start);
    assert!(!step.is_empty());
    step.revert(&mut p);
    assert_eq!(p.own_objects(), "", "undo takes them back");
    step.apply(&mut p);
    assert_eq!(p.own_objects(), OWN, "redo brings them again");
}
