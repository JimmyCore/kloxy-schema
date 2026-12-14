//! A PLC project worked on as the kloxy twin of an EWF project writes the EWF project back as the same commands on EWF
//! leave it: the drawing, the seats, the assignments and the controllers.

use super::commands::{assert_same, built, free_channel, state};
use super::station::put_on;
use crate::projekt::twin::{changed, switch_in_firm};
use crate::projekt::twin_commands::after_in_firm;
use kxcore::{exec, exec_arg, CommandOut, Workspace};

/// The PLC state of a project without the ids of the symbols: they follow the place in the file, which a write-back does not
/// keep to the number.
fn numbered(w: &Workspace, pages: &[i64]) -> super::commands::State {
    let mut s = state(w, pages);
    s.0["loose"].as_array_mut().expect("loose symbols").iter_mut().for_each(|l| l["sym"] = serde_json::Value::Null);
    s.1.iter_mut().filter(|c| c.1.is_none()).for_each(|c| c.0 = Default::default());
    s.2.iter_mut().filter(|c| c.2.iter().all(|t| t.1.is_empty() || t.1 == "0")).for_each(|c| c.0 = 0);
    s
}

/// Where the cards sit, as the project file of the EWF project keeps it.
fn seats(w: &Workspace) -> Vec<kxsdk::project::sidecar::Seat> {
    w.doc.kp.as_ref().map(|k| k.seats.clone()).unwrap_or_default()
}

/// Two copies of the PLC project of [`built`], each with a second box that is not yet linked.
fn prepared(tag: &str) -> (kxtest::Projekt, kxcore::projdata::CompanyDirHere, i64, [kxmodel::PlacementId; 2]) {
    let (mut w, p, firm, _form, page, b1) = built(tag);
    let b2 = put_on(&mut w, page, kxsdk::library::plc::BOX_ONE, 800.0, 520.0);
    assert!(exec(&mut w, "file.save").ok);
    (p, firm, page, [b1, b2])
}

fn select_box(w: &mut Workspace, page: i64, b: kxmodel::PlacementId) {
    let sym = w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(b)).expect("the box").symbol;
    w.select_ids(page, [sym]);
}

fn run(w: &mut Workspace, steps: &[(&str, &str)]) -> CommandOut {
    let mut last = CommandOut { ok: true, ..Default::default() };
    for (cmd, arg) in steps {
        last = exec_arg(w, cmd, Some(arg).filter(|a| !a.is_empty()).copied());
        assert!(last.ok, "{cmd} {arg}: {}", last.message);
    }
    last
}

/// Assignments, settings and a new link: the EWF files and the PLC data of the project file are the same after the same
/// commands on the EWF project and on its twin.
#[test]
fn plc_commands_on_the_twin_are_written_back_as_ewf_does_them() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _pin = switch_in_firm(false);
    let (p1, _f1, page, [_, c1]) = prepared("twin-plc-ewf");
    let (p2, _f2, _, [_, c2]) = prepared("twin-plc-twin");
    let commands = |w: &mut Workspace, extra: kxmodel::PlacementId| {
        run(
            w,
            &[
                ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung"),
                ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E1;dp=L01.VE21.SM02;klasse=DI;text=Betrieb"),
                ("plc.assign", "aktion=aendern;station=1;steckplatz=0;kanal=E0;feld=text;wert=Störung ausgelöst"),
                ("plc.config", "station=1;steckplatz=1;kanal=E0;stellung=T"),
                ("plc.station", "aktion=aendern;station=1;name=Lüftung;bus=5"),
            ],
        );
        select_box(w, page, extra);
        run(w, &[("plc.link", "station=1;steckplatz=0;kanal=E1")])
    };
    let (ewf, a) = after_in_firm(&p1, false, |w| commands(w, c1));
    let (twin, b) = after_in_firm(&p2, true, |w| commands(w, c2));
    assert_eq!(a.message, b.message);
    // EWF keeps the keys of a symbol record in the order they were written: the lines are compared as a set
    let (mut ewf, mut twin) = (ewf, twin);
    for files in [&mut ewf, &mut twin] {
        if let Some(main) = files.get_mut("main.ewm") {
            let mut lines: Vec<&[u8]> = main.split(|b| *b == b'\n').collect();
            lines.sort_unstable();
            *main = lines.join(&b'\n');
        }
    }
    assert_eq!(changed(&ewf, &twin), Vec::<String>::new(), "the EWF files and the PLC data of the project file differ");
    assert!(String::from_utf8_lossy(&twin["<plc>"]).contains("Lüftung"), "the station name reached the project file");
}

