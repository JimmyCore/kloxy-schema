//! The PLC record of a project: it comes into the kloxy copy of an EWF project from its project file, the earlier shape of
//! that file reads as the same record, and undo takes it back with the step that changed it.

use super::open;
use kxadapter::ewf as convert;
use kxmodel::edit::{History, Undo};
use kxmodel::{CardRec, PlacementId, PlcRecord, Signal, StationRec, UseRec};
use kxsdk::project::sidecar::{schema_path, sidecar_path, KProject};

fn record() -> PlcRecord {
    PlcRecord {
        stations: vec![StationRec { id: 1, cpu: Some(PlacementId::from_i64(7)), name: "Heizung".into(), bus_addr: Some(3), ..Default::default() }],
        cards: vec![CardRec { card: PlacementId::from_i64(8), config: [("E3".to_string(), "T".to_string())].into(), settings: Default::default() }],
        uses: vec![UseRec { card: Some(PlacementId::from_i64(8)), station: 1, slot: 0, channel: "E3".into(), device: "-B1".into(), signal: Some(Signal::Pt1000) }],
        controllers: vec!["SPS1".into()],
    }
}

#[test]
fn the_record_of_the_project_file_comes_into_the_kloxy_copy_whatever_shape_the_file_has() {
    let (mut s, _p) = open("plc-record");
    let path = sidecar_path(&schema_path(&s).expect("a project folder"));
    // the earlier shape: the whole station data under `plc`
    let legacy = r#"{"version":1,"schema":"x.ewf","attributes":[],"controllers":["SPS1"],"plc":{"stations":[{"id":1,"tag":"-A1","name":"Heizung","family":"saia.pcd2","head":"PCD2.M4560","bus_addr":3,"sym":7,
        "modules":[{"slot":0,"typ":"PCD2.W340","config":{"E3":"T"},"sym":8}],
        "uses":[{"slot":0,"channel":"E3","dp":"L01.TF21","device":"-B1","signal":"Pt1000"}]}]}}"#;
    std::fs::write(&path, legacy).unwrap();
    let from_legacy = convert::to_kloxy(&mut s).data.project.plc;
    assert_eq!(from_legacy, Some(record()));
    // the record as it is kept now reads and writes the same
    let kp = KProject::load(&path).expect("the file reads");
    assert_eq!(kp.plc, PlcRecord { controllers: vec![], ..record() });
    kp.save(&path).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("\"cards\""), "saved in the new shape");
    assert_eq!(convert::to_kloxy(&mut s).data.project.plc, Some(record()));
}

#[test]
fn undo_takes_the_record_back_and_redo_brings_it_again() {
    let (mut s, p) = open("plc-undo");
    let c = convert::to_kloxy(&mut s);
    assert_eq!(c.data.project.plc, None, "the sample has no PLC record");
    let mut folder = kxkxp::Folder::create(&p.dir().join("copy.kxs"), c.data);
    for f in c.sheets {
        folder.put_sheet(f);
    }
    let mut k = kxkxp::store::Project::new(folder);
    let mark = k.mark();
    assert!(k.set_plc(record()));
    assert!(!k.set_plc(record()), "the same record changes nothing");
    let step = k.since(&mark);
    assert!(!step.is_empty());
    assert_eq!(step.revert(&mut k), 0);
    assert_eq!(k.plc(), None);
    assert_eq!(step.apply(&mut k), 0);
    assert_eq!(k.plc(), Some(&record()));
    // somebody else changed it since: the step does not overwrite that, and counts it
    k.set_plc(PlcRecord { controllers: vec!["SPS9".into()], ..Default::default() });
    assert_eq!(step.revert(&mut k), 1);
    assert_eq!(k.plc().map(|r| r.controllers.clone()), Some(vec!["SPS9".to_string()]));
}
