//! The PLC commands give the same answer and the same drawing and data on an EWF project and on its kloxy copy, and
//! one undo step takes each of them back.

use super::channels::channels;
use super::station::{open_sample, put_on};
use kxcore::{exec, exec_arg, Workspace};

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

/// An EWF project, saved, with a station, two cards and a linked box. Returns the box too.
pub(super) fn built(tag: &str) -> (Workspace, kxtest::Projekt, kxcore::projdata::CompanyDirHere, String, i64, kxmodel::PlacementId) {
    let (mut ewf, p, firm, page, form) = open_sample(tag);
    let cpu = kxsdk::library::plc::native_id(&kxcore::projdata::company_dir(), "PCD2.M4560").unwrap();
    put_on(&mut ewf, page, &cpu, 300.0, 600.0);
    for (typ, slot, sheet) in [("PCD2.E110", 0, 990), ("PCD2.W340", 1, 991)] {
        let r = exec_arg(&mut ewf, "plc.module", Some(&format!("aktion=stecken;station=1;steckplatz={slot};typ={typ};blatt={sheet};formular={form}")));
        assert!(r.ok, "{typ}: {}", r.message);
    }
    let b1 = put_on(&mut ewf, page, kxsdk::library::plc::BOX_ONE, 800.0, 400.0);
    let sym = ewf.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(b1)).unwrap().symbol;
    ewf.select_ids(page, [sym]);
    let r = exec_arg(&mut ewf, "plc.link", Some("station=1;steckplatz=0;kanal=E0"));
    assert!(r.ok, "{}", r.message);
    assert!(exec(&mut ewf, "file.save").ok);
    (ewf, p, firm, form, page, b1)
}

/// An EWF project with a station, two cards and a linked box, and its kloxy copy. The project and the company folder
/// with the PLC library hold as long as the caller keeps the third value.
fn pair(tag: &str) -> (Workspace, Workspace, (kxtest::Projekt, kxcore::projdata::CompanyDirHere), String, i64) {
    let (mut ewf, p, firm, form, page, _) = built(tag);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    (ewf, k, (p, firm), form, page)
}

#[test]
fn the_plc_commands_are_the_same_on_both_stores_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("commands");
    let pages = [page, 990, 991, 992];
    let start = state(&ewf, &pages);
    assert_same(&start, &state(&k, &pages), "the copy starts the same");
    assert_eq!(ewf.doc.plc_record(), k.doc.plc_record(), "and holds the same PLC data");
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
    for (cmd, arg) in &steps {
        let arg = Some(arg.as_str()).filter(|a| !a.is_empty());
        let (a, b) = (exec_arg(&mut ewf, cmd, arg), exec_arg(&mut k, cmd, arg));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{cmd} {arg:?}");
        assert!(b.ok, "{cmd} {arg:?}: {}", b.message);
        let (x, y) = (state(&ewf, &pages), state(&k, &pages));
        assert_same(&x, &y, &format!("after {cmd} {arg:?}"));
        assert_eq!(ewf.doc.plc_record(), k.doc.plc_record(), "PLC data after {cmd} {arg:?}");
        assert_ne!(Some(&x), states.last(), "{cmd} {arg:?} changed something");
        states.push(x);
    }
    // what the command refuses it refuses the same, and nothing changes
    for (cmd, arg) in [
        ("plc.setting", "station=1;steckplatz=0;name=abschluss_x.0;wert=geschlossen"),
        ("plc.auto", "station=1"),
        ("plc.module", "aktion=umstecken;station=1;steckplatz=5;nach=0"),
        ("plc.assign", "aktion=zuweisen;station=1;steckplatz=0;kanal=E99;dp=X"),
        ("plc.station", "aktion=aendern;station=1;kopf=PCD9.X"),
    ] {
        let (a, b) = (exec_arg(&mut ewf, cmd, Some(arg)), exec_arg(&mut k, cmd, Some(arg)));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{cmd} {arg}");
        assert!(!b.ok, "{cmd} {arg} is refused");
    }
    assert_same(&state(&ewf, &pages), &state(&k, &pages), "after the refused commands");
    // nothing is out of date: the answer is the same and no step is made (the undo below would show one)
    let (a, b) = (exec_arg(&mut ewf, "plc.refresh", None), exec_arg(&mut k, "plc.refresh", None));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert_same(&state(&ewf, &pages), &state(&k, &pages), "after the refresh");
    for back in (0..steps.len()).rev() {
        assert!(ewf.undo() && k.undo(), "undo of {}", steps[back].0);
        assert_eq!(state(&ewf, &pages), states[back], "ewf after undoing {} {}", steps[back].0, steps[back].1);
        assert_eq!(state(&k, &pages), states[back], "kloxy after undoing {} {}", steps[back].0, steps[back].1);
        assert_eq!(ewf.doc.plc_record(), k.doc.plc_record(), "PLC data after undoing {}", steps[back].0);
    }
    for (n, (cmd, _)) in steps.iter().enumerate() {
        assert!(ewf.redo() && k.redo(), "redo of {cmd}");
        assert_eq!(state(&ewf, &pages), states[n + 1], "ewf after redoing {cmd}");
        assert_eq!(state(&k, &pages), states[n + 1], "kloxy after redoing {cmd}");
    }
}

