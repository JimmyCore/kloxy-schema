//! Connecting devices: two contactors in line are joined by the command, one is moved by the mouse and its wire follows
//! without a short circuit; the nets are the same in the EWF project after save.

use super::hilfe::*;
use kxcore::settings::SettingsHere;
use kxcore::{exec, exec_arg, Workspace};
use kxmodel::{ElementId, Sheet};

/// The pin `name` of the device `tag` on a sheet.
fn pin_of(sheet: &Sheet, tag: &str, name: &str) -> ElementId {
    let d = sheet.devices.iter().find(|d| d.tag().trim_start_matches('-') == tag.trim_start_matches('-')).unwrap_or_else(|| panic!("device {tag}"));
    d.pin(name).unwrap_or_else(|| panic!("pin {name} of {tag}")).id
}

/// Places the contactor `symbol` with a click at `at`; gives its tag.
fn place(w: &mut Workspace, num: i64, symbol: &str, at: [f64; 2]) -> String {
    let before = w.doc.model(num).unwrap().devices.len();
    assert!(exec_arg(w, "tool.place", Some(symbol)).ok);
    let out = click(w, num, at[0], at[1]);
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(exec(w, "tool.select").ok);
    let m = w.doc.model(num).unwrap();
    assert!(m.devices.len() > before);
    m.devices.iter().filter(|d| !d.tag().is_empty()).max_by_key(|d| d.id).map(|d| d.tag()).expect("the new device")
}

#[test]
fn two_contactors_in_line_are_connected_moved_and_stay_connected_without_a_short_circuit() {
    let _settings = SettingsHere::enter();
    let (mut w, p) = open("connect");
    let (num, paper) = new_sheet(&mut w, "Verbinden", "elektro");
    let contactor = w.doc.book.search("Schütz", false, 5).first().expect("a contactor symbol").id.clone();
    let (x, y) = (paper[0] + paper[2] * 0.5, paper[1] + paper[3] * 0.4);
    let lower = place(&mut w, num, &contactor, [x, y]);
    let upper = place(&mut w, num, &contactor, [x, y + 100.0]);
    assert_ne!(lower, upper);
    let m = w.doc.model(num).unwrap();
    assert!(!m.nets.iter().any(|n| n.pins.len() > 1), "nothing is connected yet");

    {
        use kxmodel::edit::History;
        let k = w.doc.kloxy.as_mut().unwrap();
        let mark = k.mark();
        let ends = [pin_of(&m, &lower, "A1"), pin_of(&m, &upper, "A2")];
        let route = kxsdk::api::wiring::connect::connect_pins;
        let wire = route(k, num, ends, &Default::default(), 10.).unwrap();
        assert!(!wire.wires.is_empty());
        assert!(route(k, num, ends, &Default::default(), 10.).is_err());
        k.rewind(mark);
    }
    // select both and connect: the pin A2 of the upper one meets A1 of the lower one
    let ids: Vec<ElementId> = m.devices.iter().flat_map(|d| d.members.clone()).collect();
    w.select_ids(num, ids);
    let r = exec(&mut w, "arr.connect");
    assert!(r.ok, "{}", r.message);
    assert!(r.message.starts_with("Verbunden.") && r.message.contains("freie Anschlüsse bleiben"), "the message names the pins left: {}", r.message);
    let m = w.doc.model(num).unwrap();
    let (a, b) = (pin_of(&m, &lower, "A1"), pin_of(&m, &upper, "A2"));
    assert!(same_net(&m, a, b), "the lower A1 and the upper A2 are one net");
    assert!(!same_net(&m, pin_of(&m, &lower, "A2"), a) && !same_net(&m, pin_of(&m, &upper, "A1"), b), "the free pins stay free");
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(!same_net(&w.doc.model(num).unwrap(), a, b), "one undo step takes the connection back");
    assert!(exec(&mut w, "edit.redo").ok);

    // the mouse takes the upper contactor 40 pt to the right: the wire follows, the nets stay as they are
    let before = w.doc.model(num).unwrap();
    let d = before.devices.iter().find(|d| d.tag() == upper).unwrap().clone();
    let grab = [(d.pins[0].at[0] + d.pins[1].at[0]) / 2.0, (d.pins[0].at[1] + d.pins[1].at[1]) / 2.0];
    for (kind, dx) in [("move", 0.0), ("down", 0.0), ("move", 20.0), ("move", 40.0), ("up", 40.0)] {
        w.input(mouse(kind, num, grab[0] + dx, grab[1]));
    }
    let after = w.doc.model(num).unwrap();
    let now = after.devices.iter().find(|d| d.tag() == upper).unwrap();
    assert!((now.at[0] - d.at[0] - 40.0).abs() < 0.5, "the contactor moved from {:?} to {:?}", d.at, now.at);
    assert!(same_net(&after, a, b), "still connected after the move");
    assert!(kxmodel::joined_pins(&before, &after).is_empty(), "the move joined no other pins: no short circuit");
    assert_eq!(after.nets.iter().filter(|n| n.pins.len() > 1).count(), 1, "one connection, as before");
    let findings: Vec<String> = w.doc.connection_findings().expect("check").into_iter().filter(|f| f.page == num && !f.text.contains("nicht angeschlossen")).map(|f| f.text).collect();
    assert!(findings.is_empty(), "{findings:?}");

    // saved, EWF reads the same connection and the moved place
    save(&mut w);
    let e = ewf_sheet(p.path(), num);
    assert!(same_net(&e, pin_of(&e, &lower, "A1"), pin_of(&e, &upper, "A2")), "connected in the EWF sheet");
    assert!(!same_net(&e, pin_of(&e, &lower, "A2"), pin_of(&e, &upper, "A1")));
    let at_e = e.devices.iter().find(|d| d.tag().trim_start_matches('-') == upper.trim_start_matches('-')).unwrap().at;
    assert_eq!(at_e, now.at, "the moved place is written");
    assert_same_drawing(&after, &e);
}
