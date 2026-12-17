//! The plant model of the twin: converted from the sidecar, written back into it, and what the EWF project cannot hold;
//! with it what the schematic received from its project and its own project articles and data points.

use super::{changed, snapshot};
use kxadapter::ewf::{losses, open_twin, write_back, LossKind, LossList, TwinState, WriteBack};
use kxmodel::PlacementId;
use kxsdk::api::project::sidecar::{sidecar_path, KProject};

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
    assert!(list.lines()[0].contains("Textgruppe") && list.lines()[0].contains("nur in KXS"), "{:?}", list.lines());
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

#[test]
fn what_a_schematic_received_from_its_project_goes_into_the_twin_and_back_into_the_sidecar() {
    use kxkxp::file::{ReceivedFact, ReceivedRec, ReceivedValue};
    use kxsdk::api::project::solution::Fact;
    let p = kxtest::Projekt::mehrzweckhalle("twin-received");
    let value = |fact: ReceivedFact, v: &str| ReceivedValue { fact, value: v.into() };
    // from the sidecar into the twin
    let mut kp = KProject::load(&sidecar_path(p.path())).expect("the sidecar of the sample");
    kp.received.stamp = "7".into();
    kp.received.values.push((Fact::PlantName("L01".into()), "Lüftung Halle".into()));
    kp.save(&sidecar_path(p.path())).unwrap();
    let mut t = open_twin(p.path(), None).unwrap();
    let got = t.project.received().cloned().expect("the twin holds what the sidecar says");
    assert_eq!(got, ReceivedRec { stamp: "7".into(), values: vec![value(ReceivedFact::PlantName("L01".into()), "Lüftung Halle")] });
    // from the twin into the sidecar
    let mut more = got;
    more.values.push(value(ReceivedFact::Attribute("Projektname".into()), "Halle Nord"));
    assert!(t.project.set_received(more.clone()));
    write_back(&mut t.project, &mut t.link, None).unwrap();
    let back = KProject::load(&sidecar_path(p.path())).unwrap().received;
    let mut back = kxadapter::ewf::received_rec(&KProject { received: back, ..Default::default() }).expect("the sidecar holds it");
    // the sidecar keeps its values sorted
    let by_value = |v: &ReceivedValue| v.value.clone();
    back.values.sort_by_key(by_value);
    more.values.sort_by_key(by_value);
    assert_eq!(back, more);
}

#[test]
fn the_own_objects_of_a_schematic_without_a_project_go_into_the_twin_and_back_into_the_sidecar() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-own-objects");
    let own = "kloxy-project 1\nproject_article 1 article=\"PG16\" quantity=4\n";
    // from the sidecar into the twin
    let mut kp = KProject::load(&sidecar_path(p.path())).expect("the sidecar of the sample");
    kp.objects = own.into();
    kp.save(&sidecar_path(p.path())).unwrap();
    let mut t = open_twin(p.path(), None).unwrap();
    assert_eq!(t.project.own_objects(), own, "the twin holds what the sidecar says");
    // from the twin into the sidecar; none left takes them out of it
    let more = format!("{own}project_article 2 article=\"KS-M20\" quantity=2\n");
    assert!(t.project.set_own_objects(more.clone()));
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(KProject::load(&sidecar_path(p.path())).unwrap().objects, more);
    assert!(t.project.set_own_objects(String::new()));
    write_back(&mut t.project, &mut t.link, None).unwrap();
    assert_eq!(KProject::load(&sidecar_path(p.path())).unwrap().objects, "");
}