/// The PLC state without the tags of the cards: an EWF project numbers by its path rule in the follow-up, a kloxy project
/// at once.
fn untagged(w: &Workspace, pages: &[i64]) -> State {
    let (mut overview, reg, mut shown) = state(w, pages);
    for station in overview["stations"].as_array_mut().expect("stations") {
        for slot in station["slots"].as_array_mut().expect("slots") {
            if let Some(module) = slot["module"].as_object_mut() {
                module.remove("tag");
            }
        }
    }
    shown.iter_mut().for_each(|v| v.2.retain(|t| t.0 != "Tag"));
    (overview, reg, shown)
}

/// A card page is drawn the same on both stores, one undo step takes it back. The tag of the card differs while an EWF
/// project has not followed its path rule yet: the kloxy store numbers by the sheet at once.
#[test]
fn a_card_page_is_drawn_the_same_on_both_stores_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, form, page) = pair("card-page");
    let pages = [page, 990, 991, 992];
    let untagged = |w: &Workspace| untagged(w, &pages);
    let start = untagged(&k);
    assert_same(&untagged(&ewf), &start, "the copy starts the same");
    let arg = format!("typ=PCD2.E165;station=1;steckplatz=3;blatt=992;formular={form}");
    let (a, b) = (exec_arg(&mut ewf, "plc.sheet", Some(&arg)), exec_arg(&mut k, "plc.sheet", Some(&arg)));
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
    assert_same(&untagged(&ewf), &untagged(&k), "after the card page");
    assert_ne!(untagged(&k), start);
    let tag = |w: &Workspace| {
        w.doc
            .devices()
            .placements()
            .iter()
            .filter(|p| p.page == 992 && p.class == kxmodel::Class::PlcModule && p.role == kxmodel::Role::Main)
            .filter_map(|p| p.device.and_then(|d| w.doc.devices().device(d).map(|d| d.tag.clone())))
            .collect::<Vec<_>>()
    };
    assert_eq!(tag(&k), vec!["992D1".to_string()]);
    assert_eq!(tag(&ewf).len(), 1);
    let done = untagged(&k);
    for w in [&mut ewf, &mut k] {
        assert!(w.undo());
    }
    assert_same(&untagged(&ewf), &start, "ewf after undo");
    assert_same(&untagged(&k), &start, "kloxy after undo");
    for w in [&mut ewf, &mut k] {
        assert!(w.redo());
    }
    assert_same(&untagged(&ewf), &done, "ewf after redo");
    assert_same(&untagged(&k), &done, "kloxy after redo");
}

