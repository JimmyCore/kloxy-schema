//! Schema structure: plants, locations, functions (column titles).

use crate::common::*;
use kxewf::session::Session;

#[test]
fn plants_and_functions() {
    let (_base, dir) = setup("struct").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    for n in s.page_list().iter().map(|p| p.0).collect::<Vec<_>>() {
        s.ensure_loaded(n).unwrap();
    }
    let groups = s.page_groups();
    for g in &groups {
        println!("={} +{} {:?}", g.anl, g.ort, g.pages.iter().map(|p| p.0).collect::<Vec<_>>());
    }
    assert!(groups.iter().any(|g| g.anl == "LC31.D2"));
    let f = s.page_functions(12);
    let titles: Vec<(&str, i64)> = f.iter().map(|x| (x.title.as_str(), x.column)).collect();
    println!("{titles:?}");
    assert_eq!(titles.first(), Some(&("Steuersicherung", 1)));
    assert!(titles.contains(&("Vorwärts", 4)));
    assert!(!titles.iter().any(|t| t.0 == "Anlassstufe 1"), "contact mirror labels at the bottom are not functions");

    // new plant =H12 with three sheets and a first aggregate
    let form = vendor().join("MacSchema_Data/Formulare/A3-Formular_1.ewp");
    let titles = vec!["Prinzipschema".to_string(), "Leistungsteil".to_string(), "Steuerung".to_string()];
    let pages = s.create_plant("H12", "SGK01", 120, &titles, &form).unwrap();
    assert_eq!(pages, vec![120, 121, 122]);
    assert_eq!(s.page_settings(121).unwrap().anl, "H12");
    s.add_function_title(121, 2, "PU001 Pumpe").unwrap();
    let f = s.page_functions(121);
    assert_eq!(f.len(), 1);
    assert_eq!((f[0].title.as_str(), f[0].column), ("PU001 Pumpe", 2));
    assert!(s.page_groups().iter().any(|g| g.anl == "H12" && g.ort == "SGK01" && g.pages.len() == 3));
    s.save().unwrap();
    verify(&dir, 0);
    let s2 = Session::open(&dir).unwrap();
    assert_eq!(s2.page_settings(122).unwrap().ort, "SGK01");
}

#[test]
fn data_points_from_a_controller() {
    use kxewf::session::datapoints::{rows_for_csv, Channel};
    let (_base, dir) = setup("dps").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    // the sample has no DDC: the coil -K11 (pins A1/A2, read as DO channels) stands in as controller
    let pts = s.data_points(&["-K11".to_string()]).unwrap();
    for p in &pts {
        println!("{} | {} | {} | {} | {} | {:?}", p.code, p.aggregate, p.device, p.controller, p.page, p.terminals);
    }
    assert!(!pts.is_empty());
    assert!(pts.iter().all(|p| p.channel == Channel::Do && p.function == "Schaltbefehl" && p.code.starts_with('S')));
    assert!(pts.iter().all(|p| p.controller.starts_with("-K11:A")));
    let rows = rows_for_csv(&pts);
    assert_eq!(rows[0].len(), 11);
    assert_eq!(rows.len(), pts.len() + 1);
    // numbers run per aggregate
    assert!(pts.iter().any(|p| p.code == "S01"));
}

#[test]
fn designation_profiles() {
    use kxewf::session::designation::Profile;
    let (_base, dir) = setup("desig").expect("Testprojekt oder Bibliothek fehlt");
    let mut s = Session::open(&dir).unwrap();
    // EWF's own sample follows DIN 40719: no mismatch
    assert!(s.check_designations(Profile::Din40719).is_empty(), "{:?}", s.check_designations(Profile::Din40719));
    let issues = s.check_designations(Profile::Iec81346_2009);
    assert!(!issues.is_empty());
    for i in issues.iter().take(5) {
        println!("{} -> {} (page {})", i.tag, i.expected, i.page);
    }
    // contactors with main contacts become QA, auxiliary relays KF
    assert!(issues.iter().any(|i| i.expected == "QA"));
    assert!(issues.iter().any(|i| i.expected == "KF"));
    let n = s.apply_designation_profile(Profile::Iec81346_2009).unwrap();
    assert_eq!(n, issues.len());
    assert!(s.check_designations(Profile::Iec81346_2009).is_empty(), "stable after switching");
    s.save().unwrap();
    // consistent for EWF's own invariants (que, tags, counters)
    verify(&dir, 0);
    // back to DIN restores the letters
    let m = s.apply_designation_profile(Profile::Din40719).unwrap();
    assert!(m > 0);
    assert!(s.check_designations(Profile::Din40719).is_empty());
    s.save().unwrap();
    verify(&dir, 0);
}
