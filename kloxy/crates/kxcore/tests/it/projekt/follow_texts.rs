//! The follow-up of texts after a step (cross references, contact mirrors, label texts) and of project records, joined
//! into the undo step of the change, without a warm-up command. On the sample project.

use super::twin_prinzip::{after, catalog_arg};
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{Class, ElementId, Field};
use kxsdk::api::project::sidecar::KProject;

/// What a move of a counterpart left: the reference of the break point before and after, and where the device stood before.
struct Moved {
    page: i64,
    text: ElementId,
    before: String,
    after: String,
    device_page: i64,
    device: ElementId,
    from: kxmodel::P,
}

/// What the reference text of a break point shows.
fn shown(w: &Workspace, page: i64, text: ElementId) -> Option<String> {
    w.doc.model(page).unwrap().dev_texts().find(|t| t.id == text).map(|t| t.text.clone())
}

fn place_of(w: &Workspace, page: i64, device: ElementId) -> kxmodel::P {
    w.doc.model(page).unwrap().devices.iter().find(|d| d.id == device).expect("the device").at
}

/// Moves the counterpart of a paired break point one path to the side, as the user does with the arrow keys: the first one the
/// rules let go whose reference changes with it. The follow-up is left to run (`follow_pending`); no warm-up before.
fn move_a_counterpart(w: &mut Workspace) -> Moved {
    let pairs: Vec<(i64, ElementId, ElementId, i64)> = {
        let devs = w.doc.devices();
        devs.placements()
            .iter()
            .filter(|p| p.class == Class::Break)
            .filter_map(|b| {
                let m = devs.placement(b.master?)?;
                let text = w.doc.model(b.page)?.devices.iter().find(|d| d.placement == Some(b.id))?.text(&Field::Location)?.id;
                let device = w.doc.model(m.page)?.devices.iter().find(|d| d.placement == Some(m.id))?.id;
                Some((b.page, text, device, m.page))
            })
            .collect()
    };
    for (page, text, device, device_page) in pairs {
        let before = shown(w, page, text).expect("the reference");
        let members = w.doc.model(device_page).unwrap().devices.iter().find(|d| d.id == device).expect("the device").members.clone();
        let from = place_of(w, device_page, device);
        let width = w.doc.header(device_page).unwrap().path_width();
        w.select_ids(device_page, members.iter().copied());
        let r = exec_arg(w, "edit.nudge", Some(&format!("dx={};dy=0", width / 10.0)));
        if r.ok {
            w.follow_pending();
            let after = shown(w, page, text).expect("the reference");
            if after != before {
                return Moved { page, text, before, after, device_page, device, from };
            }
            assert!(exec(w, "edit.undo").ok);
        }
    }
    panic!("no counterpart whose move changes a reference");
}

/// Moving the counterpart of a break point brings the reference up to date with no command to wake the follow-up first, in the
/// undo step of the move.
#[test]
fn a_reference_follows_the_move_of_its_counterpart_in_the_undo_step_of_the_move() {
    let _einst = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("follow-ref");
    let mut k = super::kxs_of(p.path());
    let m = move_a_counterpart(&mut k);
    let w = &mut k;
    let to = place_of(w, m.device_page, m.device);
    assert_ne!(to, m.from, "the device moved");
    // one undo takes the move and the follow-up of its references back together, redo gives both again
    assert!(exec(w, "edit.undo").ok);
    assert_eq!(place_of(w, m.device_page, m.device), m.from, "the move is undone");
    assert_eq!(shown(w, m.page, m.text).as_deref(), Some(m.before.as_str()), "the reference with it");
    assert!(exec(w, "edit.redo").ok);
    assert_eq!(place_of(w, m.device_page, m.device), to);
    assert_eq!(shown(w, m.page, m.text).as_deref(), Some(m.after.as_str()));
}

/// The twin writes the followed-up reference into the saved EWF files.
#[test]
fn a_followed_up_reference_is_written_back_to_the_ewf_project() {
    let _einst = SettingsHere::enter();
    let mut shown_now = None;
    let twin = after("follow-ref-twin", false, |w| {
        let m = move_a_counterpart(w);
        let mut texts: Vec<String> = w.doc.model(m.page).unwrap().dev_texts().map(|t| t.text.clone()).chain(w.doc.model(m.page).unwrap().texts.iter().map(|t| t.text.clone())).collect();
        texts.sort();
        shown_now = Some((m.page, texts));
    });
    let (page, texts) = shown_now.expect("a counterpart moved");
    assert_eq!(twin.read[&page].1, texts, "the saved sheet carries the followed-up reference");
}

/// A step that changes only project records (a plant aggregate without a symbol) marks the project unsaved, as one undo
/// step, and the records are in the project file after saving, not before.
#[test]
fn a_step_on_records_alone_marks_the_project_unsaved() {
    let _einst = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("follow-rec");
    let record = format!("typ=PU;nummer=9;name=Pumpe Sued;anlage=L01;{ca}");
    let p = kxtest::Projekt::mehrzweckhalle("follow-rec");
    let sidecar = kxsdk::api::project::sidecar::sidecar_path(p.path());
    let on_disk = std::fs::read(&sidecar).ok();
    let mut w = Workspace::open(p.path());
    assert!(!w.flags().dirty, "open and unchanged");
    let r = exec_arg(&mut w, "pr.aggregate", Some(&record));
    assert!(r.ok, "{}", r.message);
    assert!(w.flags().dirty && w.flags().can_undo, "a step on records alone counts as unsaved");
    assert_eq!(w.doc.plant_model().unwrap().aggregates.iter().filter(|a| a.name == "Pumpe Sued").count(), 1);
    assert_eq!(std::fs::read(&sidecar).ok(), on_disk, "the project file is written with saving");
    w.save().expect("saved");
    assert!(!w.flags().dirty, "saved");
    let written = KProject::load(&sidecar).expect("the sidecar");
    assert!(written.objects.contains("Pumpe Sued"), "the EWF project holds the aggregates among its own objects in the project file");
    assert!(written.plant.aggregates.is_empty());
    assert_eq!(written.plant, kxmodel::PlantModel { aggregates: vec![], ..w.doc.plant_model().unwrap().into_owned() });
}