/// Boxes: linking a selected box, letting go, a new box for a channel by clicking, and jumping to a card.
#[test]
fn boxes_are_linked_placed_and_found_the_same_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("boxes");
    let pages = [page, 990, 991];
    let first = state(&k, &pages);
    assert_same(&state(&ewf, &pages), &first, "the copy starts the same");
    let box_of = |w: &Workspace| {
        let devs = w.doc.devices();
        let b = devs.placements().iter().find(|p| p.class == kxmodel::Class::PlcChannel && p.role == kxmodel::Role::Linked && p.page == page).expect("the linked box");
        w.doc.model(page).unwrap().devices.iter().find(|d| d.placement == Some(b.id)).unwrap().symbol
    };
    let mut states = vec![first];
    let run = |ewf: &mut Workspace, k: &mut Workspace, cmd: &str, arg: &str, select: bool| {
        for w in [&mut *ewf, &mut *k] {
            if select {
                let sym = box_of(w);
                w.select_ids(page, [sym]);
            }
        }
        let (a, b) = (exec_arg(ewf, cmd, Some(arg)), exec_arg(k, cmd, Some(arg)));
        assert_eq!((a.ok, &a.message), (b.ok, &b.message), "{cmd} {arg}");
        assert!(b.ok, "{cmd} {arg}: {}", b.message);
        let (x, y) = (state(ewf, &pages), state(k, &pages));
        assert_same(&x, &y, &format!("after {cmd} {arg}"));
        assert_eq!(ewf.doc.plc_record(), k.doc.plc_record(), "PLC data after {cmd} {arg}");
        (x, y)
    };
    // the box lets go of E0 and takes E1
    let (x, _) = run(&mut ewf, &mut k, "plc.unlink", "", true);
    assert_ne!(Some(&x), states.last(), "unlinking changes the drawing");
    states.push(x);
    let (x, _) = run(&mut ewf, &mut k, "plc.link", "station=1;steckplatz=0;kanal=E1", true);
    assert_ne!(Some(&x), states.last());
    states.push(x);
    // a new box for E2: the command hangs it on the pointer, the click places and links it
    for w in [&mut ewf, &mut k] {
        let r = exec_arg(w, "plc.place", Some("station=1;steckplatz=0;kanal=E2"));
        assert!(r.ok, "{}", r.message);
        for kind in ["move", "down", "up"] {
            w.input(kxcore::InputEv { kind: kind.into(), page, x: 900.0, y: 300.0, tol: 3.0, shift: false, alt: true, ctrl: false });
        }
        w.input(kxcore::InputEv { kind: "cancel".into(), page, x: 900.0, y: 300.0, tol: 3.0, shift: false, alt: false, ctrl: false });
    }
    let (x, y) = (state(&ewf, &pages), state(&k, &pages));
    assert_same(&x, &y, "after the click");
    assert_ne!(Some(&x), states.last(), "the click places a box");
    assert_eq!(ewf.doc.plc_record(), k.doc.plc_record());
    states.push(x);
    // a card is found: its card page is shown
    let (a, b) = (exec_arg(&mut ewf, "plc.place", Some("station=1;steckplatz=1")), exec_arg(&mut k, "plc.place", Some("station=1;steckplatz=1")));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert!(b.ok && b.message.starts_with("/991."), "{}", b.message);
    for back in (0..states.len() - 1).rev() {
        assert!(ewf.undo() && k.undo());
        assert_same(&state(&ewf, &pages), &states[back], &format!("ewf back to {back}"));
        assert_same(&state(&k, &pages), &states[back], &format!("kloxy back to {back}"));
    }
}

/// A station is drawn by placing its CPU, the holder and the cards follow, on a kloxy project as on EWF.
#[test]
fn a_station_is_drawn_the_same_on_both_stores_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, p, _firm, page, form) = open_sample("station");
    assert!(exec(&mut ewf, "file.save").ok);
    assert!(exec(&mut ewf, "file.tokloxy").ok);
    let mut k = Workspace::open_ewf(&p.path().with_extension("kxs"));
    assert!(k.doc.kloxy.is_some(), "{:?}", k.doc.error);
    kxcore::plc::ensure_symbols_now(&mut k);
    let pages = [page, 990];
    let start = state(&k, &pages);
    assert_same(&state(&ewf, &pages), &start, "the copy starts the same");
    let click = |w: &mut Workspace, x: f64, y: f64| {
        w.set_view_page(page);
        for kind in ["move", "down", "up"] {
            w.input(kxcore::InputEv { kind: kind.into(), page, x, y, tol: 3.0, shift: false, alt: true, ctrl: false });
        }
        w.input(kxcore::InputEv { kind: "cancel".into(), page, x, y, tol: 3.0, shift: false, alt: false, ctrl: false });
    };
    let mut states = vec![start];
    for (cmd, arg, at) in [("plc.station", "aktion=neu;kopf=PCD2.M4560".to_string(), [300.0, 600.0]), ("plc.card", "typ=PCD2.C1000".to_string(), [300.0, 400.0])] {
        for w in [&mut ewf, &mut k] {
            w.set_view_page(page);
            let r = exec_arg(w, cmd, Some(&arg));
            assert!(r.ok, "{cmd}: {}", r.message);
            click(w, at[0], at[1]);
        }
        let (x, y) = (state(&ewf, &pages), state(&k, &pages));
        assert_same(&x, &y, &format!("after {cmd}"));
        assert_eq!(ewf.doc.plc_record(), k.doc.plc_record(), "PLC data after {cmd}");
        assert_ne!(Some(&x), states.last(), "{cmd} placed something");
        states.push(x);
    }
    let arg = format!("typ=PCD2.E110;station=1;steckplatz=3;blatt=990;formular={form}");
    let (a, b) = (exec_arg(&mut ewf, "plc.module", Some(&arg)), exec_arg(&mut k, "plc.module", Some(&arg)));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert!(b.ok, "{}", b.message);
    // the tag of the card page differs while an EWF project has not followed its path rule
    let card = |w: &Workspace| {
        kxcore::plc::overview(w)
            .stations
            .iter()
            .find(|s| s.id == 1)
            .and_then(|s| s.slots.iter().find(|x| x.slot == 3).and_then(|x| x.module.as_ref().map(|m| (m.info.typ.clone(), m.drawn.clone(), m.channels.len()))))
            .expect("the card in slot 3")
    };
    assert_eq!(card(&ewf), card(&k));
    // a station is its CPU: deleting it in the PLC data is refused on both stores
    let (a, b) = (exec_arg(&mut ewf, "plc.station", Some("aktion=loeschen;station=1")), exec_arg(&mut k, "plc.station", Some("aktion=loeschen;station=1")));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert!(!b.ok);
    // the CPU, the holder and the card page are one step each
    for _ in 0..3 {
        assert!(ewf.undo() && k.undo());
    }
    assert_same(&state(&ewf, &pages), &states[0], "ewf after undoing all");
    assert_same(&state(&k, &pages), &states[0], "kloxy after undoing all");
}

