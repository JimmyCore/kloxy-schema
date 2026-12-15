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
    let hall = st.spaces.iter().find(|s| s.code == "E.01").unwrap();
    assert_eq!((hall.area_m2, hall.height_m, hall.missing), (Some(612.5), Some(7.0), None));
    let store = st.spaces.iter().find(|s| s.code == "E.01.1").unwrap();
    assert_eq!(store.missing, Some("Fläche und Höhe fehlen"));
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

    // the measures of a room from the model stay those of the model; a room by hand takes its own
    let st = w.project_structure();
    assert_eq!(st.spaces.iter().find(|s| s.code == "U.01").unwrap().area_m2, Some(48.25));
    let eg = id("EG");
    assert!(w.project_space_set(None, SpaceIn { kind: SpaceKind::Room, parent: Some(eg), code: "E.09".into(), area_m2: Some(12.5), height_m: Some(2.8), ..SpaceIn::default() }).ok);
    let own = w.project_structure().spaces.into_iter().find(|s| s.code == "E.09").unwrap();
    assert_eq!((own.area_m2, own.height_m, own.missing), (Some(12.5), Some(2.8), None));
    assert!(w.project_space_remove(own.id).ok);

    // a new zone by hand, then removed
    let building = id("MZH");
    assert!(w.project_space_set(None, SpaceIn { kind: SpaceKind::Zone, parent: Some(building), code: "Z9".into(), ..SpaceIn::default() }).ok);
    let zone = w.project_structure().spaces.iter().find(|s| s.code == "Z9").unwrap().id;
    assert!(w.project_space_remove(zone).ok);
    // a room cannot lie in a building
    assert!(!w.project_space_set(None, SpaceIn { kind: SpaceKind::Room, parent: Some(building), code: "X".into(), ..SpaceIn::default() }).ok);
}

#[test]
fn a_plant_says_who_takes_which_part_of_the_work_and_a_device_can_differ() {
    use kxcore::buildings::{DeviceScopesIn, ScopeIn};
    use kxproject::addressbook::BookCompany;
    use kxproject::{Company, PartyRole, Scope};
    let p = kxtest::Projekt::mehrzweckhalle("kxcore-scopes");
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Elektro Muster AG".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Installer, &key, &[]).ok);

    let st = w.project_structure();
    let (installer, label) = st.parties.first().cloned().expect("the installer");
    assert_eq!(label, "Installateur: Elektro Muster AG");
    assert_eq!(st.scope_kinds.len(), 5);
    // the plant of the schematic knows its devices
    let plant = st.plants.iter().find(|x| !x.device_tags.is_empty()).unwrap_or_else(|| panic!("a plant with devices: {:?}", st.plants.iter().map(|x| &x.code).collect::<Vec<_>>())).clone();
    let tag = plant.device_tags[0].clone();

    let supply = |party| ScopeIn { scope: Scope::Supply, party };
    let x = PlantIn {
        code: plant.code.clone(),
        name: plant.name.clone(),
        progress: plant.progress,
        scopes: vec![supply(installer), ScopeIn { scope: Scope::Wiring, party: installer }],
        devices: vec![DeviceScopesIn { tag: format!("-{tag}"), scopes: vec![ScopeIn { scope: Scope::Commissioning, party: installer }] }, DeviceScopesIn { tag: "X9".into(), scopes: vec![] }],
        ..PlantIn::default()
    };
    let r = w.project_plant_set(Some(plant.id), x.clone());
    assert!(r.ok, "{}", r.message);
    let back = w.project_structure().plants.into_iter().find(|y| y.id == plant.id).unwrap();
    assert_eq!(back.scopes.len(), 2);
    assert_eq!(
        back.devices,
        vec![DeviceScopesIn { tag: tag.clone(), scopes: vec![ScopeIn { scope: Scope::Commissioning, party: installer }] }],
        "the tag without prefix, a device without own parts dropped"
    );
    assert!(w.undo());
    assert!(w.project_structure().plants.into_iter().find(|y| y.id == plant.id).unwrap().scopes.is_empty());

    // the same part twice on the plant is refused
    let twice = PlantIn { scopes: vec![supply(installer), supply(installer)], devices: vec![], ..x };
    assert!(!w.project_plant_set(Some(plant.id), twice).ok);
}

#[test]
fn a_renamed_device_keeps_its_exception_in_the_scope_split() {
    renamed_keeps_exception("kxcore-scopes-rename", |n| n > 1);
}

