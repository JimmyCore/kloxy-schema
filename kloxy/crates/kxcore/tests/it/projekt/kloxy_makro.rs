//! A macro saved from a kloxy schematic and inserted again, and a saved `.ewd` macro inserted into one.

use kxcore::insert;
use kxcore::{exec, Workspace};

/// The converted sample project opened as a kloxy schematic; hold the project as `_p`.
fn kloxy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    (super::kxs_of(p.path()), p)
}

fn select_motor(w: &mut Workspace) -> usize {
    let m = w.doc.model(102).unwrap();
    let d = m.devices.iter().find(|d| d.tag() == "-102M2").expect("the motor").members.clone();
    w.select_ids(102, d.clone());
    d.len()
}

fn devices(w: &Workspace, page: i64) -> usize {
    w.doc.model(page).unwrap().devices.len()
}

#[test]
fn a_macro_saved_from_a_kloxy_schematic_is_inserted_with_a_new_tag_and_one_undo_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, p) = kloxy("kxs-macro");
    select_motor(&mut w);
    let dir = p.dir().join("makros");
    let r = insert::save_objects(&mut w, &dir, "Motor", false);
    assert!(r.ok, "{}", r.message);
    let file = dir.join("Motor.kxd");
    assert!(file.is_file());
    assert_eq!(insert::ewd_files(&dir), vec![file.clone()]);
    // nothing selected, nothing saved
    w.view.clear_selection();
    assert!(!insert::save_objects(&mut w, &dir, "Leer", false).ok);

    w.view.set_sel_page(102);
    let before = devices(&w, 102);
    let r = insert::insert_macro(&mut w, Some(&format!("{}@600,200", file.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(devices(&w, 102), before + 1, "{}", r.message);
    let tags: Vec<String> = w.doc.model(102).unwrap().devices.iter().map(|d| d.tag()).filter(|t| !t.is_empty()).collect();
    assert_eq!(tags.iter().filter(|t| t.as_str() == "-102M2").count(), 1, "the original keeps its tag, the copy gets a new one: {tags:?}");
    assert!(r.message.contains("neuem Kennzeichen"), "{}", r.message);
    assert!(!w.view.selection().is_empty(), "what came is selected");

    // one step takes it back
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(devices(&w, 102), before);
    assert!(!insert::insert_macro(&mut w, Some("GibtEsNicht")).ok);
}

#[test]
fn an_ewd_macro_is_inserted_into_a_kloxy_schematic() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-ewd");
    // an EWF page with the content of sheet 102, as MacSchema saves a macro
    let dir = p.dir().join("makros");
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Motor.ewd");
    let page = kxadapter::ewf::template_from_sheet(p.path(), Some(102)).expect("sheet 102");
    kxadapter::ewf::template_to_ewd(&page, None, &file).expect("written as an EWF page");
    assert!(file.is_file());
    let mut k = super::kxs_of(p.path());
    k.view.set_sel_page(102);
    let before = devices(&k, 102);
    // placed as drawn: the content of a whole sheet fits only where it was
    let r = insert::insert_macro(&mut k, Some(&file.display().to_string()));
    assert!(r.ok, "{}", r.message);
    assert_eq!(devices(&k, 102), 2 * before, "every device of the page comes once more: {}", r.message);
}

/// An electrical sheet without rails.
fn bare_sheet(w: &Workspace) -> i64 {
    let has_rails = |p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::api::wiring::kits::rails_of(&m).is_empty());
    w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).find(|p| !has_rails(*p)).expect("an electrical sheet without rails")
}

#[test]
fn rails_and_a_kit_are_set_on_a_kloxy_schematic_each_as_one_undo_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = kloxy("kxs-kit");
    let page = bare_sheet(&w);
    w.view.set_sel_page(page);
    let size = |w: &Workspace| w.doc.model(page).unwrap().order.len();
    let n0 = size(&w);

    let r = kxcore::exec_arg(&mut w, "insert.net", Some(""));
    assert!(r.ok, "{}", r.message);
    let rails = kxsdk::api::wiring::kits::rails_of(&w.doc.model(page).unwrap());
    assert!(rails.len() >= 3, "the rails of the first set: {rails:?}");
    assert!(!kxcore::exec_arg(&mut w, "insert.net", Some("")).ok, "the rails are there already");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(size(&w), n0, "one step takes the rails back");

    // a kit brings the rails it hangs from
    let r = kxcore::exec_arg(&mut w, "insert.kit", Some("Motorabgang 3~@400"));
    assert!(r.ok, "{}", r.message);
    let m = w.doc.model(page).unwrap();
    assert!(!kxsdk::api::wiring::kits::rails_of(&m).is_empty() && m.devices.len() >= 2, "rails and devices");
    assert!(!w.view.selection().is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(size(&w), n0, "one step takes the kit and its rails back");
    assert!(exec(&mut w, "edit.redo").ok);
    assert_eq!(w.doc.model(page).unwrap().order, m.order, "redo keeps the original element IDs");
}

/// An electrical sheet without rails.
fn bare(w: &Workspace) -> i64 {
    let has_rails = |p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::api::wiring::kits::rails_of(&m).is_empty());
    w.info().pages.iter().filter(|p| p.kind == "elektro").map(|p| p.num).find(|p| !has_rails(*p)).expect("an electrical sheet without rails")
}

