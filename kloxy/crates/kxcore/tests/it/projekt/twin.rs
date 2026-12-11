//! An EWF project that opens as its kloxy twin when the switch "work on kloxy" is on, and writes the EWF project back
//! when it is saved.

use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxewf::session::Session;
use kxmodel::edit::{Edit, Wires};
use kxmodel::{Class, ElementId, FieldKind};
use std::collections::BTreeMap;
use std::path::Path;

const PAGE: i64 = 102;

fn switch(on: bool) {
    kxcore::settings::update(&serde_json::json!({ "sheet": { "work_on_kloxy": on } })).expect("settings");
}

/// Every file under `dir` by relative name.
fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(root: &Path, dir: &Path, out: &mut BTreeMap<String, Vec<u8>>) {
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            if e.path().is_dir() {
                walk(root, &e.path(), out);
            } else {
                out.insert(e.path().strip_prefix(root).unwrap().to_string_lossy().replace('\\', "/"), std::fs::read(e.path()).unwrap());
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(dir, dir, &mut out);
    out
}

fn changed(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
    a.keys().chain(b.keys()).collect::<std::collections::BTreeSet<_>>().into_iter().filter(|n| a.get(*n) != b.get(*n)).cloned().collect()
}

/// The motor of the sheet in the open twin and where it stands.
fn motor(w: &Workspace) -> (ElementId, kxmodel::P) {
    let m = w.doc.model(PAGE).expect("the sheet");
    let d = m.devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).expect("a motor");
    (d.id, d.at)
}

fn move_motor(w: &mut Workspace, by: kxmodel::P) {
    let sheet = w.doc.sheet_id(PAGE).unwrap();
    let (id, _) = motor(w);
    w.doc.edit(PAGE, |s| s.apply(&Edit::Move { sheet, ids: vec![id], by, wires: Wires::Follow })).expect("moved");
}

/// The place of the device `id` in the EWF project, read directly.
fn place_in_ewf(ewf: &Path, id: ElementId) -> kxmodel::P {
    let mut s = Session::open(ewf).unwrap();
    s.ensure_loaded(PAGE).unwrap();
    s.model(PAGE).unwrap().devices.iter().find(|d| d.id == id).expect("the device").at
}

#[test]
fn with_the_switch_off_an_ewf_project_opens_as_ewf_and_makes_no_twin() {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("twin-off");
    let w = Workspace::open(p.path());
    assert!(w.doc.session.is_some() && w.doc.kloxy.is_none() && w.doc.twin.is_none());
    assert!(!kxadapter::ewf::twin_path(p.path()).exists());
    assert_eq!(w.info().notice, None);
}

#[test]
fn with_the_switch_on_an_ewf_project_opens_as_its_twin_with_the_same_model() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-on");
    let mut w = Workspace::open(p.path());
    assert_eq!(w.info().error, None);
    assert!(w.doc.session.is_none() && w.doc.kloxy.is_some());
    let twin = w.doc.twin.as_ref().expect("the twin link");
    assert_eq!(twin.state, kxadapter::ewf::TwinState::Made);
    assert_eq!(w.info().path.as_deref(), Some(p.path().to_str().unwrap()), "the title is the EWF project");
    assert!(kxadapter::ewf::twin_path(p.path()).join(kxadapter::ewf::LINK_FILE).is_file());
    // the model of every sheet is the one of the EWF project
    let mut s = Session::open(p.path()).unwrap();
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    assert_eq!(w.doc.page_nums(), s.page_nums());
    let link = w.doc.twin.as_ref().unwrap().link.ids.clone();
    let left = kxsdk::sync::differences(w.doc.kloxy.as_mut().unwrap(), &mut s, &link);
    assert!(left.is_empty(), "{}", left.iter().map(|d| d.to_string()).collect::<Vec<_>>().join("\n"));
}

#[test]
fn a_second_opening_reuses_the_twin() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-again");
    let first = Workspace::open(p.path());
    let before = snapshot(&kxadapter::ewf::twin_path(p.path()));
    let second = Workspace::open(p.path());
    let (a, b) = (first.doc.twin.as_ref().unwrap(), second.doc.twin.as_ref().unwrap());
    assert_eq!(b.state, kxadapter::ewf::TwinState::Reused);
    assert_eq!(a.link, b.link);
    assert_eq!(snapshot(&kxadapter::ewf::twin_path(p.path())), before, "no conversion, nothing written");
    assert_eq!(second.info().notice, None);
}