/// A card moved to another slot and a box released: what EWF has after the twin is written back reads as what it has after
/// the same commands (EWF keeps the frames of emptied texts and an unused tag entry the twin does not write, so the files
/// are not compared byte by byte).
#[test]
fn a_moved_card_and_a_released_box_are_written_back_as_ewf_has_them() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _pin = switch_in_firm(false);
    let (p1, _f1, page, [b1, _]) = prepared("twin-plc-move-ewf");
    let (p2, _f2, _, [b2, _]) = prepared("twin-plc-move-twin");
    let commands = |w: &mut Workspace, b: kxmodel::PlacementId| {
        run(w, &[("plc.module", "aktion=umstecken;station=1;steckplatz=1;nach=2")]);
        select_box(w, page, b);
        run(w, &[("plc.unlink", "")])
    };
    after_in_firm(&p1, false, |w| commands(w, b1));
    after_in_firm(&p2, true, |w| commands(w, b2));
    let _pin = switch_in_firm(false);
    let (ewf, twin) = (Workspace::open(p1.path()), Workspace::open(p2.path()));
    let pages = [page, 990, 991, 992];
    assert_same(&numbered(&ewf, &pages), &numbered(&twin, &pages), "the EWF projects after the write-back");
    assert_eq!(ewf.doc.plc_record(), twin.doc.plc_record());
    assert_eq!(seats(&ewf), seats(&twin));
    assert_eq!(ewf.doc.devices().placements().len(), twin.doc.devices().placements().len());
}

/// What an EWF project holds of the PLC before it is opened as its twin (assignments, seats, channel pairs) is still there
/// and reads as on EWF after the twin changed one more thing and was written back.
#[test]
fn the_plc_data_of_an_ewf_project_survives_the_twin_and_reads_the_same_after_the_write_back() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _pin = switch_in_firm(false);
    let (p, _f, page, [_, _]) = prepared("twin-plc-round");
    let pages = [page, 990, 991, 992];
    let assign = [("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung")];
    let change = [("plc.config", "station=1;steckplatz=1;kanal=E0;stellung=T")];
    {
        let mut w = Workspace::open(p.path());
        run(&mut w, &assign);
        assert!(exec(&mut w, "file.save").ok);
    }
    let before = Workspace::open(p.path());
    assert!(!seats(&before).is_empty() && !before.doc.plc_record().uses.is_empty(), "the project file holds seats and an assignment");
    let _pin = switch_in_firm(true);
    let mut w = Workspace::open(p.path());
    assert!(w.doc.twin.is_some(), "{:?}", w.info().error);
    run(&mut w, &change);
    w.save().expect("saved");
    let _pin = switch_in_firm(false);
    let again = Workspace::open(p.path());
    assert_eq!(again.doc.plc_record().uses, before.doc.plc_record().uses);
    assert_eq!(seats(&again), seats(&before));
    // the same change on the EWF project gives what the twin wrote
    let (q, _g, _, _) = prepared("twin-plc-round-ewf");
    let mut native = Workspace::open(q.path());
    run(&mut native, &assign);
    run(&mut native, &change);
    assert_same(&numbered(&again, &pages), &numbered(&native, &pages), "the project written from the twin reads like the EWF project");
    assert_eq!(again.doc.plc_record(), native.doc.plc_record());
}

