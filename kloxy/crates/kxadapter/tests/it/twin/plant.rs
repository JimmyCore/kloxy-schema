//! The plant model of the twin: converted from the sidecar, written back into it, and what the EWF project cannot hold.

use super::{changed, snapshot};
use kxadapter::ewf::{losses, open_twin, write_back, LossKind, LossList, TwinState, WriteBack};
use kxmodel::PlacementId;
use kxsdk::project::sidecar::{sidecar_path, KProject};

fn sidecar_plant(p: &kxtest::Projekt) -> kxmodel::PlantModel {
    KProject::load(&sidecar_path(p.path())).expect("the sidecar of the sample").plant
}

#[test]
fn the_twin_holds_the_plant_model_of_the_sidecar_in_its_own_file() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plant-made");
    let t = open_twin(p.path(), None).unwrap();
    let want = sidecar_plant(&p);
    assert!(!want.aggregates.is_empty() && !want.princ_labels.is_empty(), "the sample has a plant model with text groups");
    assert_eq!(t.project.plant(), &want);
    assert!(t.kxs.join("plant.json").is_file());
    // opened again from the files
    assert_eq!(open_twin(p.path(), None).unwrap().project.plant(), &want);
}

#[test]
fn a_changed_plant_model_goes_into_the_sidecar_with_nothing_else_touched() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plant-back");
    let mut t = open_twin(p.path(), None).unwrap();
    let mut model = t.project.plant().clone();
    model.aggregates[0].name = "Umbenannt".into();
    model.princ_labels[0].lines[0].text = "ZZ".into();
    assert!(t.project.set_plant(model.clone()));
    let before = snapshot(p.path());
    let done = write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(done, WriteBack::Done { saved: false, sheets: 0, losses: LossList::default() });
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "the project files stay");
    assert_eq!(sidecar_plant(&p), model);
    // written again: the same
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(sidecar_plant(&p), model);
}

#[test]
fn a_record_without_a_symbol_in_the_ewf_project_is_listed_and_not_written() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plant-loss");
    let mut t = open_twin(p.path(), None).unwrap();
    let mut model = t.project.plant().clone();
    let mut stray = model.princ_labels[0].clone();
    stray.sym = PlacementId::from_i64(99_999);
    model.princ_labels.push(stray);
    t.project.set_plant(model.clone());
    let list = losses(&mut t.project, &t.link, None).unwrap();
    assert_eq!(list.len(), 1, "{:?}", list.lines());
    assert_eq!((list.entries[0].kind, list.entries[0].sheet), (LossKind::Attribute, Some(model.princ_labels[0].page)));
    assert!(list.lines()[0].contains("Textgruppe") && list.lines()[0].contains("nur in kloxy"), "{:?}", list.lines());
    let WriteBack::Done { losses: written, .. } = write_back(&mut t.project, &mut t.link, None).unwrap() else { panic!("written") };
    assert_eq!(written, list);
    model.princ_labels.pop();
    assert_eq!(sidecar_plant(&p), model, "the sidecar has the records it can keep");
    assert_eq!(t.project.plant().princ_labels.len(), model.princ_labels.len() + 1, "the twin keeps the record");
}

#[test]
fn a_twin_made_before_it_kept_the_plant_model_takes_it_from_the_sidecar() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plant-old");
    let first = open_twin(p.path(), None).unwrap();
    let (kxs, want) = (first.kxs.clone(), first.project.plant().clone());
    drop(first);
    // a twin of the earlier kind: no file of the model, a link that does not know it
    std::fs::remove_file(kxs.join("plant.json")).unwrap();
    let mut link = kxadapter::ewf::EwfLink::read(&kxs).unwrap().unwrap();
    link.plant = false;
    link.write(&kxs).unwrap();
    let t = open_twin(p.path(), None).unwrap();
    assert_eq!(t.state, TwinState::Reused);
    assert_eq!(t.project.plant(), &want);
    assert!(t.link.plant && kxs.join("plant.json").is_file());
    // without the model it would have been written into the sidecar as an empty one
    let mut t = t;
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(sidecar_plant(&p), want);
}
