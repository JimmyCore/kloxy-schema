//! A PLC project worked on as the kloxy twin of an EWF project is written back to it: the drawing, the seats, the
//! assignments and the controllers are what EWF and its project file hold afterwards, and what MacSchema changes in the
//! PLC comes back into the twin.

use super::commands::{built, free_channel, state};
use super::station::{native, put_on, select_placement};
use kxcore::{exec_arg, Workspace};
use kxewf::session::plcnative::NativePlc;
use kxewf::session::Session;
use kxmodel::PlacementId;
use kxsdk::project::sidecar::{sidecar_path, KProject};

/// A project with a station, two cards and a linked box, and a second box that is not yet linked; saved.
fn prepared(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, i64, [PlacementId; 2]) {
    let (mut w, p, firm, _form, page, b1) = built(tag);
    let b2 = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 520.0);
    w.save().expect("saved");
    (w, p, firm, page, [b1, b2])
}

fn run(w: &mut Workspace, steps: &[(&str, &str)]) {
    for (cmd, arg) in steps {
        let r = exec_arg(w, cmd, Some(arg).filter(|a| !a.is_empty()).copied());
        assert!(r.ok, "{cmd} {arg}: {}", r.message);
    }
}

/// The cards, rows and boxes the EWF reader finds in the project as it is on disk.
fn ewf_plc(p: &kxtest::Projekt) -> NativePlc {
    let mut s = Session::open(p.path()).expect("the written project");
    for n in s.page_nums() {
        s.ensure_loaded(n).unwrap();
    }
    s.native_plc()
}

/// The project file next to the EWF project.
fn project_file(p: &kxtest::Projekt) -> KProject {
    KProject::load(&sidecar_path(p.path())).expect("the project file")
}

/// Assignments, settings and a new link reach the EWF sheets and the project file.
#[test]
fn plc_commands_on_the_twin_are_written_back() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, page, [_, b2]) = prepared("write-plc");
    run(
        &mut w,
        &[
            ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung"),
            ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E1;dp=L01.VE21.SM02;klasse=DI;text=Betrieb"),
            ("plc.assign", "aktion=aendern;station=1;steckplatz=0;kanal=E0;feld=text;wert=Störung ausgelöst"),
            ("plc.config", "station=1;steckplatz=1;kanal=E0;stellung=T"),
            ("plc.station", "aktion=aendern;station=1;name=Lüftung;bus=5"),
        ],
    );
    select_placement(&mut w, page, b2);
    run(&mut w, &[("plc.link", "station=1;steckplatz=0;kanal=E1")]);
    w.save().expect("saved");
    // the sheets: the rows and boxes with their texts and links
    let ewf = ewf_plc(&p);
    let card = ewf.cards.iter().find(|c| c.typ == "PCD2.E110").expect("the digital card");
    let (e0, e1) = (&card.channels[0], &card.channels[1]);
    assert_eq!((e0.dp.as_str(), e0.text.as_str()), ("L01.VE21.SM01", "Störung ausgelöst"));
    assert_eq!((e1.dp.as_str(), e1.text.as_str()), ("L01.VE21.SM02", "Betrieb"));
    assert!(e0.boxed.is_some() && e1.boxed.is_some(), "both channels have their box");
    assert_eq!(e1.boxed.as_ref().map(|b| b.page), Some(page));
    // the project file: what the drawing cannot hold
    let kp = project_file(&p);
    assert_eq!((kp.plc.stations[0].name.as_str(), kp.plc.stations[0].bus_addr), ("Lüftung", Some(5)));
    assert!(kp.plc.uses.iter().any(|u| u.channel == "E0" && u.device == "-F1"), "{:?}", kp.plc.uses);
    assert!(kp.plc.cards.iter().any(|c| c.config.get("E0").is_some_and(|v| v == "T")), "{:?}", kp.plc.cards);
    assert_eq!(kp.seats.len(), 2, "both cards have a seat");
}

/// A card moved to another slot and a box released are what the EWF project shows after the write-back.
#[test]
fn a_moved_card_and_a_released_box_are_written_back() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, page, [b1, _]) = prepared("write-move");
    run(&mut w, &[("plc.module", "aktion=umstecken;station=1;steckplatz=1;nach=2")]);
    select_placement(&mut w, page, b1);
    run(&mut w, &[("plc.unlink", "")]);
    let in_twin = native(&w);
    w.save().expect("saved");
    let ewf = ewf_plc(&p);
    let analog = ewf.cards.iter().find(|c| c.typ == "PCD2.W340").expect("the analog card");
    assert!(analog.channels.iter().all(|c| c.address.starts_with("AS1.Slot02.")), "{:?}", analog.channels.iter().map(|c| &c.address).collect::<Vec<_>>());
    let digital = ewf.cards.iter().find(|c| c.typ == "PCD2.E110").expect("the digital card");
    assert!(digital.channels[0].boxed.is_none(), "the released box is no longer linked");
    assert_eq!(ewf.loose.len(), 2, "both boxes stand without a channel");
    assert_eq!((ewf.cards.len(), ewf.loose.len()), (in_twin.cards.len(), in_twin.loose.len()), "the reader finds what the twin has");
    assert!(project_file(&p).seats.iter().any(|s| s.slot == "2"), "the card sits in slot 2");
}