#[test]
fn saving_a_twin_without_a_change_leaves_every_ewf_file_as_it_is() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-save-same");
    let mut w = Workspace::open(p.path());
    let before = snapshot(p.path());
    let out = kxcore::exec(&mut w, "file.save");
    assert!(out.ok, "{}", out.message);
    assert_eq!(out.message, "Gespeichert.");
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn one_moved_device_changes_its_page_and_the_main_file_and_reads_back_in_ewf() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-save-move");
    let mut w = Workspace::open(p.path());
    let (id, at) = motor(&w);
    let before = snapshot(p.path());
    move_motor(&mut w, [20.0, 0.0]);
    assert!(w.info().dirty);
    w.save().expect("saved");
    assert!(!w.info().dirty);
    assert_eq!(changed(&before, &snapshot(p.path())), ["0102.ewd", "main.ewm"].map(String::from));
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]], "the EWF project read directly shows the move");
    // the twin opens again as it was left, and is not made again
    let again = Workspace::open(p.path());
    assert_eq!(again.doc.twin.as_ref().unwrap().state, kxadapter::ewf::TwinState::Reused);
    assert_eq!(motor(&again), (id, [at[0] + 20.0, at[1]]));
    // with the switch off the project opens as EWF again, with the move
    switch(false);
    let plain = Workspace::open(p.path());
    assert!(plain.doc.session.is_some());
    assert_eq!(plain.doc.model(PAGE).unwrap().devices.iter().find(|d| d.id == id).unwrap().at, [at[0] + 20.0, at[1]]);
}

#[test]
fn a_project_changed_outside_opens_with_a_notice_and_is_not_written() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-outside");
    drop(Workspace::open(p.path()));
    let main = p.path().join("main.ewm");
    let mut bytes = std::fs::read(&main).unwrap();
    bytes.extend_from_slice(b"\r\n");
    std::fs::write(&main, bytes).unwrap();
    let mut w = Workspace::open(p.path());
    assert_eq!(w.doc.twin.as_ref().unwrap().state, kxadapter::ewf::TwinState::ChangedOutside);
    assert!(w.info().notice.is_some_and(|n| n.contains("ausserhalb geändert")));
    move_motor(&mut w, [20.0, 0.0]);
    let before = snapshot(p.path());
    let out = kxcore::exec(&mut w, "file.save");
    assert!(out.ok && out.message.contains("bleibt unverändert"), "{}", out.message);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
    assert!(!w.info().dirty, "the kloxy project itself is saved");
}

#[test]
fn what_ewf_cannot_keep_is_named_in_the_save_message() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-left");
    let mut w = Workspace::open(p.path());
    let term = w.doc.kloxy.as_mut().unwrap().folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    let out = kxcore::exec(&mut w, "file.save");
    assert!(out.ok && out.message.contains("Im EWF-Projekt fehlen 1 Angaben"), "{}", out.message);
}

#[test]
fn a_kloxy_folder_of_that_name_that_is_no_twin_is_left_alone_and_the_project_opens_as_ewf() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-foreign");
    let kxs = kxadapter::ewf::twin_path(p.path());
    std::fs::create_dir_all(&kxs).unwrap();
    std::fs::write(kxs.join("project.json"), "{}").unwrap();
    let w = Workspace::open(p.path());
    assert!(w.doc.session.is_some() && w.doc.twin.is_none());
    assert!(w.info().notice.is_some_and(|n| n.contains("liess sich nicht öffnen")));
    assert_eq!(std::fs::read_dir(&kxs).unwrap().count(), 1);
}

#[test]
fn a_twin_saved_as_another_folder_is_a_kloxy_project_of_its_own() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-saveas");
    let mut w = Workspace::open(p.path());
    let copy = p.dir().join("Copy.kxs");
    w.save_as(&copy).expect("saved as");
    assert!(w.doc.twin.is_none());
    assert!(!copy.join(kxadapter::ewf::LINK_FILE).exists());
    move_motor(&mut w, [20.0, 0.0]);
    let before = snapshot(p.path());
    w.save().unwrap();
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "the EWF project is not the copy's");
}
