//! A data point of the project file is a demand of the PLC: a channel is bound to its key, the data point list shows
//! the channel, and the binding stays in the PLC project of the schematic.

use super::commands::built;
use kxcore::exec_arg;
use kxcore::listrows::NewRow;
use kxproject::{PointFunction, Project};

#[test]
fn a_channel_is_bound_to_a_data_point_of_the_project_file() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, _form, _page, _) = built("project-point");
    assert!(w.project_create().ok);
    let plant = Project::read(&p.path().with_extension("kxp")).unwrap().objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");
    let row = NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..NewRow::default() };
    w.doc.list_row_add("datenpunkte", &row).expect("added");
    let key = format!("{plant}.PU001.A01");

    let demand = kxcore::plc::demands(&w).into_iter().find(|d| d.dp == key).expect("the data point is a demand of the PLC");
    assert_eq!(format!("{:?}", demand.class), "Di");
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp={key}")));
    assert!(r.ok, "{}", r.message);
    assert!(r.message.starts_with(&format!("{key} auf ")), "{}", r.message);
    assert!(format!("{:?}", w.doc.plc_record().uses).contains(&format!("{plant}.PU001")), "the aggregate is the device of the channel");

    let list = w.doc.table_data("datenpunkte").unwrap();
    let col = |h: &str| list.headers.iter().position(|x| x == h).unwrap();
    let at = list.rows.iter().position(|r| r[col("Aggregat")] == "PU001" && r[col("Datenpunkt")] == "A01").expect("the row of the data point");
    assert!(list.rows[at][col("Steuergerät:Anschluss")].ends_with("E2"), "{:?}", list.rows[at]);
    assert_eq!(list.refs[at].objects.len(), 1);
}

#[test]
fn a_bound_channel_follows_its_data_point_and_is_set_free_when_the_point_goes() {
    use kxdocs::lists::{CellSet, ListField};
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, p, _firm, _form, _page, _) = built("project-point-follow");
    assert!(kxcore::exec(&mut ewf, "file.tokloxy").ok);
    let mut w = kxcore::Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(w.doc.kloxy.is_some(), "{:?}", w.doc.error);
    assert!(w.project_create().ok);
    let aggregate = |w: &kxcore::Workspace| w.doc.project.as_ref().unwrap().project.objects().data_points.iter().next().unwrap().1.aggregate.clone();
    let plant = w.doc.project.as_ref().unwrap().project.objects().plants.iter().map(|(_, x)| x.code.clone()).next().expect("a plant of the sample");
    let row = NewRow { plant: plant.clone(), aggregate: "PU001".into(), function: Some(PointFunction::Alarm), ..NewRow::default() };
    let id = w.doc.list_row_add("datenpunkte", &row).expect("added").object.unwrap();
    let r = exec_arg(&mut w, "plc.assign", Some(&format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp={plant}.PU001.A01")));
    assert!(r.ok, "{}", r.message);
    let bound = |w: &kxcore::Workspace, key: &str| format!("{:?}", kxcore::plc::overview(w).stations).contains(&format!("\"{key}\""));
    assert!(bound(&w, &format!("{plant}.PU001.A01")));

    // a new aggregate: the channel follows the key in the same step
    let cell = |field, v: &str| CellSet { field, syms: vec![], value: v.into(), tag: None, wires: vec![], objects: vec![id], page: 0 };
    let out = w.list_set_cells(&[cell(ListField::Aggregate, "PU002")], false).unwrap();
    assert!(out.message.contains(&format!("folgt: {plant}.PU002.A01")), "{}", out.message);
    assert!(bound(&w, &format!("{plant}.PU002.A01")) && !bound(&w, &format!("{plant}.PU001.A01")));
    assert!(format!("{:?}", w.doc.plc_record().uses).contains(&format!("{plant}.PU002")), "the aggregate is the device of the channel");
    assert!(!kxcore::plc::overview(&w).findings.iter().any(|f| f.code == "PLC027"));
    // undo takes key and channel back together
    assert!(w.undo());
    assert!(bound(&w, &format!("{plant}.PU001.A01")));
    assert_eq!(aggregate(&w), "PU001");

    // the point goes: its channel is free
    let msg = w.doc.project_objects_remove(&[id]).unwrap();
    assert!(msg.contains("ist frei"), "{msg}");
    assert!(!bound(&w, &format!("{plant}.PU001.A01")));
    assert!(w.undo());
    assert!(bound(&w, &format!("{plant}.PU001.A01")), "undo binds it again");
}

#[test]
fn a_channel_bound_to_a_data_point_that_is_no_longer_there_is_a_finding() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, _page, _) = built("project-point-gone");
    assert!(w.project_create().ok);
    let r = exec_arg(&mut w, "plc.assign", Some("aktion=zuweisen;station=1;steckplatz=0;kanal=E2;dp=ZZ.PU009.A01;klasse=DI"));
    assert!(r.ok, "{}", r.message);
    let f = kxcore::plc::overview(&w).findings.into_iter().find(|f| f.code == "PLC027").expect("the channel names a data point nobody has");
    assert!(f.message.contains("ZZ.PU009.A01") && f.message.contains("E2"), "{}", f.message);
}