/// The address of the first free channel of the card in slot 1.
pub(super) fn free_channel(w: &Workspace) -> String {
    let nat = kxplant::plc::native::read_model(&w.doc.devices());
    nat.cards.iter().find(|c| c.typ == "PCD2.W340").and_then(|c| c.channels.iter().find(|x| x.boxed.is_none())).map(|c| c.address.clone()).expect("a free channel on the analog card")
}

/// A chain from a principle symbol draws the PLC box, links it with the next free channel and draws the signal core,
/// the same on both stores; one undo step takes all of it back.
#[test]
fn a_chain_draws_and_links_the_plc_box_the_same_on_both_stores_with_undo() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("chain-box");
    let pages = [page, 100, 105, 990, 991, 992];
    let sym = k.doc.model(100).unwrap().devices.iter().find(|d| d.tag().is_empty() && d.placement.is_some()).and_then(|d| d.placement).expect("a principle symbol without a device");
    let start = state(&k, &pages);
    assert_same(&state(&ewf, &pages), &start, "the copy starts the same");
    let paper = ewf.doc.header(105).unwrap().paper;
    let arg = format!("prinzip=100:{sym};aks=L01.TF11;kanal={};blatt=105;x={};y={}", free_channel(&k), paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.5);
    let (a, b) = (exec_arg(&mut ewf, "pr.chain", Some(&arg)), exec_arg(&mut k, "pr.chain", Some(&arg)));
    let said = |m: &str| m.split(" Nachgeführt:").next().unwrap_or_default().to_string();
    assert_eq!((a.ok, said(&a.message)), (b.ok, said(&b.message)));
    assert!(b.ok && b.message.contains("SPS-Box"), "{}", b.message);
    assert_same(&state(&ewf, &pages), &state(&k, &pages), "after the chain");
    assert_eq!(ewf.doc.plc_record(), k.doc.plc_record());
    let boxed =
        |w: &Workspace| kxcore::plc::overview(w).stations.iter().flat_map(|s| s.slots.iter()).filter_map(|x| x.module.as_ref()).flat_map(|m| m.channels.iter()).filter(|c| !c.drawn.is_empty()).count();
    assert_eq!((boxed(&ewf), boxed(&k)), (2, 2), "the box of the chain is linked next to the one of the setup");
    for w in [&mut ewf, &mut k] {
        assert!(w.undo(), "one undo step");
    }
    assert_same(&state(&ewf, &pages), &start, "ewf after undoing the chain");
    assert_same(&state(&k, &pages), &start, "kloxy after undoing the chain");
}

/// The empty fields of the PLC symbols show their grey hints on a kloxy sheet as on its EWF original: the pictures are the
/// same, and differ from the plain draw list.
#[test]
fn the_empty_plc_fields_show_the_same_hints_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("hints");
    let mut with_hints = 0;
    for n in [page, 990, 991] {
        let plain = {
            let (items, header) = (k.doc.page_items(n), k.doc.header(n).unwrap());
            kxrender::picture::page_picture(&header, &items, vec![])
        };
        let shown = k.doc.page_bytes(n).0;
        assert_eq!(ewf.doc.page_bytes(n).0, shown, "sheet {n} reads the same on both stores");
        with_hints += usize::from(plain != shown);
    }
    assert!(with_hints > 0, "an empty field of a card or box has its hint");
}

