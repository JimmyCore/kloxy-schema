//! Buses of the project: the limits of the bus kind are findings, and the addresses are given by rule in one undo step.

use kxproject::bus::BusProblem;

fn row(cells: &[(&str, &str)]) -> Vec<(String, String)> {
    cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

#[test]
fn a_bus_breaks_its_limits_and_gets_its_addresses_by_rule() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("bus-rules");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = crate::projekt::kxs_of(p.path());

    let (segments, _) = w.doc.engineering_rows_add("bus_segment", vec![row(&[("name", "Modbus Lüftung"), ("kind", "Modbus RTU"), ("terminated_first", "ja")])]).unwrap();
    let segment = segments[0];
    let devices: Vec<Vec<(String, String)>> = ["FU Zuluft", "FU Abluft"].iter().map(|n| vec![("name".to_string(), n.to_string()), ("segment".to_string(), "Modbus Lüftung".to_string())]).collect();
    let added = w.doc.engineering_rows_add("bus_device", devices);
    if let Err(e) = &added {
        let t = w.doc.engineering_table("bus_segment").unwrap();
        panic!("{e}: {:?} {:?}", t.columns.iter().map(|c| c.key.clone()).collect::<Vec<_>>(), t.rows.iter().map(|r| r.cells.clone()).collect::<Vec<_>>());
    }

    let found = w.doc.engineering_bus_check().unwrap();
    let kinds: Vec<BusProblem> = found.iter().map(|f| f.problem).collect();
    assert!(kinds.contains(&BusProblem::NotTerminated), "the last device has no termination: {found:?}");
    assert_eq!(kinds.iter().filter(|k| **k == BusProblem::NoAddress).count(), 2, "{found:?}");

    let message = w.doc.engineering_bus_assign(segment).unwrap();
    assert!(message.contains("2 Geräte"), "{message}");
    assert!(w.doc.engineering_bus_check().unwrap().iter().all(|f| f.problem != BusProblem::NoAddress));
    assert!(w.doc.engineering_bus_assign(segment).unwrap().contains("schon eine Adresse"), "the second run changes nothing");

    // the lists follow the line
    let list = w.doc.engineering_address_list().unwrap();
    assert_eq!(list.iter().map(|r| (r.device.as_str(), r.address.as_str(), r.position)).collect::<Vec<_>>(), [("FU Zuluft", "1", 1), ("FU Abluft", "2", 2)]);
    assert!(w.doc.engineering_value_list(Some("modbus-rtu")).unwrap().is_empty(), "no profile, no values");
    assert!(w.doc.engineering_value_list(Some("nope")).unwrap_err().contains("gibt es nicht"));

    // one undo step takes the addresses back
    assert!(w.undo());
    assert_eq!(w.doc.engineering_bus_check().unwrap().iter().filter(|f| f.problem == BusProblem::NoAddress).count(), 2);
    assert!(w.doc.engineering_bus_assign(kxproject::ObjectId::Plant(kxproject::Id::from_u32(1))).unwrap_err().contains("kein Bussegment"));
}

#[test]
fn engineering_bus_order_is_explicit_and_overviews_are_reused() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("bus-overview");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = crate::projekt::kxs_of(p.path());
    let (segments, _) = w.doc.engineering_rows_add("bus_segment", vec![row(&[("name", "Feldbus"), ("kind", "Modbus RTU")])]).unwrap();
    w.doc.engineering_rows_add("bus_device", vec![row(&[("name", "Gerät"), ("segment", "Feldbus"), ("address", "17")])]).unwrap();
    w.doc.engineering_bus_assign(segments[0]).unwrap();
    assert_eq!(w.doc.engineering_address_list().unwrap()[0].address, "17");
    let first = w.engineering_generate_project().unwrap();
    assert!(!first.overviews.is_empty());
    let pages = w.doc.page_nums();
    w.doc.engineering_bus_order(segments[0], true).unwrap();
    assert_eq!(w.doc.engineering_address_list().unwrap()[0].address, "1");
    let again = w.engineering_generate_project().unwrap();
    assert!(again.overviews.is_empty() && again.findings.is_empty(), "{:?}", again.findings);
    assert_eq!(again.bus, w.doc.engineering_bus_check().unwrap());
    assert!(again.bus.iter().any(|f| f.object == segments[0]));
    assert_eq!(pages, w.doc.page_nums());
    let dir = w.doc.engineering_bundle(&p.firma()).unwrap();
    assert!(dir.join("EDE.csv").exists() && dir.join("Anlagen.xlsx").exists());
    assert_ne!(dir, w.doc.engineering_bundle(&p.firma()).unwrap());
}

