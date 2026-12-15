//! Setting "show connection points always": the overlay of a sheet's connection points.

use kxcore::exec_arg;
use kxcore::settings;
use kxcore::Workspace;
use std::path::PathBuf;

/// Arbeitskopie der Mehrzweckhalle Nord; als `proj` halten, beim Drop wird sie gelöscht.
fn work_copy(tag: &str) -> kxtest::Projekt {
    kxtest::Projekt::mehrzweckhalle(&format!("hardening-t8-{tag}"))
}

fn temp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("kxcore-t8-t-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn open(tag: &str) -> (Workspace, kxtest::Projekt) {
    let proj = work_copy(tag);
    let w = Workspace::open_ewf(proj.path()); // needs the EWF session: the tool tests address objects by their place in the sheet file
    assert!(w.doc.is_open(), "{:?}", w.doc.error);
    (w, proj)
}

#[test]
fn pins_always_gives_the_connection_points_of_a_page_for_the_overlay() {
    let _einst = settings::SettingsHere::enter();
    settings::set_file(Some(temp("pins").join("einstellungen.json")));
    let (mut w, _p) = open("pins");
    // eine Leitung weg: ihre Anschlüsse sind dann frei (die Mehrzweckhalle ist sonst ganz verdrahtet)
    let wire = w.doc.model(102).unwrap().wires[0].id;
    w.doc.session.as_mut().unwrap().delete_objects(102, &[wire]);
    w.doc.touch(102);
    assert!(!settings::pins_always());
    assert!(w.pin_overlay(102).is_empty(), "aus: nichts");
    let r = exec_arg(&mut open("pins-cmd").0, "app.settings", Some("anschlusspunkte=ja"));
    assert!(r.ok, "{}", r.message);
    assert!(settings::pins_always());
    let dots = w.pin_overlay(102);
    assert!(dots.len() > 10, "Blatt 102 hat viele Anschlüsse: {}", dots.len());
    assert!(dots.iter().any(|d| d.connected) && dots.iter().any(|d| !d.connected), "frei und belegt");
    // je Stelle ein Punkt
    let mut keys: Vec<(i64, i64)> = dots.iter().map(|d| ((d.pt[0] * 10.0).round() as i64, (d.pt[1] * 10.0).round() as i64)).collect();
    let n = keys.len();
    keys.sort();
    keys.dedup();
    assert_eq!(keys.len(), n);
    assert!(w.pin_overlay(999).is_empty());
    settings::update(&serde_json::json!({"sheet": {"pins_always": false}})).unwrap();
    assert!(w.pin_overlay(102).is_empty());
    settings::reset_for_tests();
    settings::set_file(None);
}