/// Without class and signal, `plc.assign` takes both from the data point of the plant model, which a kloxy project
/// keeps in its own file: the demands and the assignment are the same on both stores.
#[test]
fn a_data_point_takes_its_class_from_the_plant_model_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("demands");
    let temp = kxtest::Temp::new("plc-demands-catalog");
    let dir = temp.join("katalog");
    kxcatalog::Catalog::init_with_seed(&dir, &kxcatalog::Author("Test".into())).expect("start catalog");
    kxcore::settings::update(&serde_json::json!({ "paths": { "catalog_dir": dir.display().to_string() } })).expect("catalog folder");
    // a unit of the catalog needs channels for its data points
    let unit = "typ=PU;name=Pumpe Nord;anlage=L01;blatt=105;spalte=2";
    let (a, b) = (exec_arg(&mut ewf, "pr.aggregate", Some(unit)), exec_arg(&mut k, "pr.aggregate", Some(unit)));
    assert!(a.ok && b.ok, "{} / {}", a.message, b.message);
    let demands = kxcore::plc::demands(&k);
    assert!(!demands.is_empty(), "the sample plant has data points that need a channel");
    assert_eq!(format!("{:?}", kxcore::plc::demands(&ewf)), format!("{demands:?}"));
    let di = demands.iter().find(|d| format!("{:?}", d.class) == "Di").expect("a digital input data point");
    let arg = format!("aktion=zuweisen;station=1;steckplatz=0;kanal=E1;dp={}", di.dp);
    let (a, b) = (exec_arg(&mut ewf, "plc.assign", Some(&arg)), exec_arg(&mut k, "plc.assign", Some(&arg)));
    assert_eq!((a.ok, &a.message), (b.ok, &b.message));
    assert!(b.ok, "{}", b.message);
    let uses = |w: &Workspace| format!("{:?}", w.doc.plc_record().uses);
    assert_eq!(uses(&ewf), uses(&k));
    assert!(uses(&k).contains(&format!("device: {:?}", di.device)), "the device of the data point is the one of the plant model: {}", uses(&k));
    let pages = [page, 990, 991];
    assert_same(&state(&ewf, &pages), &state(&k, &pages), "after assigning by the plant model");
}

/// Moving a card into another column renames it by the path rule on either store; the PLC data stay with their cards and
/// boxes (a placement keeps its id on a kloxy project, so nothing is renumbered there), and the undo gives the same.
#[test]
fn the_plc_data_stay_with_their_symbols_when_the_path_rule_renames_on_both_stores() {
    let _einst = kxcore::settings::SettingsHere::enter();
    let (mut ewf, mut k, _p, _form, page) = pair("rename");
    let pages = [page, 990, 991, 992];
    let start = untagged(&k, &pages);
    let record = k.doc.plc_record();
    let tags = |w: &Workspace| w.doc.devices().devices().iter().map(|d| d.tag.clone()).collect::<Vec<_>>();
    let before = tags(&k);
    for w in [&mut ewf, &mut k] {
        // the card of slot 1 moves one column to the right
        let element = w.doc.model(991).unwrap().devices.iter().find(|d| d.class == kxmodel::Class::PlcModule && d.role == kxmodel::Role::Main).map(|d| d.symbol).expect("the card");
        let sheet = w.doc.sheet_id(991).unwrap();
        w.doc.edit(991, |s| s.apply(&kxmodel::edit::Edit::Move { sheet, ids: vec![element], by: [40.0, 0.0], wires: kxmodel::edit::Wires::Stay }).map(|_| ())).expect("moved");
        w.follow_pending();
    }
    assert_ne!(tags(&k), before, "the rule renamed devices");
    assert_eq!(tags(&ewf), tags(&k), "the same names on both stores");
    assert_same(&untagged(&ewf, &pages), &untagged(&k, &pages), "after the move");
    assert_eq!((ewf.doc.plc_record(), k.doc.plc_record()), (record.clone(), record), "the PLC data keep their symbols");
    for w in [&mut ewf, &mut k] {
        assert!(w.undo());
        w.follow_pending();
    }
    assert_same(&untagged(&ewf, &pages), &start, "ewf after undo");
    assert_same(&untagged(&k, &pages), &start, "kloxy after undo");
    assert_eq!(tags(&k), before);
}