/// What MacSchema's side of the project did to the PLC since the twin was last in step (an assignment, a link of a box,
/// a station name) is in the twin when it opens again, and reads as it does on the EWF project.
#[test]
fn plc_changes_made_on_the_ewf_project_are_taken_over_when_the_twin_opens() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _pin = switch_in_firm(false);
    let (p, _f, page, [_, b2]) = prepared("twin-plc-reread");
    let pages = [page, 990, 991, 992];
    let _pin = switch_in_firm(true);
    drop(Workspace::open(p.path()));
    let _pin = switch_in_firm(false);
    {
        let mut w = Workspace::open(p.path());
        run(
            &mut w,
            &[("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung"), ("plc.station", "aktion=aendern;station=1;name=Lüftung;bus=5")],
        );
        select_box(&mut w, page, b2);
        run(&mut w, &[("plc.link", "station=1;steckplatz=0;kanal=E1")]);
        assert!(exec(&mut w, "file.save").ok);
    }
    let native = Workspace::open(p.path());
    let _pin = switch_in_firm(true);
    let twin = Workspace::open(p.path());
    assert!(twin.doc.twin.is_some(), "{:?}", twin.info().error);
    let notice = twin.info().notice.expect("a notice");
    assert!(notice.contains("Aus MacSchema übernommen"), "{notice}");
    assert_same(&numbered(&twin, &pages), &numbered(&native, &pages), "the twin after reading the changed EWF project");
    assert_eq!(twin.doc.plc_record(), native.doc.plc_record());
    assert!(!twin.doc.plc_record().uses.is_empty() && twin.doc.plc_record().stations.iter().any(|s| s.name == "Lüftung"));
}

/// A chain with its PLC box on the twin is written back as the chain on EWF draws it: the box on the sheet, the link
/// with the channel and the signal core.
#[test]
fn a_chain_with_its_plc_box_is_written_back_as_ewf_draws_it() {
    let _settings = kxcore::settings::SettingsHere::enter();
    let _pin = switch_in_firm(false);
    let (p1, _f1, page, _) = prepared("twin-plc-chain-ewf");
    let (p2, _f2, _, _) = prepared("twin-plc-chain-twin");
    let chain = |w: &mut Workspace| {
        let sym = w.doc.model(100).unwrap().devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
        let paper = w.doc.header(105).unwrap().paper;
        run(w, &[("pr.chain", &format!("prinzip=100:{sym};aks=L01.TF11;kanal={};blatt=105;x={};y={}", free_channel(w), paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5))])
    };
    let (ewf, a) = after_in_firm(&p1, false, chain);
    let (twin, b) = after_in_firm(&p2, true, chain);
    assert!(a.message.contains("SPS-Box") && b.message.contains("SPS-Box"), "{} / {}", a.message, b.message);
    // EWF keeps the keys of a symbol record in the order they were written: the lines are compared as a set
    let (mut ewf, mut twin) = (ewf, twin);
    for files in [&mut ewf, &mut twin] {
        for (name, bytes) in files.iter_mut().filter(|(n, _)| n.ends_with(".ewm")) {
            let _ = name;
            let mut lines: Vec<&[u8]> = bytes.split(|b| *b == b'\n').collect();
            lines.sort_unstable();
            *bytes = lines.join(&b'\n');
        }
    }
    assert_eq!(changed(&ewf, &twin), Vec::<String>::new(), "the EWF files and the PLC data of the project file differ");
    let _pin = switch_in_firm(false);
    let (ewf, twin) = (Workspace::open(p1.path()), Workspace::open(p2.path()));
    let pages = [page, 105, 990, 991, 992];
    assert_same(&numbered(&ewf, &pages), &numbered(&twin, &pages), "the EWF projects after the write-back");
}
