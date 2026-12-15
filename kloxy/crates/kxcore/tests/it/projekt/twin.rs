//! An EWF project that opens as its kloxy twin when the switch "work on kloxy" is on, and writes the EWF project back
//! when it is saved.

use kxcore::settings::SettingsHere;
use kxcore::Workspace;
use kxewf::session::Session;
use kxmodel::edit::{Book, Edit, Store, Wires};
use kxmodel::{Class, ElementId, FieldKind};
use std::collections::BTreeMap;
use std::path::Path;

const PAGE: i64 = 102;

pub(crate) fn switch(on: bool) {
    kxcore::settings::update(&serde_json::json!({ "sheet": { "work_on_kloxy": on } })).expect("settings");
}

/// [`switch`] for a test that works in a company folder of its own (`CompanyDirHere`): the settings update drops the
/// folder of the thread, so it is entered again. Hold the markers as long as the folder is needed; when they end, the
/// thread has the folder it had before.
pub(crate) fn switch_in_firm(on: bool) -> (kxcore::projdata::CompanyDirHere, kxcore::projdata::CompanyDirHere) {
    let firm = kxcore::projdata::company_dir();
    let outer = kxcore::projdata::CompanyDirHere::enter(firm.clone());
    switch(on);
    (kxcore::projdata::CompanyDirHere::enter(firm), outer)
}

/// Every file under `dir` by relative name.
pub(crate) fn snapshot(dir: &Path) -> BTreeMap<String, Vec<u8>> {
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

pub(crate) fn changed(a: &BTreeMap<String, Vec<u8>>, b: &BTreeMap<String, Vec<u8>>) -> Vec<String> {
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
    switch(false);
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

/// The EWF project edited the way MacSchema would: a plain EWF session that saves.
fn in_macschema(ewf: &Path, by: kxmodel::P) {
    let mut s = Session::open(ewf).unwrap();
    s.ensure_loaded(PAGE).unwrap();
    let sheet = s.open_sheet(PAGE).unwrap();
    let id = s.sheet(sheet).unwrap().devices.iter().find(|d| d.class == Class::Field(FieldKind::Motor) && d.placement.is_some()).unwrap().id;
    s.apply(&Edit::Move { sheet, ids: vec![id], by, wires: Wires::Stay }).unwrap();
    s.save().unwrap();
}

/// The twin saved on its own, as when the program ended before the EWF project was written.
fn save_twin_only(w: &mut Workspace) {
    w.doc.kloxy.as_mut().unwrap().folder.save().unwrap();
}

#[test]
fn a_device_moved_in_macschema_is_taken_over_when_the_project_opens() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread");
    let (id, at) = motor(&Workspace::open(p.path()));
    in_macschema(p.path(), [20.0, 0.0]);
    let mut w = Workspace::open(p.path());
    assert_eq!(w.doc.twin.as_ref().unwrap().state, kxadapter::ewf::TwinState::ChangedOutside);
    let notice = w.info().notice.expect("a notice");
    assert!(notice.contains("Aus MacSchema übernommen: Blatt 102"), "{notice}");
    assert_eq!(w.info().twin_conflicts, 0);
    assert_eq!(motor(&w), (id, [at[0] + 20.0, at[1]]), "the twin shows the move");
    assert!(w.info().dirty, "what came over is not saved yet");
    // saving writes the twin and finds nothing to write into the EWF project
    let before = snapshot(p.path());
    let out = kxcore::exec(&mut w, "file.save");
    assert!(out.ok && out.message == "Gespeichert.", "{}", out.message);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
    assert_eq!(Workspace::open(p.path()).doc.twin.as_ref().unwrap().state, kxadapter::ewf::TwinState::Reused);
}

/// The EWF project edited the way MacSchema would: a text logo and a row in its sidecar.
fn logo_in_macschema(ewf: &Path, name: &str) {
    use kxsdk::project::sidecar::{schema_path, sidecar_path, Attribute, KProject, Target};
    let mut s = Session::open(ewf).unwrap();
    assert!(s.set_text_logo(&kxewf::session::TextLogo { lines: vec![name.into()], size: 22.0, bold: true }));
    s.save().unwrap();
    let path = sidecar_path(&schema_path(&s).unwrap());
    let mut kp = KProject::load(&path).unwrap_or_default();
    kp.attributes.push(Attribute { label: "Bauherr".into(), value: name.into(), target: Target::None });
    kp.save(&path).unwrap();
}

#[test]
fn a_logo_and_an_attribute_set_in_macschema_are_taken_over_when_the_project_opens() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread-logo");
    assert!(Workspace::open(p.path()).doc.kloxy.as_ref().unwrap().logo().is_some(), "the sample has its text logo");
    logo_in_macschema(p.path(), "Neue AG");
    let w = Workspace::open(p.path());
    let notice = w.info().notice.expect("a notice");
    assert!(notice.contains("übernommen: Attribute, Logo") || notice.contains("übernommen: Logo"), "{notice}");
    let k = w.doc.kloxy.as_ref().unwrap();
    assert!(matches!(k.logo(), Some(kxkxp::file::LogoRec::Text { lines, .. }) if lines == &["Neue AG"]), "{:?}", k.logo());
    assert!(k.attributes().is_some_and(|a| a.iter().any(|r| r.label == "Bauherr" && r.value == "Neue AG")), "{:?}", k.attributes());
    assert!(w.info().dirty, "what came over is not saved yet");
}

