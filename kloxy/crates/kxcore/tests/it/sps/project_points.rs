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
