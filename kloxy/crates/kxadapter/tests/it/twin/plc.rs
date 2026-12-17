//! The PLC data of a project (stations, cards, assignments, controllers) travels with the twin: it is written into the
//! project file beside the EWF project, and what only the EWF project changed there is taken over.

use super::{changed, snapshot};
use kxadapter::ewf::companions::schema_path;
use kxadapter::ewf::{open_twin, reread, write_back, WriteBack};
use kxmodel::edit::{Book, Edit, SheetEdit, Store, Wires};
use kxmodel::{CardRec, PlacementId, PlcRecord, Signal, StationRec, UseRec};
use kxmodel::{Class, Role};
use kxsdk::api::project::sidecar::{sidecar_path, KProject};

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

/// The cards and CPUs of the project as (kind, `typ` of the project record, `typ` of the sheet symbol).
fn card_types(p: &std::path::Path) -> Vec<(String, String, String)> {
    let mut s = kxewf::session::Session::open(p).unwrap();
    let nums: Vec<i64> = s.page_nums().to_vec();
    let mut out = Vec::new();
    for num in nums {
        s.ensure_loaded(num).unwrap();
        let sheet_typ = |sym: i64| {
            s.doc(num)
                .and_then(|d| d.objects.iter().find(|o| o.raw_kind() == "Symb" && o.raw_int("sym") == Some(sym)).and_then(|o| o.rec.get_str("typ").map(|t| t.trim().to_string())))
                .unwrap_or_default()
        };
        let project = s.project().unwrap();
        for (i, r) in project.symbols().enumerate() {
            let kind = r.get_str("kind").map(|k| k.trim().to_string()).unwrap_or_default();
            let on_page = r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| project.page_by_index(i)).map(|x| x.num) == Some(num);
            if on_page && (kind == "MMod_D" || kind == "MMod_K") {
                let id = kxewf::project::rec_index(r);
                out.push((kind, r.get_str("typ").map(|t| t.trim().to_string()).unwrap_or_default(), sheet_typ(id)));
                let _ = i;
            }
        }
    }
    out
}

#[test]
fn a_new_and_a_moved_card_carry_their_type_in_the_project_record_as_ewf_does() {
    let p = kxtest::Projekt::mehrzweckhalle("twin-plc-typ");
    // what EWF itself wrote for the CPU of the sample: the type in the project record and on the sheet symbol
    let ewf = card_types(p.path());
    assert!(!ewf.is_empty() && ewf.iter().all(|(_, record, sheet)| !record.is_empty() && record == sheet), "{ewf:?}");

    let dir = p.dir().join("plc-library");
    let (root, _) = kxsdk::api::library::plc::ensure_library(&dir, kxplc::Catalog::bundled(), kxadapter::ewf::write_library).unwrap();
    // EWF finds the symbols of the PLC library, with the type they carry, as it does with the company library
    let lib_root = root.clone();
    let lookup: kxewf::session::SymbolLookupFn = std::sync::Arc::new(move |id: &str| kxewf::library::Library::open(&lib_root).find(id).and_then(|f| kxewf::library::SymbolFile::load(&f).ok()));
    let mut t = open_twin(p.path(), Some(lookup.clone())).unwrap();
    let id = kxsdk::api::library::plc::native_id(&dir, "PCD2.E110").expect("the card in the library");
    let card = kxadapter::ewf::read_library_symbol(&kxewf::library::Library::open(&root).find(&id).expect("the symbol")).unwrap();
    // the CPU of the sample moves, a new card comes
    let devs = t.project.devices();
    let cpu = devs.placements().iter().find(|x| x.class == Class::PlcModule && x.role == Role::Main).expect("the CPU of the sample");
    let sheet = t.project.open_sheet(103).expect("the sheet of the CPU");
    let view = Store::sheet(&t.project, sheet).unwrap().devices.iter().find(|d| d.placement == Some(cpu.id)).map(|d| d.id).expect("its view");
    t.project.apply(&Edit::Move { sheet, ids: vec![view], by: [20.0, 0.0], wires: Wires::Follow }).expect("moved");
    // the card stands on a sheet of its own, as a card page is drawn
    let form: kxmodel::edit::FormDef = t.project.folder.data.forms.iter().find_map(|f| f.definition()).expect("a form");
    let page = 990;
    let target = t.project.apply_sheet(&SheetEdit::Add { number: page, title: "Karte".into(), form: form.into() }).expect("the card page").expect("its sheet");
    let at = Store::sheet(&t.project, target).map(|m| [m.header.frame[0] + 160.0, m.header.frame[1] + m.header.frame[3] - 80.0]).unwrap();
    let placed = kxsdk::api::ops::place(&mut t.project, page, &card, at, None).expect("the card is placed");
    kxsdk::api::ops::apply(&mut t.project, page, |sheet| Edit::SetArticle { sheet, device: placed[0], article: "PCD2.E110".into() }).expect("typed");
    write_back(&mut t.project, &mut t.link, Some(lookup)).expect("written back");

    let mut now = card_types(p.path());
    now.sort();
    let mut want = ewf.clone();
    want.push(("MMod_D".into(), "PCD2.E110".into(), "PCD2.E110".into()));
    want.sort();
    assert_eq!(now, want);
}
