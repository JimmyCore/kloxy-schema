//! The plant model as part of the undo history: each step takes back only itself.

use crate::format::fixture::{plant, project, sheet, Dir};
use kxkxp::store::Project;
use kxkxp::Folder;
use kxmodel::edit::{History, Undo};
use kxmodel::PlantModel;

fn opened(d: &Dir) -> Project {
    let mut f = Folder::create(d.path(), project());
    f.put_sheet(sheet(1, 101));
    f.put_sheet(sheet(2, 102));
    f.save().unwrap();
    Project::new(Folder::open(d.path()).unwrap())
}

#[test]
fn rewind_restores_allocators_even_for_a_sheet_loaded_after_the_mark() {
    let d = Dir::new("rewind-ids");
    let mut p = opened(&d);
    let first = p.folder.read(1).unwrap().clone();
    let second = p.folder.stored(2).unwrap();
    let plant = p.plant().clone();
    let mark = p.mark();
    p.folder.sheet(1).unwrap().head.next_id += 1;
    p.folder.sheet(2).unwrap().head.next_id += 2;
    p.folder.data.plant.next_id += 3;
    p.rewind(mark);
    assert_eq!(p.folder.loaded(1), Some(&first));
    assert_eq!(p.folder.loaded(2), Some(&second));
    assert_eq!(p.plant(), &plant);
}

#[test]
fn a_change_of_the_plant_model_is_one_undo_step_that_takes_back_only_itself() {
    let d = Dir::new("plant-undo");
    let mut p = opened(&d);
    let start = p.mark();
    assert!(p.set_plant(plant()));
    assert!(!p.set_plant(plant()), "the same model changes nothing");
    let first = p.since(&start);
    assert!(!first.is_empty());

    // a second step: another aggregate and a retired number
    let mid = p.mark();
    let mut m = p.plant().clone();
    let mut more = m.aggregates[0].clone();
    (more.id, more.num) = (2, "002".into());
    m.aggregates.push(more);
    m.next_id = 3;
    m.retired.push("L01/PU/003".into());
    m.princ_labels.clear();
    p.set_plant(m);
    let second = p.since(&mid);

    assert_eq!(second.revert(&mut p), 0);
    assert_eq!(p.plant().aggregates.len(), 1, "the second aggregate went");
    assert_eq!(p.plant().princ_labels.len(), 1, "the text group is back");
    assert!(p.plant().retired.contains(&"L01/PU/003".to_string()) && p.plant().next_id == 3, "a number once handed out is never given again");

    assert_eq!(first.revert(&mut p), 0);
    assert!(p.plant().aggregates.is_empty() && p.plant().princ_labels.is_empty() && p.plant().dp_marks.is_empty() && p.plant().elec_refs.is_empty());
    assert_eq!(first.apply(&mut p), 0);
    assert_eq!(p.plant().aggregates.len(), 1);
    assert_eq!(p.plant().dp_marks, plant().dp_marks);
}

#[test]
fn undo_leaves_what_someone_else_changed_since() {
    let d = Dir::new("plant-merge");
    let mut p = opened(&d);
    let start = p.mark();
    p.set_plant(plant());
    let step = p.since(&start);
    // since then the name of the aggregate changed
    let mut m = p.plant().clone();
    m.aggregates[0].name = "Andere".into();
    p.set_plant(m);
    assert_eq!(step.revert(&mut p), 0, "the aggregate that went with this step goes");
    assert_eq!(p.plant(), &PlantModel { next_id: 2, retired: vec!["L01/PU/002".into()], ..PlantModel::default() });
}