/// A device drawn once takes its tag record along when its only symbol gets another tag.
#[test]
fn a_renamed_device_with_one_view_keeps_its_exception() {
    renamed_keeps_exception("kxcore-scopes-rename-one", |n| n == 1);
}

/// Gives a device whose number of views `views` accepts an exception, renames it at its main symbol and checks the
/// exception follows, also through undo and redo.
fn renamed_keeps_exception(name: &str, views: fn(usize) -> bool) {
    use kxcore::buildings::{DeviceScopesIn, ScopeIn};
    use kxproject::addressbook::BookCompany;
    use kxproject::{Company, PartyRole, Scope};
    let p = kxtest::Projekt::mehrzweckhalle(name);
    let _here = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    let key = w.address_book_set("", BookCompany { company: Company { name: "Elektro Muster AG".into(), ..Company::default() }, ..BookCompany::default() }).unwrap().key;
    assert!(w.project_party_add(PartyRole::Installer, &key, &[]).ok);
    let st = w.project_structure();
    let installer = st.parties[0].0;
    // a device with several views: typing a tag at its main view renames the device
    let devices = w.doc.book().unwrap().devices();
    let several = |t: &String| devices.by_tag(t).is_some_and(|d| views(d.placements.len()) && devices.placements_of(d.id).any(|p| p.role == kxmodel::Role::Main && p.master.is_none()));
    let plant = st.plants.iter().find(|x| x.device_tags.iter().any(several)).expect("a plant with such a device").clone();
    let tag = plant.device_tags.iter().find(|t| several(t)).unwrap().clone();
    let own = |tag: &str| DeviceScopesIn { tag: tag.into(), scopes: vec![ScopeIn { scope: Scope::Commissioning, party: installer }] };
    let x = PlantIn { code: plant.code.clone(), name: plant.name.clone(), progress: plant.progress, devices: vec![own(&tag)], ..PlantIn::default() };
    assert!(w.project_plant_set(Some(plant.id), x).ok);
    let exceptions = |w: &Workspace| w.project_structure().plants.into_iter().find(|y| y.id == plant.id).unwrap().devices;

    // select the device and give it another tag
    let device = devices.by_tag(&tag).expect("the device");
    let placement = devices.placements_of(device.id).find(|p| p.role == kxmodel::Role::Main).expect("its main placement").clone();
    let symbol = w.doc.model(placement.page).unwrap().devices.iter().find(|d| d.placement == Some(placement.id)).expect("its symbol").symbol;
    w.select_ids(placement.page, [symbol]);
    let new = format!("{}99", tag.trim_end_matches(|c: char| c.is_ascii_digit()));
    let r = kxcore::exec_arg(&mut w, "dev.tag", Some(&format!("-{new}")));
    assert!(r.ok, "{}", r.message);
    assert_eq!(exceptions(&w), vec![own(&new)], "the exception went with the tag");
    assert!(w.undo());
    assert_eq!(exceptions(&w), vec![own(&tag)], "undo brings the old tag back with it");
    assert!(w.redo());
    assert_eq!(exceptions(&w), vec![own(&new)]);
}

#[test]
fn a_plant_of_another_schematic_is_shown_with_its_schematic_and_without_the_devices_of_the_open_one() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("buildings-plant-home");
    let second = p.dir().join("Schrank 2").join("Halle_Sued.ewf");
    kxtest::copy_dir(p.path(), &second);
    let mut w = Workspace::open(p.path());
    assert!(w.project_create().ok);
    w.save().unwrap();
    drop(w);
    let mut w2 = Workspace::open(&second);
    let r = w2.project_add_to(&p.path().with_extension("kxp"));
    assert!(r.ok && r.message.contains("Neu im Projekt"), "{}", r.message);

    // the copy draws the same codes: each code is there twice, once per schematic
    let plants = w2.project_structure().plants;
    let (here, there): (Vec<_>, Vec<_>) = plants.iter().partition(|x| x.here);
    assert!(!here.is_empty() && here.len() == there.len(), "{plants:?}");
    assert!(here.iter().all(|x| x.schematic.starts_with("Halle_Sued")), "{here:?}");
    assert!(there.iter().all(|x| x.schematic.starts_with("Mehrzweckhalle_Nord") && x.device_tags.is_empty()), "{there:?}");
    assert!(here.iter().any(|x| !x.device_tags.is_empty()), "the open schematic's devices are on its own plants");
}