/// What a kloxy schematic saves as a macro or an own net (a kept drawing) is read back by an EWF project as well, and
/// the company macros are found by name whatever they were saved from.
#[test]
fn a_macro_and_an_own_net_saved_from_a_kloxy_schematic_are_inserted_into_an_ewf_project_too() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("kxs-kxd-ewf");
    let firm = p.dir().join("firma");
    let _company = kxcore::projdata::CompanyDirHere::enter(&firm);
    let mut k = Workspace::open(p.path());
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    select_motor(&mut k);
    assert!(insert::save_objects(&mut k, &insert::macro_dir(), "Motor", false).ok);
    let page = bare(&k);
    k.view.clear_selection();
    k.view.set_sel_page(page);
    assert!(kxcore::exec_arg(&mut k, "insert.net", Some("")).ok);
    // no selection: the whole sheet without its form is the net
    k.view.clear_selection();
    let r = kxcore::exec_arg(&mut k, "insert.macro.save", Some("name=Eigen;art=netz"));
    assert!(r.ok, "{}", r.message);
    let net = insert::net_dir().join("Eigen.kxd");
    assert!(insert::macro_dir().join("Motor.kxd").is_file() && net.is_file());
    drop(k);

    // the same project as an EWF project (its twin): the macro by its name, the net by its path
    let mut ewf = Workspace::open(p.path());
    assert!(ewf.doc.twin.is_some());
    ewf.view.set_sel_page(102);
    let before = devices(&ewf, 102);
    let r = insert::insert_macro(&mut ewf, Some("Motor@600,200"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(devices(&ewf, 102), before + 1, "{}", r.message);
    assert!(exec(&mut ewf, "edit.undo").ok);
    assert_eq!(devices(&ewf, 102), before);

    ewf.view.set_sel_page(page);
    assert!(kxsdk::api::wiring::kits::rails_of(&ewf.doc.model(page).unwrap()).is_empty());
    let r = kxcore::exec_arg(&mut ewf, "insert.net", Some(&format!("own:{}", net.display())));
    assert!(r.ok && r.message.contains("eingesetzt"), "{}", r.message);
    assert!(kxsdk::api::wiring::kits::rails_of(&ewf.doc.model(page).unwrap()).len() >= 3, "the rails of the net");
    assert!(!kxcore::exec_arg(&mut ewf, "insert.net", Some(&format!("own:{}", net.display()))).ok, "the same rails twice are refused");
}

#[test]
fn desktop_save_keeps_new_changes_and_rejects_another_document() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, _p) = kloxy("save-in-flight");
    let job = w.begin_desktop_save(None).unwrap();
    w.doc.touch_all();
    assert!(w.finish_desktop_save(job.run().unwrap()).ok);
    assert!(w.doc.is_dirty());
    let done = w.begin_desktop_save(None).unwrap().run().unwrap();
    assert!(w.finish_desktop_save(done).ok);
    assert!(!w.doc.is_dirty());
    let done = w.begin_desktop_save(None).unwrap().run().unwrap();
    let (mut other, _q) = kloxy("save-other");
    assert!(!other.finish_desktop_save(done).ok);
}

#[test]
fn desktop_save_as_changes_destination_only_after_the_correct_writer_returns() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p) = kloxy("snapshot-copy");
    let path = p.dir().join("Copy.kxs");
    let dest = || Some(path.to_string_lossy().to_string());
    let old = w.doc.path.clone();
    drop(w.begin_desktop_save_as(dest()).unwrap());
    assert_eq!(w.doc.path, old);
    assert!(!path.exists());
    std::fs::create_dir(&path).unwrap();
    assert!(w.begin_desktop_save_as(dest()).unwrap().run().is_err());
    assert_eq!(w.doc.path, old);
    std::fs::remove_dir(&path).unwrap();
    let job = w.begin_desktop_save_as(dest()).unwrap();
    let writer = std::thread::spawn(move || job.run());
    w.doc.touch_all();
    assert_eq!(w.doc.path, old);
    assert!(w.finish_desktop_save(writer.join().unwrap().unwrap()).ok);
    assert_eq!(w.doc.path.as_ref(), Some(&path));
    assert!(w.doc.is_dirty());
    assert!(w.doc.twin.is_none());
    assert!(Workspace::open(&path).doc.is_open());
}

#[test]
fn desktop_save_form_checks_source_and_accepts_a_new_baseline() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let dir = kxtest::Temp::new("form-writer");
    let form = kxadapter::ewf::ensure_default_form(dir.path()).unwrap();
    let mut w = Workspace::open(&form);
    assert!(w.is_form_document(), "{:?}", w.doc.error);
    let original = std::fs::read(&form).unwrap();
    let job = w.begin_desktop_save(None).unwrap();
    std::fs::write(&form, b"external").unwrap();
    assert!(job.run().is_err());
    assert_eq!(std::fs::read(&form).unwrap(), b"external");
    std::fs::write(&form, original).unwrap();
    let job = w.begin_desktop_save(None).unwrap();
    w.doc.touch_all();
    assert!(w.finish_desktop_save(job.run().unwrap()).ok);
    assert!(w.doc.is_dirty());
    let done = w.begin_desktop_save(None).unwrap().run().unwrap();
    assert!(w.finish_desktop_save(done).ok);
    assert!(!w.doc.is_dirty());
    assert!(kxadapter::ewf::read_form(&form).is_ok());
}
