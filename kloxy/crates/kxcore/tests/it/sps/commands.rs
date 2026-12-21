//! The PLC commands draw and change the station, its cards and boxes, tell what they refuse, and one undo step takes each
//! of them back.

use super::channels::channels;
use super::station::{element_of, native, open_sample, put_cpu, put_on, select_placement};
use kxcore::{exec_arg, Workspace};

/// What the user sees of the PLC: the overview (stations, slots, channels, findings) and the drawn channels.
pub(super) fn state(w: &Workspace, pages: &[i64]) -> State {
    let mut overview = serde_json::to_value(kxcore::plc::overview(w)).expect("overview as JSON");
    overview.as_object_mut().expect("object").remove("selected");
    let (reg, shown) = channels(w, pages);
    (overview, reg, shown)
}

/// The first places where two JSON values differ.
fn differences(a: &serde_json::Value, b: &serde_json::Value, at: &str, out: &mut Vec<String>) {
    use serde_json::Value::{Array, Object};
    match (a, b) {
        (Object(x), Object(y)) => x
            .keys()
            .chain(y.keys())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .for_each(|k| differences(x.get(k).unwrap_or(&serde_json::Value::Null), y.get(k).unwrap_or(&serde_json::Value::Null), &format!("{at}.{k}"), out)),
        (Array(x), Array(y)) if x.len() == y.len() => x.iter().zip(y).enumerate().for_each(|(i, (p, q))| differences(p, q, &format!("{at}[{i}]"), out)),
        _ if a != b => out.push(format!("{at}: {} / {}", a.to_string().chars().take(160).collect::<String>(), b.to_string().chars().take(160).collect::<String>())),
        _ => {}
    }
}

/// Both states are the same; says where they differ when they are not.
pub(super) fn assert_same(a: &State, b: &State, what: &str) {
    let mut found = Vec::new();
    differences(&a.0, &b.0, "overview", &mut found);
    assert!(found.is_empty(), "{what}: {found:#?}");
    assert_eq!(a.1, b.1, "{what}: registers");
    assert_eq!(a.2, b.2, "{what}: views");
}

pub(super) type State = (serde_json::Value, super::channels::Channels, super::channels::Shown);

