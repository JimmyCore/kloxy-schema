//! The building structure from an IFC model: read, imported by GlobalId, imported again after a change, and its rooms
//! as locations of the reference designation.

use kxproject::ifc;
use kxproject::*;

const MODEL: &str = include_str!("mehrzweckhalle.ifc");

fn space<'a>(p: &'a Project, code: &str) -> (Id<Space>, &'a Space) {
    p.objects().spaces.iter().find(|(_, s)| s.code == code).unwrap_or_else(|| panic!("no space {code}"))
}

#[test]
fn the_structure_of_the_sample_model_is_read_with_its_parts_and_their_places() {
    let m = ifc::read(MODEL).unwrap();
    let count = |k: SpaceKind| m.spaces.iter().filter(|s| s.kind == k).count();
    assert_eq!([count(SpaceKind::Site), count(SpaceKind::Building), count(SpaceKind::Floor), count(SpaceKind::Room), count(SpaceKind::Zone)], [1, 1, 3, 7, 2]);
    let by = |code: &str| m.spaces.iter().find(|s| s.code == code).unwrap();
    let guid = |code: &str| Some(by(code).guid.clone());
    assert_eq!(by("U.01").parent, guid("UG"));
    assert_eq!((by("U.01").name.as_str(), by("U.01").usage.as_str()), ("Heizzentrale", "Technik"));
    assert_eq!(by("E.01.1").parent, guid("EG"), "a room in a room lies on the floor");
    assert_eq!(by("E.01.1").name, "Geräteraum");
    assert_eq!(by("Z1").parent, guid("MZH"), "a zone over three floors lies in the building");
    assert_eq!(by("Z2").parent, guid("EG"), "a zone of one floor lies on the floor");
    assert_eq!(by("A1").register_id, "CH123456789012");
    assert_eq!(by("MZH").address, Address { street: "Sportweg 12".into(), postcode: "3999".into(), place: "Musterlingen".into(), region: "BE".into(), country: "CH".into() });
    let at = |code: &str| m.spaces.iter().position(|s| s.code == code).unwrap();
    assert!(at("A1") < at("MZH") && at("MZH") < at("EG") && at("EG") < at("E.01"), "parents first");
    assert!(m.notes.is_empty(), "{:?}", m.notes);
    assert!(ifc::read("kein ifc").unwrap_err().0.contains("keine IFC-Datei"));
}

#[test]
fn rooms_take_area_and_height_from_quantities_and_property_sets_in_their_units() {
    let m = ifc::read(MODEL).unwrap();
    let by = |code: &str| m.spaces.iter().find(|s| s.code == code).unwrap();
    let measures = |code: &str| (by(code).area_m2, by(code).height_m);
    assert_eq!(measures("U.01"), (Some(48.25), Some(3.1)), "base quantities");
    assert_eq!(measures("E.01"), (Some(612.5), Some(7.0)), "the net area before the gross one, a height in millimetres");
    assert_eq!(measures("E.02"), (Some(22.0), Some(2.6)), "the common property set");
    assert_eq!(measures("E.03"), (Some(21.5), None));
    assert_eq!(measures("U.02"), (None, None));
    assert_eq!(by("Z2").area_m2, Some(43.5), "a zone sums its rooms");
    assert_eq!(by("Z1").area_m2, None, "not while one of its rooms has no area");

    let mut p = Project::new();
    let (r, _) = ifc::import(&mut p, &m).unwrap();
    assert_eq!(r.incomplete.len(), 4, "{:?}", r.incomplete);
    assert!(r.message().contains("4 Räume ohne Fläche oder Höhe"), "{}", r.message());
    let (_, hall) = space(&p, "E.01");
    assert_eq!((hall.area_m2, hall.height_m, ifc::missing_measures(hall)), (Some(612.5), Some(7.0), None));
    assert_eq!(ifc::missing_measures(space(&p, "E.03").1), Some("Höhe fehlt"));
    assert_eq!(ifc::missing_measures(space(&p, "U.02").1), Some("Fläche und Höhe fehlen"));
    assert_eq!(ifc::missing_measures(space(&p, "Z1").1), None, "only rooms are asked for");
}

