//! The plant model through a conversion: an EWF project to kloxy and back to a new EWF project keeps the aggregates and
//! the records of the principle diagram, with the symbols of the new project.

use super::open;
use kxadapter::ewf as convert;
use kxsdk::api::project::sidecar::{sidecar_path, KProject};

#[test]
fn the_plant_model_survives_the_way_to_kloxy_and_back_to_a_new_ewf_project() {
    let (mut s, p) = open("plant");
    let first = convert::to_kloxy(&mut s);
    let want = &first.data.plant;
    assert!(!want.aggregates.is_empty() && !want.princ_labels.is_empty() && !want.elec_refs.is_empty(), "the sample has a plant model");
    let form = kxtest::vendor("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let target = p.dir().join("Plant.ewf");
    let (back, report) = convert::to_ewf(&first.data, &first.sheets, p.path(), &form, &target).expect("written");
    assert!(!report.notes.iter().any(|n| n.contains("nur in KXS")), "nothing of the model is left out: {:?}", report.notes);

    let kept = KProject::load(&sidecar_path(&target)).expect("the new project has a sidecar").plant;
    assert_eq!(kept.aggregates, want.aggregates);
    assert_eq!((kept.next_id, &kept.retired), (want.next_id, &want.retired));
    assert_eq!(kept.princ_labels.len(), want.princ_labels.len());
    assert_eq!(kept.elec_refs.len(), want.elec_refs.len());
    // every record stands at a symbol of the new project that is the symbol it was at
    let (old, new) = (s.devices(), back.devices());
    for (a, b) in want.princ_labels.iter().chain(&want.elec_refs).zip(kept.princ_labels.iter().chain(&kept.elec_refs)) {
        assert_eq!((&a.aks, &a.lines, a.native), (&b.aks, &b.lines, b.native));
        let (x, y) = (old.placement(a.sym).expect("the old symbol"), new.placement(b.sym).expect("the new symbol"));
        assert_eq!((&x.name, x.class, x.role), (&y.name, y.class, y.role), "record {}", a.aks);
        assert_eq!(y.page, b.page, "the sheet of the record is the one of its symbol");
    }
    // and the new project reads as kloxy with the same model
    let mut back = back;
    assert_eq!(convert::to_kloxy(&mut back).data.plant, kept);
}

/// The conversion takes the project records it is given, not those of the project file: an open project that did not save
/// yet converts as it stands, for the plant model and for the settings kept with it.
#[test]
fn the_conversion_takes_the_given_project_records_instead_of_the_project_file() {
    let (mut s, p) = open("plant-given");
    let mut kp = KProject::load(&sidecar_path(p.path())).expect("the sample has a sidecar");
    kp.plant.aggregates.clear();
    kp.tag_profile = "81346-2009".into();
    let c = convert::to_kloxy_with(&mut s, Some(&kp));
    assert!(c.data.plant.aggregates.is_empty(), "the model is the given one");
    assert_eq!(c.data.project.tag_profile, "81346-2009");
    let file = convert::to_kloxy(&mut s);
    assert!(!file.data.plant.aggregates.is_empty(), "without records the project file counts");
    let dir = p.dir().join("Given.kxs");
    convert::write_kxs_with(&mut s, Some(&kp), &dir).expect("written");
    assert!(kxkxp::Folder::open(&dir).expect("read back").data.plant.aggregates.is_empty());
}