/// A project with a station, two cards and a linked box. Returns the box too.
pub(super) fn built(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, String, i64, kxmodel::PlacementId) {
    let (mut w, p, firm, page, form) = open_sample(tag);
    put_cpu(&mut w, page);
    for (typ, slot, sheet) in [("PCD2.E110", 0, 990), ("PCD2.W340", 1, 991)] {
        let r = exec_arg(&mut w, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz={slot};typ={typ};blatt={sheet};formular={form}")));
        assert!(r.ok, "{typ}: {}", r.message);
    }
    let b1 = put_on(&mut w, page, kxsdk::api::library::plc::BOX_ONE, 800.0, 400.0);
    select_placement(&mut w, page, b1);
    let r = exec_arg(&mut w, "plc.link", Some("station=1;steckplatz=0;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    (w, p, firm, form, page, b1)
}

/// What a channel of the card in `slot` of the first station holds: data point, text and field device.
pub(super) fn used(w: &Workspace, slot: u16, channel: &str) -> Option<(String, String, String)> {
    let o = kxcore::plc::overview(w);
    let m = o.stations[0].slots.iter().find(|s| s.slot == slot)?.module.as_ref()?;
    m.channels.iter().find(|c| c.name == channel)?.uses.first().map(|u| (u.dp.clone(), u.text.clone(), u.device.clone()))
}

#[test]
fn the_plc_commands_change_the_plc_and_each_is_one_undo_step() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _firm_project, _firm, _form, page, _) = built("commands");
    let pages = [page, 990, 991, 992];
    let start = state(&w, &pages);
    let record = w.doc.plc_record();
    let steps: Vec<(&str, String)> = vec![
        ("plc.station", "aktion=aendern;station=1;name=Lüftung;bus=5".into()),
        ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E0;dp=L01.VE21.SM01;geraet=-F1;klasse=DI;text=Störung".into()),
        ("plc.assign", "aktion=aendern;station=1;steckplatz=0;kanal=E0;feld=text;wert=Störung ausgelöst".into()),
        ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E1;dp=L01.VE21.SM02;klasse=DI;text=Betrieb".into()),
        ("plc.assign", "aktion=loesen;station=1;steckplatz=0;kanal=E1".into()),
        ("plc.config", "station=1;steckplatz=1;kanal=E0;stellung=T".into()),
        ("plc.module", "aktion=umstecken;station=1;steckplatz=0;nach=2".into()),
        ("plc.module", "aktion=entfernen;station=1;steckplatz=2".into()),
    ];
    let mut states = vec![start];
    for (n, (cmd, arg)) in steps.iter().enumerate() {
        let r = exec_arg(&mut w, cmd, Some(arg.as_str()));
        assert!(r.ok, "{cmd} {arg}: {}", r.message);
        let x = state(&w, &pages);
        assert_ne!(Some(&x), states.last(), "{cmd} {arg} changed something");
        // what the command did to the PLC
        let o = kxcore::plc::overview(&w);
        match n {
            0 => assert_eq!((o.stations[0].name.as_str(), o.stations[0].bus_addr), ("Lüftung", Some(5))),
            1 => assert_eq!(used(&w, 0, "E0"), Some(("L01.VE21.SM01".into(), "Störung".into(), "-F1".into()))),
            2 => assert_eq!(used(&w, 0, "E0").map(|u| u.1), Some("Störung ausgelöst".into())),
            3 => assert_eq!(used(&w, 0, "E1").map(|u| (u.0, u.1)), Some(("L01.VE21.SM02".into(), "Betrieb".into()))),
            4 => assert_eq!(used(&w, 0, "E1"), None),
            5 => assert_eq!(o.stations[0].slots.iter().find(|s| s.slot == 1).and_then(|s| s.module.as_ref()).unwrap().channels.iter().find(|c| c.name == "E0").unwrap().setting.as_deref(), Some("T")),
            6 => assert_eq!((used(&w, 0, "E0"), used(&w, 2, "E0").map(|u| u.0)), (None, Some("L01.VE21.SM01".into()))),
            _ => assert!(o.stations[0].slots.iter().find(|s| s.slot == 2).is_none_or(|s| s.module.is_none()), "the card of slot 2 is gone"),
        }
        states.push(x);
    }
    // what the commands refuse, they refuse with a message, and nothing changes
    let done = states.last().unwrap().clone();
    for (cmd, arg) in [
        ("plc.setting", "station=1;steckplatz=0;name=abschluss_x.0;wert=geschlossen"),
        ("plc.auto", "station=1"),
        ("plc.module", "aktion=umstecken;station=1;steckplatz=5;nach=0"),
        ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E99;dp=X"),
        ("plc.station", "aktion=aendern;station=1;kopf=PCD9.X"),
    ] {
        let r = exec_arg(&mut w, cmd, Some(arg));
        assert!(!r.ok && !r.message.is_empty(), "{cmd} {arg} is refused with a message: {}", r.message);
    }
    assert_same(&state(&w, &pages), &done, "after the refused commands");
    // nothing is out of date: the answer says so and no step is made (the undo below would show one)
    let r = exec_arg(&mut w, "plc.refresh", None);
    assert!(r.ok && r.message == "SPS aktuell.", "{}", r.message);
    assert_same(&state(&w, &pages), &done, "after the refresh");
    for back in (0..steps.len()).rev() {
        assert!(w.undo(), "undo of {}", steps[back].0);
        assert_same(&state(&w, &pages), &states[back], &format!("after undoing {} {}", steps[back].0, steps[back].1));
    }
    assert_eq!(w.doc.plc_record(), record, "the PLC data are back");
    for (n, (cmd, _)) in steps.iter().enumerate() {
        assert!(w.redo(), "redo of {cmd}");
        assert_same(&state(&w, &pages), &states[n + 1], &format!("after redoing {cmd}"));
    }
}

/// A card page is drawn, one undo step takes it back; the card is tagged by the sheet at once.
#[test]
fn a_card_page_is_drawn_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, form, page, _) = built("card-page");
    let pages = [page, 990, 991, 992];
    let start = state(&w, &pages);
    let arg = format!("typ=PCD2.E165;station=1;steckplatz=3;blatt=992;formular={form}");
    let r = exec_arg(&mut w, "plc.sheet", Some(&arg));
    assert!(r.ok, "{}", r.message);
    let done = state(&w, &pages);
    assert_ne!(done, start);
    let tag = |w: &Workspace| {
        w.doc
            .devices()
            .placements()
            .iter()
            .filter(|p| p.page == 992 && p.class == kxmodel::Class::PlcModule && p.role == kxmodel::Role::Main)
            .filter_map(|p| p.device.and_then(|d| w.doc.devices().device(d).map(|d| d.tag.clone())))
            .collect::<Vec<_>>()
    };
    assert_eq!(tag(&w), vec!["992D1".to_string()]);
    assert!(w.undo());
    assert_same(&state(&w, &pages), &start, "after undo");
    assert!(w.redo());
    assert_same(&state(&w, &pages), &done, "after redo");
}

