//! A macro saved from a kloxy schematic and inserted again, and a saved `.ewd` macro inserted into one.

use kxcore::insert;
use kxcore::{exec, Workspace};

/// The converted sample project opened as a kloxy schematic; hold the project as `_p`.
fn kloxy(tag: &str) -> (Workspace, kxtest::Projekt) {
    let p = kxtest::Projekt::mehrzweckhalle(tag);
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (k, p)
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
    let mut ewf = Workspace::open_ewf(p.path());
    {
        let m = ewf.doc.model(102).unwrap();
        let ids = m.devices.iter().find(|d| d.tag() == "-102M2").expect("the motor").members.clone();
        ewf.select_ids(102, ids);
    }
    let dir = p.dir().join("makros");
    assert!(insert::save_objects(&mut ewf, &dir, "Motor", false).ok);
    let file = dir.join("Motor.ewd");
    assert!(file.is_file());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    k.view.set_sel_page(102);
    let before = devices(&k, 102);
    let r = insert::insert_macro(&mut k, Some(&format!("{}@600,200", file.display())));
    assert!(r.ok, "{}", r.message);
    assert_eq!(devices(&k, 102), before + 1, "{}", r.message);
}

/// An electrical sheet without rails.
fn bare_sheet(w: &Workspace) -> i64 {
    let has_rails = |p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::wiring::kits::rails_of(&m).is_empty());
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
    let rails = kxsdk::wiring::kits::rails_of(&w.doc.model(page).unwrap());
    assert!(rails.len() >= 3, "the rails of the first set: {rails:?}");
    assert!(!kxcore::exec_arg(&mut w, "insert.net", Some("")).ok, "the rails are there already");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(size(&w), n0, "one step takes the rails back");

    // a kit brings the rails it hangs from
    let r = kxcore::exec_arg(&mut w, "insert.kit", Some("Motorabgang 3~@400"));
    assert!(r.ok, "{}", r.message);
    let m = w.doc.model(page).unwrap();
    assert!(!kxsdk::wiring::kits::rails_of(&m).is_empty() && m.devices.len() >= 2, "rails and devices");
    assert!(!w.view.selection().is_empty());
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(size(&w), n0, "one step takes the kit and its rails back");
}

/// An electrical sheet without rails.
fn bare(w: &Workspace) -> i64 {
    let has_rails = |p: i64| w.doc.model(p).is_some_and(|m| !kxsdk::wiring::kits::rails_of(&m).is_empty());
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

    // the same project as an EWF document: the macro by its name, the net by its path
    let mut ewf = Workspace::open_ewf(p.path());
    assert!(ewf.doc.session.is_some());
    ewf.view.set_sel_page(102);
    let before = devices(&ewf, 102);
    let r = insert::insert_macro(&mut ewf, Some("Motor@600,200"));
    assert!(r.ok, "{}", r.message);
    assert_eq!(devices(&ewf, 102), before + 1, "{}", r.message);
    assert!(exec(&mut ewf, "edit.undo").ok);
    assert_eq!(devices(&ewf, 102), before);

    ewf.view.set_sel_page(page);
    assert!(kxsdk::wiring::kits::rails_of(&ewf.doc.model(page).unwrap()).is_empty());
    let r = kxcore::exec_arg(&mut ewf, "insert.net", Some(&format!("own:{}", net.display())));
    assert!(r.ok && r.message.contains("eingesetzt"), "{}", r.message);
    assert!(kxsdk::wiring::kits::rails_of(&ewf.doc.model(page).unwrap()).len() >= 3, "the rails of the net");
    assert!(!kxcore::exec_arg(&mut ewf, "insert.net", Some(&format!("own:{}", net.display()))).ok, "the same rails twice are refused");
}