#[test]
fn a_logo_set_in_macschema_and_in_kloxy_stays_the_one_of_kloxy_and_is_named() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread-logo-both");
    let firm = kxtest::Temp::new("twin-reread-logo-both-dir");
    let _firm = kxcore::projdata::CompanyDirHere::enter(firm.path());
    let profile = kxsdk::standard::company::CompanyProfile { logo_lines: vec!["Kloxy AG".into()], ..Default::default() };
    profile.save(firm.path()).unwrap();
    let mut w = Workspace::open(p.path());
    assert!(kxcore::exec_arg(&mut w, "proj.company", Some("anwenden")).ok);
    save_twin_only(&mut w);
    drop(w);
    logo_in_macschema(p.path(), "Ewf AG");
    let w = Workspace::open(p.path());
    let notice = w.info().notice.expect("a notice");
    assert!(notice.contains("Das Logo wurde in beiden Projekten geändert"), "{notice}");
    assert!(matches!(w.doc.kloxy.as_ref().unwrap().logo(), Some(kxkxp::file::LogoRec::Text { lines, .. }) if lines == &["Kloxy AG"]));
}

/// The project file of the EWF project edited the way MacSchema would, and its numbering kind switched off.
fn settings_in_macschema(ewf: &Path) {
    use kxsdk::project::sidecar::{schema_path, sidecar_path, KProject};
    let mut s = Session::open(ewf).unwrap();
    assert!(kxsdk::pathtags::set_mode(&mut s, "knn"));
    s.save().unwrap();
    let path = sidecar_path(&schema_path(&s).unwrap());
    let mut kp = KProject::load(&path).unwrap_or_default();
    kp.tag_rule = String::new();
    kp.tag_reorder = true;
    kp.tag_profile = "81346-2009".into();
    kp.anlagen.insert("H12".into(), "Heizgruppe Nord".into());
    kp.save(&path).unwrap();
}

#[test]
fn names_profile_and_path_rule_set_in_macschema_are_taken_over_when_the_project_opens() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread-settings");
    drop(Workspace::open(p.path()));
    settings_in_macschema(p.path());
    let w = Workspace::open(p.path());
    let notice = w.info().notice.expect("a notice");
    for named in ["Anlagen und Orte", "Buchstabenprofil", "Kennzeichnung nach Pfad"] {
        assert!(notice.contains(named), "{named}: {notice}");
    }
    let k = w.doc.kloxy.as_ref().unwrap();
    assert_eq!(k.levels().plant_names.get("H12").map(String::as_str), Some("Heizgruppe Nord"));
    assert_eq!(k.tag_profile(), "81346-2009");
    assert!(k.path_settings().is_some_and(|r| r.off && r.reorder), "{:?}", k.path_settings());
    assert!(w.info().dirty, "what came over is not saved yet");
}