/// What a project holds of the PLC (assignments, seats) is still there after another change of the twin and reads the
/// same after the next write-back.
#[test]
fn the_plc_data_survive_the_twin_and_the_write_back() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, page, _) = prepared("write-round");
    let pages = [page, 990, 991, 992];
    run(&mut w, &[("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung")]);
    w.save().expect("saved");
    drop(w);
    let mut again = Workspace::open(p.path());
    assert!(again.doc.twin.is_some(), "{:?}", again.info().error);
    // the symbols of the project are numbered again by the write-back: what the data say is compared, not the numbers
    let kept = |w: &Workspace| {
        (w.doc.plc_record().uses.iter().map(|u| (u.station, u.slot, u.channel.clone(), u.device.clone())).collect::<Vec<_>>(), w.doc.seats().iter().map(|s| s.slot.clone()).collect::<Vec<_>>())
    };
    let (uses, slots) = kept(&again);
    assert!(!slots.is_empty() && !uses.is_empty(), "the project file holds seats and an assignment");
    let before = state(&again, &pages);
    run(&mut again, &[("plc.config", "station=1;steckplatz=1;kanal=E0;stellung=T")]);
    again.save().expect("saved");
    drop(again);
    let last = Workspace::open(p.path());
    assert_eq!(kept(&last), (uses.clone(), slots));
    let card = last.doc.plc_record().uses[0].card.expect("the assignment names its card");
    assert_eq!(last.doc.devices().placement(card).map(|c| c.class), Some(kxmodel::Class::PlcModule), "the assignment follows its card");
    assert_ne!(state(&last, &pages), before, "the jumper is in the reopened project");
    assert_eq!(project_file(&p).plc.uses.iter().map(|u| (u.station, u.slot, u.channel.clone(), u.device.clone())).collect::<Vec<_>>(), uses);
}

/// What MacSchema did to the PLC since the twin was last in step (a text of a channel row) is in the twin when it opens
/// again; what only kloxy keeps (the field device of the assignment) stays.
#[test]
fn a_plc_text_changed_in_the_ewf_project_is_taken_over_when_the_twin_opens() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, _page, _) = prepared("write-reread");
    run(&mut w, &[("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung")]);
    w.save().expect("saved");
    drop(w);
    // MacSchema's side: the data point typed on the channel row of the card sheet
    {
        let mut s = Session::open(p.path()).expect("the project");
        for n in s.page_nums() {
            s.ensure_loaded(n).unwrap();
        }
        let row = s.native_plc().cards.iter().find(|c| c.typ == "PCD2.E110").map(|c| c.channels[0].row).expect("the row of E0");
        let sym = row.as_i64();
        let doc = s.doc(990).expect("the card sheet");
        let i = doc.objects.iter().position(|o| o.raw_kind() == "sTx1" && o.raw_int("sym") == Some(sym)).expect("the data point text of the row");
        s.set_object_text_slots(990, i, "L01.VE22.SM09");
        s.save().expect("saved by EWF");
    }
    let twin = Workspace::open(p.path());
    assert!(twin.doc.twin.is_some(), "{:?}", twin.info().error);
    let notice = twin.info().notice.expect("a notice");
    assert!(notice.contains("Aus MacSchema übernommen"), "{notice}");
    let o = kxcore::plc::overview(&twin);
    let e0 = o.stations[0].slots.iter().find(|s| s.slot == 0).and_then(|s| s.module.as_ref()).unwrap().channels.iter().find(|c| c.name == "E0").unwrap();
    assert_eq!((e0.uses[0].dp.as_str(), e0.uses[0].device.as_str(), e0.uses[0].text.as_str()), ("L01.VE22.SM09", "-F1", "Störung"));
}

/// A chain with its PLC box is written back as the box on the sheet, the link with the channel and the signal core.
#[test]
fn a_chain_with_its_plc_box_is_written_back() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let (mut w, p, _firm, _page, _) = prepared("write-chain");
    let sym = w.doc.model(100).unwrap().devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
    let paper = w.doc.header(105).unwrap().paper;
    let arg = format!("prinzip=100:{sym};aks=L01.TF11;kanal={};blatt=105;x={};y={}", free_channel(&w), paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5);
    let r = exec_arg(&mut w, "pr.chain", Some(&arg));
    assert!(r.ok && r.message.contains("SPS-Box"), "{}", r.message);
    w.save().expect("saved");
    let ewf = ewf_plc(&p);
    let analog = ewf.cards.iter().find(|c| c.typ == "PCD2.W340").expect("the analog card");
    let boxes: Vec<_> = analog.channels.iter().filter_map(|c| c.boxed.as_ref()).collect();
    assert_eq!(boxes.len(), 1, "the box of the chain is linked with the analog card");
    assert_eq!(boxes[0].page, 105);
}