#[test]
fn importing_again_updates_by_global_id_and_keeps_what_the_model_lost() {
    let mut p = Project::new();
    let (r, deltas) = ifc::import(&mut p, &ifc::read(MODEL).unwrap()).unwrap();
    assert_eq!((r.added, r.updated), (14, 0));
    invariants::check(&p).unwrap();
    let (eg, _) = space(&p, "EG");
    assert_eq!(space(&p, "E.01.1").1.parent, Some(eg));

    // the same model again changes nothing
    let (again, d) = ifc::import(&mut p, &ifc::read(MODEL).unwrap()).unwrap();
    assert_eq!((again.added, again.updated, d.len()), (0, 0, 0));

    // a renamed room is updated, a room gone from the model stays and is reported, a new one comes
    let changed = MODEL
        .replace("'Halle'", "'Dreifachhalle'")
        .replace("#31=IFCSPACE", "#31=IFCWALL")
        .replace("#36=IFCSPACE", "#37=IFCSPACE('0Spce00000000000000O02',$,'O.02',$,'Technik',$,$,'Serverraum',.ELEMENT.,.INTERNAL.,$);\n#36=IFCSPACE");
    let changed = changed.replace("(#36)", "(#36,#37)");
    let (r, d) = ifc::import(&mut p, &ifc::read(&changed).unwrap()).unwrap();
    assert_eq!((r.added, r.updated), (1, 1));
    assert_eq!(r.missing, vec![p.label(space(&p, "U.02").0.into())]);
    assert_eq!(space(&p, "E.01").1.name, "Dreifachhalle");
    assert!(r.message().contains("1 nicht mehr im Modell"));

    // undone step by step, the project is empty again
    for delta in d.iter().rev().chain(deltas.iter().rev()) {
        p.revert(delta).unwrap();
    }
    assert!(p.objects().spaces.iter().next().is_none());
}

#[test]
fn a_second_room_with_the_same_number_gets_a_free_code() {
    let mut p = Project::new();
    let twice = MODEL.replace("'E.03'", "'E.02'");
    let (r, _) = ifc::import(&mut p, &ifc::read(&twice).unwrap()).unwrap();
    assert_eq!(r.added, 14);
    assert!(p.objects().spaces.iter().any(|(_, s)| s.code == "E.02-2"));
    assert!(r.notes.iter().any(|n| n.contains("E.02-2")), "{:?}", r.notes);
    invariants::check(&p).unwrap();
}

#[test]
fn rooms_become_locations_named_by_their_floor_and_building() {
    let mut p = Project::new();
    ifc::import(&mut p, &ifc::read(MODEL).unwrap()).unwrap();
    let rooms: Vec<Id<Space>> = ["U.01", "E.02"].iter().map(|c| space(&p, c).0).collect();
    let (n, _) = ifc::locations_from(&mut p, &rooms).unwrap();
    assert_eq!(n, 5, "building, two floors, two rooms");
    invariants::check(&p).unwrap();
    let loc = |code: &str| p.objects().locations.iter().find(|(_, l)| l.code == code).unwrap_or_else(|| panic!("no location {code}"));
    let (_, building) = loc("MZH");
    let (_, room) = loc("MZH.UG.U.01");
    assert_eq!(building.kind, LocationKind::Building);
    assert!(loc("MZH.EG").1.within.is_none(), "higher locations do not nest");
    assert_eq!((room.kind, room.level, room.name.as_str()), (LocationKind::Room, LocationLevel::Higher, "Heizzentrale"));
    assert_eq!(room.designation(), "++MZH.UG.U.01");
    assert_eq!(room.space, Some(rooms[0]));

    // a part that has its location keeps it
    let (again, d) = ifc::locations_from(&mut p, &rooms).unwrap();
    assert_eq!((again, d.len()), (0, 0));
}