#[test]
fn a_name_changed_only_in_the_project_file_of_the_ewf_project_is_taken_over_too() {
    use kxsdk::project::sidecar::{sidecar_path, KProject};
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread-sidecar");
    drop(Workspace::open(p.path()));
    let path = sidecar_path(p.path());
    let mut kp = KProject::load(&path).unwrap_or_default();
    kp.locations.insert("B1".into(), "A".into());
    kp.save(&path).unwrap();
    let w = Workspace::open(p.path());
    assert!(w.info().notice.is_some_and(|n| n.contains("Anlagen und Orte")));
    assert_eq!(w.doc.kloxy.as_ref().unwrap().levels().place_parents.get("B1").map(String::as_str), Some("A"));
}

#[test]
fn a_path_rule_changed_in_macschema_and_in_kloxy_stays_the_one_of_kloxy_and_is_named() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-reread-rule-both");
    let mut w = Workspace::open(p.path());
    assert!(kxcore::exec_arg(&mut w, "proj.tagrule", Some("index=neu")).ok);
    save_twin_only(&mut w);
    drop(w);
    settings_in_macschema(p.path());
    let w = Workspace::open(p.path());
    let notice = w.info().notice.expect("a notice");
    assert!(notice.contains("Die Regel der Kennzeichnung nach Pfad wurde in beiden Projekten geändert"), "{notice}");
    assert!(w.doc.kloxy.as_ref().unwrap().path_settings().is_some_and(|r| !r.off && r.reorder));
}

/// A sheet that was changed in kloxy (saved in the twin only) and in MacSchema: opened, with the conflict.
fn conflict(tag: &str) -> (kxtest::Projekt, Workspace, ElementId, kxmodel::P) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut w = Workspace::open(p.path());
    let (id, at) = motor(&w);
    move_motor(&mut w, [0.0, 30.0]);
    save_twin_only(&mut w);
    drop(w);
    in_macschema(p.path(), [20.0, 0.0]);
    let w = Workspace::open(p.path());
    (p, w, id, at)
}

#[test]
fn a_sheet_changed_in_macschema_and_in_kloxy_waits_for_a_choice_and_the_ewf_project_stays() {
    let _settings = SettingsHere::enter();
    switch(true);
    let (p, mut w, id, at) = conflict("twin-conflict");
    assert_eq!(w.info().twin_conflicts, 1);
    assert!(w.info().notice.is_some_and(|n| n.contains("bitte wählen: Blatt 102")));
    let choices = w.twin_conflict_choices();
    assert_eq!(choices.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["102 ewf", "102 kloxy"]);
    assert_eq!(motor(&w), (id, [at[0], at[1] + 30.0]), "the twin keeps its sheet meanwhile");
    // nothing is written while the choice is open
    let before = snapshot(p.path());
    let out = kxcore::exec(&mut w, "file.save");
    assert!(out.ok && out.message.contains("bleibt unverändert, bis die Blätter 102 gewählt sind"), "{}", out.message);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new());
}

#[test]
fn choosing_the_ewf_sheet_takes_it_over() {
    let _settings = SettingsHere::enter();
    switch(true);
    let (p, mut w, id, at) = conflict("twin-choose-ewf");
    let out = kxcore::exec_arg(&mut w, "twin.resolve", Some("102 ewf"));
    assert!(out.ok && out.changed == [102], "{}", out.message);
    assert_eq!(w.info().twin_conflicts, 0);
    assert_eq!(motor(&w), (id, [at[0] + 20.0, at[1]]));
    let before = snapshot(p.path());
    assert!(kxcore::exec(&mut w, "file.save").ok);
    assert_eq!(changed(&before, &snapshot(p.path())), Vec::<String>::new(), "the EWF sheet needs no write");
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]]);
}

#[test]
fn choosing_the_kloxy_sheet_writes_it_into_the_ewf_project_with_the_next_save() {
    let _settings = SettingsHere::enter();
    switch(true);
    let (p, mut w, id, at) = conflict("twin-choose-kloxy");
    let out = kxcore::exec_arg(&mut w, "twin.resolve", Some("102 kloxy"));
    assert!(out.ok, "{}", out.message);
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]], "not written yet");
    assert!(kxcore::exec(&mut w, "file.save").ok);
    assert_eq!(place_in_ewf(p.path(), id), [at[0], at[1] + 30.0]);
    // an unknown sheet or side is refused
    assert!(!kxcore::exec_arg(&mut w, "twin.resolve", Some("102 ewf")).ok);
    assert!(!kxcore::exec_arg(&mut w, "twin.resolve", Some("102 beide")).ok);
}