/// Boxes: linking a selected box, letting go, a new box for a channel by clicking, and jumping to a card.
#[test]
fn boxes_are_linked_placed_and_found_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, page, _) = built("boxes");
    let pages = [page, 990, 991];
    let first = state(&w, &pages);
    let box_of = |w: &Workspace| {
        let devs = w.doc.devices();
        devs.placements().iter().find(|p| p.class == kxmodel::Class::PlcChannel && p.role == kxmodel::Role::Linked && p.page == page).expect("the linked box").id
    };
    let boxed = |w: &Workspace, channel: usize| native(w).cards.iter().find(|c| c.typ == "PCD2.E110").and_then(|c| c.channels.get(channel)).map(|c| c.boxed.is_some());
    assert_eq!(boxed(&w, 0), Some(true));
    let mut states = vec![first];
    let run = |w: &mut Workspace, cmd: &str, arg: &str| {
        let b = box_of(w);
        select_placement(w, page, b);
        let r = exec_arg(w, cmd, Some(arg).filter(|a| !a.is_empty()));
        assert!(r.ok, "{cmd} {arg}: {}", r.message);
        state(w, &pages)
    };
    // the box lets go of E0 and takes E1
    let x = run(&mut w, "plc.unlink", "");
    assert_ne!(Some(&x), states.last(), "unlinking changes the drawing");
    assert_eq!((boxed(&w, 0), boxed(&w, 1)), (Some(false), Some(false)));
    states.push(x);
    let x = run(&mut w, "plc.link", "station=1;steckplatz=0;kanal=E1");
    assert_ne!(Some(&x), states.last());
    assert_eq!((boxed(&w, 0), boxed(&w, 1)), (Some(false), Some(true)));
    states.push(x);
    // a new box for E2: the command hangs it on the pointer, the click places and links it
    let r = exec_arg(&mut w, "plc.place", Some("station=1;steckplatz=0;kanal=E2"));
    assert!(r.ok, "{}", r.message);
    for kind in ["move", "down", "up"] {
        w.input(kxcore::InputEv { kind: kind.into(), page, x: 900.0, y: 300.0, tol: 3.0, shift: false, alt: true, ctrl: false });
    }
    w.input(kxcore::InputEv { kind: "cancel".into(), page, x: 900.0, y: 300.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    let x = state(&w, &pages);
    assert_ne!(Some(&x), states.last(), "the click places a box");
    assert_eq!(boxed(&w, 2), Some(true));
    states.push(x);
    // a card is found: its card page is shown
    let r = exec_arg(&mut w, "plc.place", Some("station=1;steckplatz=1"));
    assert!(r.ok && r.message.starts_with("/991."), "{}", r.message);
    for back in (0..states.len() - 1).rev() {
        assert!(w.undo());
        assert_same(&state(&w, &pages), &states[back], &format!("back to {back}"));
    }
}

/// A station is drawn by placing its CPU, the holder and the cards follow.
#[test]
fn a_station_is_drawn_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, page, form) = open_sample("station");
    let pages = [page, 990];
    let before = kxcore::plc::overview(&w).stations.len();
    let start = state(&w, &pages);
    let click = |w: &mut Workspace, x: f64, y: f64| {
        w.set_view_page(page);
        for kind in ["move", "down", "up"] {
            w.input(kxcore::InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
        }
        w.input(kxcore::InputEv { kind: "cancel".into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
    };
    let mut states = vec![start];
    for (cmd, arg, at) in [("plc.station", "aktion=neu;kopf=PCD2.M4560".to_string(), [300.0, 600.0]), ("plc.card", "typ=PCD2.C1000".to_string(), [300.0, 400.0])] {
        w.set_view_page(page);
        let r = exec_arg(&mut w, cmd, Some(&arg));
        assert!(r.ok, "{cmd}: {}", r.message);
        click(&mut w, at[0], at[1]);
        let x = state(&w, &pages);
        assert_ne!(Some(&x), states.last(), "{cmd} placed something");
        states.push(x);
    }
    let o = kxcore::plc::overview(&w);
    assert_eq!((o.stations.len(), o.stations[0].holders.clone()), (before + 1, vec!["PCD2.C1000".to_string()]));
    let arg = format!("typ=PCD2.E110;station=1;steckplatz=3;blatt=990;formular={form}");
    let r = exec_arg(&mut w, "plc.module", Some(&arg));
    assert!(r.ok, "{}", r.message);
    let o = kxcore::plc::overview(&w);
    let card = o
        .stations
        .iter()
        .find(|s| s.id == 1)
        .and_then(|s| s.slots.iter().find(|x| x.slot == 3).and_then(|x| x.module.as_ref().map(|m| (m.info.typ.clone(), m.channels.len()))))
        .expect("the card in slot 3");
    assert_eq!(card, ("PCD2.E110".to_string(), 8));
    // a station is its CPU: deleting it in the PLC data is refused
    let r = exec_arg(&mut w, "plc.station", Some("aktion=loeschen;station=1"));
    assert!(!r.ok && !r.message.is_empty(), "{}", r.message);
    // the CPU, the holder and the card page are one step each
    for _ in 0..3 {
        assert!(w.undo());
    }
    assert_same(&state(&w, &pages), &states[0], "after undoing all");
}

/// The address of the first free channel of the card in slot 1.
pub(super) fn free_channel(w: &Workspace) -> String {
    let nat = native(w);
    nat.cards.iter().find(|c| c.typ == "PCD2.W340").and_then(|c| c.channels.iter().find(|x| x.boxed.is_none())).map(|c| c.address.clone()).expect("a free channel on the analog card")
}

/// A chain from a principle symbol draws the PLC box, links it with the next free channel and draws the signal core;
/// one undo step takes all of it back.
#[test]
fn a_chain_draws_and_links_the_plc_box_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, page, _) = built("chain-box");
    let pages = [page, 100, 105, 990, 991, 992];
    let sym = w.doc.model(100).unwrap().devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
    let start = state(&w, &pages);
    let paper = w.doc.header(105).unwrap().paper;
    let arg = format!("prinzip=100:{sym};aks=L01.TF11;kanal={};blatt=105;x={};y={}", free_channel(&w), paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5);
    let r = exec_arg(&mut w, "pr.chain", Some(&arg));
    assert!(r.ok && r.message.contains("SPS-Box"), "{}", r.message);
    let boxed =
        |w: &Workspace| kxcore::plc::overview(w).stations.iter().flat_map(|s| s.slots.iter()).filter_map(|x| x.module.as_ref()).flat_map(|m| m.channels.iter()).filter(|c| !c.drawn.is_empty()).count();
    assert_eq!(boxed(&w), 2, "the box of the chain is linked next to the one of the setup");
    assert_ne!(state(&w, &pages), start);
    assert!(w.undo(), "one undo step");
    assert_same(&state(&w, &pages), &start, "after undoing the chain");
}

