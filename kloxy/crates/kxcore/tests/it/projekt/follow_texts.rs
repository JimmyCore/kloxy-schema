//! The follow-up of texts after a step (cross references, contact mirrors, label texts) and of project records: one logic
//! for both stores, joined into the undo step of the change, without a warm-up command. On the sample project.

use super::twin::changed;
use super::twin_commands::without_preview;
use super::twin_prinzip::{after, catalog_arg, Left};
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{Class, ElementId, Field};
use kxsdk::project::sidecar::KProject;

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
/// undo step of the move, on both stores.
#[test]
fn a_reference_follows_the_move_of_its_counterpart_in_the_undo_step_of_the_move_on_both_stores() {
    let _einst = SettingsHere::enter();
    let p = kxtest::Projekt::mehrzweckhalle("follow-ref");
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    assert!(ewf.doc.is_open() && k.doc.kloxy.is_some(), "{:?} {:?}", ewf.doc.error, k.doc.error);
    let moved = [move_a_counterpart(&mut ewf), move_a_counterpart(&mut k)];
    assert_eq!((moved[0].page, moved[0].text), (moved[1].page, moved[1].text), "the same reference on both stores");
    assert_eq!((&moved[0].before, &moved[0].after), (&moved[1].before, &moved[1].after));
    for (n, w) in [&mut ewf, &mut k].into_iter().enumerate() {
        let m = &moved[n];
        let to = place_of(w, m.device_page, m.device);
        assert_ne!(to, m.from, "the device moved");
        // one undo takes the move and the follow-up of its references back together, redo gives both again
        assert!(exec(w, "edit.undo").ok);
        assert_eq!(place_of(w, m.device_page, m.device), m.from, "the move is undone (store {n})");
        assert_eq!(shown(w, m.page, m.text).as_deref(), Some(m.before.as_str()), "the reference with it (store {n})");
        assert!(exec(w, "edit.redo").ok);
        assert_eq!(place_of(w, m.device_page, m.device), to);
        assert_eq!(shown(w, m.page, m.text).as_deref(), Some(m.after.as_str()), "(store {n})");
    }
    assert_eq!(
        ewf.doc.model(moved[0].page).unwrap().dev_texts().map(|t| t.text.clone()).collect::<Vec<_>>(),
        k.doc.model(moved[1].page).unwrap().dev_texts().map(|t| t.text.clone()).collect::<Vec<_>>()
    );
}

/// The EWF project and its kloxy twin write the same EWF files after the move of a counterpart (but for the preview pictures,
/// which EWF draws for every sheet it touched): the twin follows up as EWF does, and the saved files carry the new reference.
#[test]
fn a_followed_up_reference_is_written_back_as_ewf_writes_it() {
    let _einst = SettingsHere::enter();
    let run = |w: &mut Workspace| {
        move_a_counterpart(w);
    };
    let ewf = after("follow-ref-ewf", false, false, run);
    let twin = after("follow-ref-twin", true, false, run);
    let masked = |l: &Left| l.files.iter().map(|(n, b)| (n.clone(), if n.ends_with(".ewd") { without_preview(b) } else { b.clone() })).collect::<std::collections::BTreeMap<_, _>>();
    assert_eq!(changed(&masked(&ewf), &masked(&twin)), Vec::<String>::new(), "the EWF files differ");
    assert_eq!(ewf.read, twin.read);
}

/// A step that changes only project records (a plant aggregate without a symbol) marks the project unsaved on both stores, as
/// one undo step, and the records are in the project file after saving.
#[test]
fn a_step_on_records_alone_marks_the_project_unsaved_on_both_stores() {
    let _einst = SettingsHere::enter();
    let (_cat, ca) = catalog_arg("follow-rec");
    let record = format!("typ=PU;nummer=9;name=Pumpe Sued;anlage=L01;{ca}");
    let p = kxtest::Projekt::mehrzweckhalle("follow-rec");
    let mut ewf = Workspace::open(p.path());
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open(&p.path().with_extension("kxs"));
    for (n, w) in [&mut ewf, &mut k].into_iter().enumerate() {
        assert!(!w.flags().dirty, "open and unchanged (store {n})");
        let r = exec_arg(w, "pr.aggregate", Some(&record));
        assert!(r.ok, "{}", r.message);
        assert!(w.flags().dirty && w.flags().can_undo, "a step on records alone counts as unsaved (store {n})");
        assert_eq!(w.doc.plant_model().unwrap().aggregates.iter().filter(|a| a.name == "Pumpe Sued").count(), 1);
        w.save().expect("saved");
        assert!(!w.flags().dirty, "saved (store {n})");
    }
    let written = KProject::load(&kxsdk::project::sidecar::sidecar_path(p.path())).expect("the sidecar").plant;
    assert!(written.aggregates.iter().any(|a| a.name == "Pumpe Sued"), "the EWF project holds its records in the project file");
    assert_eq!(written, *ewf.doc.plant_model().unwrap());
    let reopened = Workspace::open(&p.path().with_extension("kxs"));
    assert_eq!(reopened.doc.plant_model(), k.doc.plant_model(), "the kloxy project holds the same records");
}
