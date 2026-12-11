//! The building structure and plants of the open project: an IFC model read in as one undo step, rooms taken as
//! locations, a plant serving rooms, a part that is in use kept.

use kxcore::buildings::{PlantIn, SpaceIn};
use kxcore::Workspace;
use kxproject::{Progress, SpaceKind};

const MODEL: &str = include_str!("../../../../kxproject/tests/it/project/mehrzweckhalle.ifc");

#[test]
fn an_ifc_model_becomes_the_structure_its_rooms_locations_and_a_plant_serves_them() {
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-buildings");
    let mut w = Workspace::open(p.path());
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    assert!(!w.project_structure().has_project);
    assert!(w.project_create().ok);

    let file = p.dir().join("mehrzweckhalle.ifc");
    std::fs::write(&file, MODEL).unwrap();
    let r = w.project_import_ifc(&file);
    assert!(r.ok, "{}", r.message);
    assert!(r.message.contains("14 neu"), "{}", r.message);
    let st = w.project_structure();
    assert_eq!(st.spaces.len(), 14);
    assert!(st.spaces.iter().all(|s| s.from_ifc));
    assert!(w.undo());
    assert!(w.project_structure().spaces.is_empty(), "the import is one undo step");
    assert!(w.redo());

    let st = w.project_structure();
    let id = |code: &str| st.spaces.iter().find(|s| s.code == code).unwrap().id;
    let r = w.project_locations_from(&[id("U.01"), id("U.02")]);
    assert!(r.ok, "{}", r.message);
    let st = w.project_structure();
    let heating_room = st.spaces.iter().find(|s| s.code == "U.01").unwrap();
    assert_eq!(heating_room.location, "++MZH.UG.U.01");

    // a heating plant serves the boiler room; the room cannot go while it does
    let r = w.project_plant_set(None, PlantIn { code: "=H12".into(), name: "Heizgruppe Nord".into(), progress: Progress::Planned, serves: vec![heating_room.id], ..PlantIn::default() });
    assert!(r.ok, "{}", r.message);
    let plant = w.project_structure().plants.into_iter().find(|x| x.code == "H12").expect("the new plant");
    assert_eq!((plant.code.as_str(), plant.serves.clone(), plant.status.as_str()), ("H12", vec![heating_room.id], "Geplant"));
    let r = w.project_space_remove(heating_room.id);
    assert!(!r.ok, "a room a plant serves stays");

    // a room edited by hand keeps its GlobalId, so the next import finds it
    let r = w.project_space_set(Some(heating_room.id), SpaceIn { kind: SpaceKind::Room, parent: heating_room.parent, code: "U.01".into(), name: "Heizung".into(), ..SpaceIn::default() });
    assert!(r.ok, "{}", r.message);
    let again = w.project_import_ifc(&file);
    assert!(again.message.contains("0 neu, 1 nachgeführt"), "{}", again.message);

    // a new zone by hand, then removed
    let building = id("MZH");
    assert!(w.project_space_set(None, SpaceIn { kind: SpaceKind::Zone, parent: Some(building), code: "Z9".into(), ..SpaceIn::default() }).ok);
    let zone = w.project_structure().spaces.iter().find(|s| s.code == "Z9").unwrap().id;
    assert!(w.project_space_remove(zone).ok);
    // a room cannot lie in a building
    assert!(!w.project_space_set(None, SpaceIn { kind: SpaceKind::Room, parent: Some(building), code: "X".into(), ..SpaceIn::default() }).ok);
}