/// The empty fields of the PLC symbols show their grey hints on the sheet: the picture differs from the plain draw list.
#[test]
fn the_empty_plc_fields_show_their_hints() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, page, _) = built("hints");
    let mut with_hints = 0;
    for n in [page, 990, 991] {
        let plain = {
            let (items, header) = (w.doc.page_items(n), w.doc.header(n).unwrap());
            kxrender::picture::page_picture(&header, &items, vec![])
        };
        let shown = w.doc.page_bytes(n).0;
        with_hints += usize::from(plain != shown);
    }
    assert!(with_hints > 0, "an empty field of a card or box has its hint");
}

/// Without class and signal, `plc.assign` takes both from the data point of the plant model, which a kloxy project
/// keeps in its own file.
#[test]
fn a_data_point_takes_its_class_from_the_plant_model() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, _page, _) = built("demands");
    let temp = kxtest::Temp::new("plc-demands-catalog");
    let dir = temp.join("katalog");
    kxcatalog::Catalog::init_with_seed(&dir, &kxcatalog::Author("Test".into())).expect("start catalog");
    kxcore::settings::update(&serde_json::json!({ "paths": { "catalog_dir": dir.display().to_string() } })).expect("catalog folder");
    // a unit of the catalog needs channels for its data points
    let r = exec_arg(&mut w, "pr.aggregate", Some("typ=PU;name=Pumpe Nord;anlage=L01;blatt=105;spalte=2"));
    assert!(r.ok, "{}", r.message);
    let demands = kxcore::plc::demands(&w);
    assert!(!demands.is_empty(), "the sample plant has data points that need a channel");
    let di = demands.iter().find(|d| format!("{:?}", d.class) == "Di").expect("a digital input data point");
    let arg = format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E1;dp={}", di.dp);
    let r = exec_arg(&mut w, "plc.assign", Some(&arg));
    assert!(r.ok, "{}", r.message);
    let uses = format!("{:?}", w.doc.plc_record().uses);
    assert!(uses.contains(&format!("device: {:?}", di.device)), "the device of the data point is the one of the plant model: {uses}");
    assert_eq!(used(&w, 0, "E1").map(|u| u.0), Some(di.dp.clone()));
}