#[test]
fn engineering_a_planned_cpu_is_visible_once_and_follows_undo() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("station-view");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = crate::projekt::kxs_of(p.path());
    let count = |w: &kxcore::Workspace| kxcore::plc::overview(w).stations.iter().filter(|s| s.tag == "-A779").count();
    assert_eq!(count(&w), 0);
    w.doc.engineering_rows_add("station", vec![row(&[("tag", "-A779"), ("name", "Heizgruppe")])]).unwrap();
    assert_eq!(count(&w), 1);
    assert_eq!(count(&w), 1);
    assert!(w.undo());
    assert_eq!(count(&w), 0);
}

#[test]
fn engineering_ethernet_ports_have_independent_nets_with_terminals_and_cables() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("net-star");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = crate::projekt::kxs_of(p.path());
    w.doc.engineering_rows_add("bus_segment", vec![row(&[("name", "LAN"), ("kind", "ethernet")])]).unwrap();
    w.doc
        .engineering_rows_add("bus_device", vec![row(&[("name", "A"), ("segment", "LAN"), ("address", "192.168.1.10")]), row(&[("name", "B"), ("segment", "LAN"), ("address", "192.168.1.11")])])
        .unwrap();
    let pages = w.doc.page_nums();
    let run = w.engineering_generate_project().unwrap();
    let page = *run.overviews.last().unwrap();
    let m = w.doc.model(page).unwrap();
    let count = |class| m.devices.iter().filter(|d| d.class == class).count();
    assert_eq!(count(kxmodel::Class::Terminal), 2);
    assert_eq!(count(kxmodel::Class::Cable), 2);
    let pots = w.doc.potentials().unwrap();
    let graph = &pots.graphs[&page];
    assert_eq!(graph.nets.iter().filter(|n| n.pins.len() >= 4).count(), 2, "{:?}", graph.nets);
    assert!(w.undo());
    assert_eq!(w.doc.page_nums(), pages);
}

#[test]
fn engineering_bus_chain_continues_across_sheets_and_undo_reverts_assignment() {
    let _s = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("chain-pages");
    let _firm = kxcore::projdata::CompanyDirHere::enter(p.firma());
    let mut w = crate::projekt::kxs_of(p.path());
    w.doc.engineering_rows_add("bus_segment", vec![row(&[("name", "RTU"), ("kind", "modbus-rtu"), ("terminated_first", "ja"), ("terminated_last", "ja")])]).unwrap();
    let devices = (1..=17).map(|i| row(&[("name", &format!("FU {i}")), ("segment", "RTU")])).collect();
    w.doc.engineering_rows_add("bus_device", devices).unwrap();
    let before = w.doc.page_nums();
    let report = w.engineering_generate_project().unwrap();
    let pages = report.overviews;
    assert!(pages.len() >= 2);
    let breaks: Vec<_> = pages.iter().flat_map(|page| w.doc.model(*page).unwrap().devices.iter().filter(|d| d.class == kxmodel::Class::Break).map(|d| d.tag()).collect::<Vec<_>>()).collect();
    assert_eq!(breaks.len(), 2, "{breaks:?}");
    assert!(w.doc.engineering_address_list().unwrap().iter().all(|r| !r.address.is_empty()));
    assert!(w.undo());
    assert_eq!(w.doc.page_nums(), before);
    assert!(w.doc.engineering_address_list().unwrap().iter().all(|r| r.address.is_empty()));
}
