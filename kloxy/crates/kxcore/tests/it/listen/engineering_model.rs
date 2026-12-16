//! The aggregates a schematic keeps go into the project's engineering model and stay there: taken once, found again as
//! the same, one undo step, saved in the project file and read back unchanged.

use kxcore::{exec, Workspace};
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
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains(&format!("{} von {}", in_schematic.len(), in_schematic.len())), "{}", r.message);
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

    // the second time changes nothing: they are all the same
    let r = exec(&mut w, "proj.aggregates.take");
    assert!(r.ok && r.message.contains("0 von") && r.message.contains("waren schon gleich da"), "{}", r.message);
    assert_eq!(Project::read(&file).unwrap().to_text(), text);

    // one undo step takes the first take back, and the file with it
    assert!(w.undo());
    assert!(aggregates(&file).is_empty(), "undo takes the aggregates out of the project file");
    assert!(w.redo());
    assert_eq!(aggregates(&file).len(), in_schematic.len());
}