/// Moving a card into another column renames it by the path rule; the PLC data stay with their cards and boxes (a
/// placement keeps its id, so nothing is renumbered), and the undo gives the same.
#[test]
fn the_plc_data_stay_with_their_symbols_when_the_path_rule_renames() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut w, _p, _firm, _form, page, _) = built("rename");
    let pages = [page, 990, 991, 992];
    let start = state(&w, &pages);
    let record = w.doc.plc_record();
    let tags = |w: &Workspace| w.doc.devices().devices().iter().map(|d| d.tag.clone()).collect::<Vec<_>>();
    let before = tags(&w);
    // the card of slot 1 moves one column to the right
    let card = native(&w).cards.iter().find(|c| c.page == 991).map(|c| c.sym).expect("the card");
    let (sheet, element) = (w.doc.sheet_id(991).unwrap(), element_of(&w, 991, card));
    w.doc.edit(991, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![element], by: [40.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
    w.follow_pending();
    assert_ne!(tags(&w), before, "the rule renamed devices");
    assert_eq!(w.doc.plc_record(), record, "the PLC data keep their symbols");
    assert!(w.undo());
    w.follow_pending();
    assert_same(&state(&w, &pages), &start, "after undo");
    assert_eq!(tags(&w), before);
}

#[test]
fn a_stale_channel_choice_cannot_reassign_another_box() {
    let (mut w, _p, _firm, _form, page, first) = built("stale-box");
    let menu = w.context_items(page, [800., 400.], 10.);
    let channels = menu.items.iter().find(|item| item.label == "Kanal").expect("channel menu on the box");
    assert_eq!(channels.items.len(), 2);
    let link = channels
        .items
        .iter()
        .flat_map(|card| &card.items)
        .find(|item| item.enabled && item.cmd == "plc.link" && item.arg.as_deref().is_some_and(|a| a.starts_with("station=1;steckplatz=0;kanal=E1;")))
        .expect("free input on the first module");
    let arg = link.arg.as_deref().unwrap();
    let second = put_on(&mut w, page, kxsdk::api::library::plc::BOX_ONE, 900.0, 400.0);
    select_placement(&mut w, page, second);
    let before = state(&w, &[page, 990]);
    assert!(!exec_arg(&mut w, "plc.link", Some(arg)).ok);
    assert_same(&before, &state(&w, &[page, 990]), "stale channel choice");
    select_placement(&mut w, page, first);
    let linked = exec_arg(&mut w, "plc.link", Some(arg));
    assert!(linked.ok, "{}", linked.message);
    assert_eq!(kxcore::plc::overview(&w).selected.unwrap().channel, "E1");
}
