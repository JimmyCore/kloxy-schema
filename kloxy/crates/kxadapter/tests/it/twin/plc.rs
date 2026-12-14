//! The PLC data of a project (stations, cards, assignments, controllers) travels with the twin: it is written into the
//! project file beside the EWF project, and what only the EWF project changed there is taken over.

use super::{changed, snapshot};
use kxadapter::ewf::{open_twin, reread, write_back, WriteBack};
use kxmodel::edit::Book;
use kxmodel::{CardRec, PlacementId, PlcRecord, Signal, StationRec, UseRec};
use kxsdk::project::sidecar::{schema_path, sidecar_path, KProject};

/// A record about two placements of the sample (a station's CPU and a card), which the twin and the EWF project number alike.
fn record(name: &str, (cpu, card): (PlacementId, PlacementId)) -> PlcRecord {
    PlcRecord {
        stations: vec![StationRec { id: 1, cpu: Some(cpu), name: name.into(), bus_addr: Some(3), ..Default::default() }],
        cards: vec![CardRec { card, config: [("E3".to_string(), "T".to_string())].into(), settings: Default::default() }],
        uses: vec![UseRec { card: Some(card), station: 1, slot: 0, channel: "E3".into(), device: "-B1".into(), signal: Some(Signal::Pt1000) }],
        controllers: vec!["SPS1".into()],
    }
}

/// Two main placements of different devices of the twin.
fn two(t: &kxadapter::ewf::Twin) -> (PlacementId, PlacementId) {
    let devs = t.project.devices();
    let mut mains = devs.placements().iter().filter(|p| p.role == kxmodel::Role::Main && p.device.is_some());
    let a = mains.next().expect("a device");
    let b = mains.find(|p| p.device != a.device).expect("another device");
    (a.id, b.id)
}

fn sidecar(p: &kxtest::Projekt) -> std::path::PathBuf {
    let s = kxewf::session::Session::open(p.path()).unwrap();
    sidecar_path(&schema_path(&s).expect("a project folder"))
}

#[test]
fn the_record_of_the_twin_is_written_into_the_project_file_and_nothing_else_changes() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plc-write");
    let mut t = open_twin(p.path(), None).unwrap();
    let at = two(&t);
    let before = snapshot(p.path());
    assert!(t.project.set_plc(record("Heizung", at)));
    let done = write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert!(matches!(done, WriteBack::Done { saved: false, .. }), "{done:?}");
    let kp = KProject::load(&sidecar(&p)).expect("the project file");
    assert_eq!((kp.controllers.clone(), kp.plc.clone()), (vec!["SPS1".to_string()], PlcRecord { controllers: vec![], ..record("Heizung", at) }));
    let names = changed(&before, &snapshot(p.path()));
    assert!(names.iter().all(|n| n.ends_with(".kx.json")), "only the project file changed: {names:?}");
    // the same record again writes nothing; a record taken away empties the file's part of it
    let again = snapshot(p.path());
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert_eq!(changed(&again, &snapshot(p.path())), Vec::<String>::new());
    t.project.set_plc(PlcRecord::default());
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    let kp = KProject::load(&sidecar(&p)).expect("the project file");
    assert!(kp.plc.is_empty() && kp.controllers.is_empty());
}

#[test]
fn a_record_only_the_ewf_project_changed_is_taken_over_and_one_both_changed_stays() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plc-reread");
    let mut t = open_twin(p.path(), None).unwrap();
    let at = two(&t);
    t.project.set_plc(record("Heizung", at));
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    let path = sidecar(&p);
    // MacSchema's side: the project file gets another record
    let mut kp = KProject::load(&path).expect("the project file");
    kp.plc = PlcRecord { controllers: vec![], ..record("Lüftung", at) };
    kp.save(&path).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.project_taken.iter().any(|x| x == "SPS-Daten"), "{r:?}");
    assert_eq!(t.project.plc(), Some(&record("Lüftung", at)));
    // both change it, differently: the twin keeps its own and says so
    t.project.set_plc(record("Kälte", at));
    let mut kp = KProject::load(&path).expect("the project file");
    kp.plc = PlcRecord { controllers: vec![], ..record("Wasser", at) };
    kp.save(&path).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.left.iter().any(|l| l.contains("SPS-Daten")), "{r:?}");
    assert_eq!(t.project.plc(), Some(&record("Kälte", at)));
}

#[test]
fn the_cards_in_their_slots_go_into_the_project_file_and_come_back_by_what_ewf_numbers() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plc-seats");
    let mut t = open_twin(p.path(), None).unwrap();
    let (a, b) = two(&t);
    let devs = t.project.devices();
    let (card, carrier) = (devs.placement(a).and_then(|x| x.device).unwrap(), devs.placement(b).and_then(|x| x.device).unwrap());
    assert!(t.project.set_seat(card, Some((carrier, "2"))).unwrap());
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    let path = sidecar(&p);
    let kp = KProject::load(&path).expect("the project file");
    let seat = |kp: &KProject| kp.seats.iter().map(|s| (s.card, s.carrier, s.slot.clone())).collect::<Vec<_>>();
    assert_eq!(seat(&kp), vec![(card, carrier, "2".to_string())]);
    // MacSchema's side moves the card to another slot; the twin takes that
    let mut kp = kp;
    kp.set_seat(card, Some((carrier, "5")));
    kp.save(&path).unwrap();
    let r = reread(&mut t.project, &mut t.link, None).expect("read again");
    assert!(r.project_taken.iter().any(|x| x == "SPS-Daten"), "{r:?}");
    assert_eq!(t.project.seats(), vec![(card, carrier, "5".to_string())]);
    // and the twin takes it out again
    assert!(t.project.set_seat(card, None).unwrap());
    write_back(&mut t.project, &mut t.link, None).expect("written back");
    assert!(KProject::load(&path).expect("the project file").seats.is_empty());
}
