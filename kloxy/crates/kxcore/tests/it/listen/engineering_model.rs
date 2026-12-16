//! The aggregates of a schematic belong to the project: the ones an older file keeps in the schematic move there with
//! one undo step, are saved in the project file and read back unchanged.

use kxcatalog::{Author, Catalog};
use kxcore::{exec, exec_arg, Workspace};
use kxproject::Project;

#[test]
fn the_aggregates_of_the_sample_project_are_taken_into_the_project_and_read_back_unchanged() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("take-aggregates");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    let in_schematic = w.doc.plant_model().expect("the plant model").aggregates.clone();
    assert!(in_schematic.len() >= 6, "the sample has its aggregates: {}", in_schematic.len());
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let aggregates = |f: &std::path::Path| Project::read(f).unwrap().objects().aggregates.iter().map(|(_, a)| (a.tag(), a.name.clone())).collect::<Vec<_>>();
    assert!(aggregates(&file).is_empty());

    let r = exec(&mut w, "proj.aggregates.take");
    assert!(r.ok && r.message.contains(&format!("{} Aggregate", in_schematic.len())), "{}", r.message);
    let taken = Project::read(&file).unwrap();
    assert_eq!(taken.objects().aggregates.iter().count(), in_schematic.len(), "saved in the project file");
    let first = &in_schematic[0];
    let tags = aggregates(&file);
    assert!(tags.contains(&(first.tag(), first.name.clone())), "{tags:?}");
    // every aggregate hangs on the plant of its code
    for (_, a) in taken.objects().aggregates.iter() {
        let plant = taken.objects().plants.get(a.plant).expect("the plant of the aggregate");
        assert!(in_schematic.iter().any(|x| x.anl == plant.code && x.tag() == a.tag()), "{} {}", plant.code, a.tag());
    }
    // read back the same, byte for byte
    let text = taken.to_text();
    assert_eq!(Project::from_text(&text).unwrap().to_text(), text);

    // the schematic keeps none any more: the model shows the same aggregates, now with the ids of the project
    let shown = w.doc.plant_model().expect("the plant model").aggregates.clone();
    assert_eq!(shown.len(), in_schematic.len());
    assert!(shown.iter().all(|a| a.id < 1 << 30), "ids of the project: {shown:?}");
    // the second time changes nothing
    let r = exec(&mut w, "proj.aggregates.take");
    assert!(r.ok && r.message.contains("keine eigenen"), "{}", r.message);
    assert_eq!(Project::read(&file).unwrap().to_text(), text);

    // one undo step takes the first take back, and the file with it
    assert!(w.undo());
    assert!(aggregates(&file).is_empty(), "undo takes the aggregates out of the project file");
    assert_eq!(w.doc.plant_model().unwrap().aggregates.len(), in_schematic.len(), "the schematic keeps them again");
    assert!(w.redo());
    assert_eq!(aggregates(&file).len(), in_schematic.len());
}

#[test]
fn a_new_aggregate_goes_to_the_project_file_in_the_step_of_its_command_and_a_proposal_holds_it_back() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("new-aggregate");
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let file = p.path().with_extension("kxp");
    let held = |f: &std::path::Path| Project::read(f).unwrap().objects().aggregates.iter().map(|(_, a)| (a.tag(), a.name.clone())).collect::<Vec<_>>();
    assert!(held(&file).is_empty());
    let temp = kxtest::Temp::new("new-aggregate-cat");
    let dir = temp.join("katalog");
    Catalog::init_with_seed(&dir, &Author("Test".into())).unwrap();
    let arg = format!("typ=PU;name=Heizgruppenpumpe;anlage=L01;katalog={}", dir.display());

    // the command writes the aggregates the schematic kept and the new one to the project, saved at once
    let shown = w.doc.plant_model().unwrap().aggregates.len();
    let r = exec_arg(&mut w, "pr.aggregate", Some(&arg));
    assert!(r.ok, "{}", r.message);
    assert_eq!(held(&file).len(), shown + 1);
    assert!(held(&file).contains(&("PU001".to_string(), "Heizgruppenpumpe".to_string())), "{:?}", held(&file));
    assert!(w.doc.kloxy.as_ref().unwrap().plant().aggregates.is_empty(), "the schematic keeps none");
    let model = w.doc.plant_model().unwrap();
    assert_eq!(model.aggregates.len(), shown + 1);
    assert!(model.aggregates.iter().all(|a| a.id < 1 << 30), "ids of the project");
    drop(model);

    // one undo step takes the project file and the schematic back together; redo does both again
    assert!(w.undo());
    assert!(held(&file).is_empty());
    assert_eq!(w.doc.plant_model().unwrap().aggregates.len(), shown, "the schematic keeps its own again");
    assert!(w.redo());
    assert_eq!(held(&file).len(), shown + 1);
    assert_eq!(w.doc.plant_model().unwrap().aggregates.len(), shown + 1);
}

#[test]
fn removing_an_aggregate_in_the_plant_model_removes_it_from_the_project_and_undo_gives_the_file_back() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("agg-remove");
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    assert!(exec(&mut w, "proj.aggregates.take").ok);
    let file = p.path().with_extension("kxp");
    let was = std::fs::read(&file).unwrap();
    let first = w.doc.project.as_ref().unwrap().project.objects().aggregates.iter().next().map(|(i, _)| i.as_u32()).unwrap();
    assert!(w.doc.plant_model().unwrap().aggregates.iter().any(|a| a.id == first), "the model's ids are the project's");
    let count = w.doc.plant_model().unwrap().aggregates.len();
    let r = exec_arg(&mut w, "pr.reconcile", Some(&format!("aktion=entfernen;id={first}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(Project::read(&file).unwrap().objects().aggregates.iter().count(), count - 1);
    assert!(w.undo());
    assert_eq!(std::fs::read(&file).unwrap(), was, "undo gives the project file back as it was");
}