#[test]
fn what_ewf_cannot_keep_shows_in_the_device_check_with_its_element() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-loss-check");
    let mut w = Workspace::open(p.path());
    let before = w.doc.device_check().unwrap();
    assert!(!before.items.iter().any(|f| f.rule == "Nur in kloxy"), "{:?}", before.items);
    let term = w.doc.kloxy.as_mut().unwrap().folder.data.placements.iter_mut().find(|x| x.terminal.is_some()).expect("a terminal");
    term.terminal = Some(kxkxp::file::Known { value: kxkxp::file::TerminalKind::Fuse, origin: kxkxp::file::Origin::Set });
    let snap = snapshot(p.path());
    let found = w.doc.device_check().unwrap();
    let f: Vec<_> = found.items.iter().filter(|f| f.rule == "Nur in kloxy").collect();
    assert_eq!(f.len(), 1, "{:?}", found.items);
    assert!(f[0].page > 0 && f[0].objs.len() == 1 && f[0].severity == "hinweis", "{:?}", f[0]);
    assert_eq!(changed(&snap, &snapshot(p.path())), Vec::<String>::new(), "checking writes nothing");
}

#[test]
fn restoring_a_version_of_a_twin_keeps_it_a_twin_that_writes_back() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-version");
    let mut w = Workspace::open(p.path());
    let (id, at) = motor(&w);
    w.ver_save("Ausgang").unwrap();
    let root = w.doc.versions().rows[0].id.clone();
    move_motor(&mut w, [20.0, 0.0]);
    w.ver_save("verschoben").unwrap();
    assert_eq!(place_in_ewf(p.path(), id), [at[0] + 20.0, at[1]]);
    w.ver_restore(&root).unwrap();
    assert!(w.doc.twin.is_some() && w.doc.session.is_none(), "still the twin of the EWF project");
    assert_eq!(motor(&w), (id, at));
    // the restored sheet goes into the EWF project with the next save
    assert!(kxcore::exec(&mut w, "file.save").ok);
    assert_eq!(place_in_ewf(p.path(), id), at);
}

#[test]
fn restoring_a_version_of_an_ewf_project_does_not_turn_it_into_a_twin() {
    let _settings = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("twin-version-plain");
    // the EWF project opened directly is the case under test
    let mut w = super::ewf_store(p.path());
    assert!(w.doc.session.is_some());
    w.ver_save("Ausgang").unwrap();
    let root = w.doc.versions().rows[0].id.clone();
    move_motor(&mut w, [20.0, 0.0]);
    w.ver_save("verschoben").unwrap();
    // the switch goes on while the project is open
    switch(true);
    w.ver_restore(&root).unwrap();
    assert!(w.doc.session.is_some() && w.doc.twin.is_none() && !kxadapter::ewf::twin_path(p.path()).exists());
}

#[test]
fn a_lock_set_on_the_twin_is_there_when_the_ewf_project_opens_directly_and_goes_with_undo() {
    let _settings = SettingsHere::enter();
    switch(true);
    let p = kxtest::Projekt::mehrzweckhalle("twin-lock");
    let mut w = Workspace::open(p.path());
    let (id, _) = motor(&w);
    w.select_ids(PAGE, [id]);
    let r = kxcore::exec(&mut w, "mod.lock");
    assert!(r.ok, "{}", r.message);
    let locked = w.doc.locked_set(PAGE).len();
    assert!(locked > 0 && w.info().dirty);
    w.save().expect("saved");
    // the EWF project read directly has the device locked, as a person would see it there
    switch(false);
    let plain = Workspace::open(p.path());
    assert!(plain.doc.session.is_some());
    assert_eq!(plain.doc.locked_set(PAGE).len(), locked);
    assert!(plain.doc.locked_set(PAGE).contains(&id));
    // undo takes the lock back on the twin; the next save removes it from the EWF project too
    assert!(kxcore::exec(&mut w, "edit.undo").ok);
    assert!(w.doc.locked_set(PAGE).is_empty());
    w.save().expect("saved");
    assert!(Workspace::open(p.path()).doc.locked_set(PAGE).is_empty(), "the lock file went with it");
}
