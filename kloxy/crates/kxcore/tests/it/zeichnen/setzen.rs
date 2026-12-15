//! Placing symbols: the place tool, double click, rotating, binding into wires, terminals.

use super::hilfe::*;
use kxcore::commands::inspect;
use kxcore::Tool;

/// A double click (two "down" at the same spot) with the symbol tool places two devices exactly on top of each other.
#[test]
fn place_double_click_stacks_two_devices() {
    let (mut w, _p) = open("b1");
    start_place(&mut w, "schliesser");
    let at = [FAR[0], FAR[1]];
    let n0 = symb_count(&w);
    w.input(ev("move", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    w.input(ev("up", at[0], at[1]));
    w.input(ev("down", at[0], at[1]));
    w.input(ev("up", at[0], at[1]));
    w.input(ev("double", at[0], at[1]));
    let n = symb_count(&w) - n0;
    assert_eq!(n, 1, "Doppelklick setzt {n} Geräte deckungsgleich übereinander");
}

/// Symbols with two or more pins that are no device (`is_device` false): the plan does not bind (`place_binds`); does the
/// click (`bind = !alt`, `place_symbol_ops` checks only `auto_break`) cut the wire anyway?
#[test]
fn non_device_symbol_cuts_wires_the_plan_does_not_show() {
    let (mut w, _p) = open("b20");
    let idx = w.doc.book.index();
    let mut found = Vec::new();
    for s in idx.iter() {
        let Some(sym) = w.doc.book.symbol(&s.path) else { continue };
        if !sym.is_device() && sym.pins().len() >= 2 {
            found.push((s.id.clone(), s.name.clone(), sym.pins().len()));
        }
    }
    eprintln!("{} Symbole mit Anschlüssen ohne Gerät: {:?}", found.len(), found.iter().take(101).collect::<Vec<_>>());
    let mut bad = Vec::new();
    for (id, name, _) in found.iter().take(15) {
        let r = exec_arg(&mut w, "tool.place", Some(id));
        if !r.ok {
            continue;
        }
        let mv = w.input(ev("move", FAR[0], FAR[1]));
        let Some(plan) = mv.place_plan else { continue };
        // lay a wire through two pins on one axis
        let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
        let pair = ps.iter().enumerate().flat_map(|(i, a)| ps[i + 1..].iter().map(move |b| (*a, *b))).find(|(a, b)| (a[0] - b[0]).abs() < 0.01 || (a[1] - b[1]).abs() < 0.01);
        let Some((a, b)) = pair else { continue };
        let dir = if (a[0] - b[0]).abs() < 0.01 { [0.0, 1.0] } else { [1.0, 0.0] };
        let (lo, hi) = if a[0] + a[1] < b[0] + b[1] { (a, b) } else { (b, a) };
        let n0 = count(&w);
        put_line(&mut w, [lo[0] - dir[0] * 50.0, lo[1] - dir[1] * 50.0], [hi[0] + dir[0] * 50.0, hi[1] + dir[1] * 50.0]);
        let mv = w.input(ev("move", FAR[0], FAR[1]));
        let plan = mv.place_plan.unwrap();
        let ln = count(&w);
        let out = w.input(ev("down", FAR[0], FAR[1]));
        let cut = out.committed.is_some() && lines(&w).iter().filter(|(i, _)| *i >= ln).count() > 0;
        eprintln!("{name} ({id}): Plan bindet {} ein, Klick trennt auf: {cut}", plan.wires.len());
        if cut != plan.bind {
            bad.push(name.clone());
        }
        // clean up
        while count(&w) > n0 {
            if !w.undo() {
                break;
            }
        }
        let n = count(&w);
        if n > n0 {
            w.doc.session.as_mut().unwrap().doc_mut(PAGE).unwrap().objects.truncate(n0);
            w.doc.touch(PAGE);
        }
    }
    assert!(bad.is_empty(), "Vorschau != Klick bei {bad:?}");
}

/// Binding a device into a wire whose cut-out piece carries a branch (dot): the branch then hangs free in the device,
/// without a hint in the preview.
#[test]
fn binding_cuts_off_a_branch_inside_the_device() {
    let (mut w, _p) = open("b21");
    start_place(&mut w, "schliesser");
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.unwrap();
    let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
    let (lo, hi) = if ps[0][1] < ps[1][1] { (ps[0], ps[1]) } else { (ps[1], ps[0]) };
    assert!((lo[0] - hi[0]).abs() < 0.01, "senkrechter Schliesser erwartet: {ps:?}");
    exec(&mut w, "tool.select");
    // vertical wire through both pins, branch to the right from the middle (with the line tool, so the dot appears)
    let x = lo[0];
    put_line(&mut w, [x, lo[1] - 60.0], [x, hi[1] + 60.0]);
    let mid = [x, ((lo[1] + hi[1]) / 2.0 / 10.0).round() * 10.0 + 4.0];
    exec(&mut w, "tool.line");
    w.input(ev("down", mid[0], mid[1]));
    w.input(ev("move", mid[0] + 100.0, mid[1]));
    w.input(ev("down", mid[0] + 100.0, mid[1]));
    w.input(ev("cancel", 0.0, 0.0));
    let start = start_place(&mut w, "schliesser");
    let _ = start;
    let mv = w.input(ev("move", FAR[0], FAR[1]));
    let plan = mv.place_plan.unwrap();
    eprintln!("Plan: bind {} gaps {:?} hint {:?}", plan.bind, plan.gaps, plan.hint);
    w.input(ev("down", FAR[0], FAR[1]));
    // is the branch still attached to something?
    let ls = lines(&w);
    let carried = ls.iter().filter(|(_, l)| !(l[1] == mid[1] && l[3] == mid[1])).any(|(_, l)| {
        let (a, b) = ([l[0], l[1]], [l[2], l[3]]);

        (a[0] - mid[0]).abs() < 0.01 && (b[0] - mid[0]).abs() < 0.01 && mid[1] >= a[1].min(b[1]) - 0.01 && mid[1] <= a[1].max(b[1]) + 0.01
    });
    eprintln!("Abzweig bei {mid:?} hängt noch an einer Leitung: {carried}");
    assert!(carried || plan.hint.contains("Abzweig"), "der Abzweig bei {mid:?} ist nach dem Einbinden abgeschnitten, die Vorschau sagt nichts ({:?})", plan.hint);
}

/// Placed, R pressed, click at the same spot
#[test]
fn rotate_then_click_same_spot() {
    let (mut w, _p) = open("p3");
    start_place(&mut w, "schliesser");
    let n0 = symb_count(&w);
    w.input(ev("move", FAR[0], FAR[1]));
    w.input(ev("down", FAR[0], FAR[1]));
    w.input(ev("up", FAR[0], FAR[1]));
    assert!(exec(&mut w, "tool.place.rotate").ok);
    w.input(ev("move", FAR[0], FAR[1]));
    let out = w.input(ev("down", FAR[0], FAR[1]));
    eprintln!("P3 Meldung {:?} committed {:?}", out.message, out.committed);
    assert_eq!(symb_count(&w) - n0, 2, "gedrehtes zweites Gerät an derselben Stelle wird still nicht gesetzt");
}

/// Binding with a branch between the pins: the wire stays whole, the device sits on it
#[test]
fn keep_bridges_device() {
    let (mut w, _p) = open("p10");
    start_place(&mut w, "schliesser");
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.unwrap();
    let ps: Vec<P> = plan.pins.iter().map(|p| p.p).collect();
    let (lo, hi) = if ps[0][1] < ps[1][1] { (ps[0], ps[1]) } else { (ps[1], ps[0]) };
    exec(&mut w, "tool.select");
    let x = lo[0];
    put_line(&mut w, [x, lo[1] - 60.0], [x, hi[1] + 60.0]);
    let mid = [x, ((lo[1] + hi[1]) / 2.0 / 10.0).round() * 10.0 + 4.0];
    exec(&mut w, "tool.line");
    w.input(ev("down", mid[0], mid[1]));
    w.input(ev("move", mid[0] + 100.0, mid[1]));
    w.input(ev("down", mid[0] + 100.0, mid[1]));
    w.input(ev("cancel", 0.0, 0.0));
    start_place(&mut w, "schliesser");
    // slightly beside: does the magnet pull the device onto the wire?
    let mv = w.input(ev("move", FAR[0] + 4.0, FAR[1]));
    let plan = mv.place_plan.unwrap();
    eprintln!("P10 Plan at {:?} magnet {} hint {:?} pins {:?}", plan.at, plan.magnet, plan.hint, plan.pins.iter().map(|p| (p.p, p.connected)).collect::<Vec<_>>());
    w.input(ev("down", FAR[0] + 4.0, FAR[1]));
    let pins = pins_in(&w, &w.sel());
    let ls = lines(&w);
    for p in &pins {
        eprintln!("P10 Anschluss {p:?} auf Leitung: {}", ls.iter().any(|(_, l)| on_seg(*p, l)));
    }
    exec(&mut w, "tool.select");
    let hv = w.input(ev("move", plan.at[0] + 1.0, plan.at[1] + 1.0));
    eprintln!("P10 Hover-Text {:?}", hv.hover_text);
    // not bound (else the device would lie short-circuited on the uncut wire); the preview says so
    assert!(plan.hint.contains("nicht setzbar"), "{}", plan.hint);
    assert!(pins.iter().all(|p| !ls.iter().any(|(_, l)| on_seg(*p, l))), "kein Anschluss liegt auf der Leitung: {pins:?}");
}

/// Terminal tool on a wire: the terminal (one pin in the middle, white filled circle) sits on the wire and is connected
/// to it; it is drawn above the wire, also when the wire comes later (the fill covers it).
#[test]
fn terminal_tool_sits_in_the_wire_and_covers_it() {
    let (mut w, _p) = open("termbind");
    let r = exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    let x = FAR[0];
    let wire = put_line(&mut w, [x, FAR[1] - 200.0], [x, FAR[1] + 200.0]);
    let out = w.input(ev("down", x + 1.0, FAR[1] + 3.0));
    assert!(out.committed.is_some(), "{}", out.message);
    let sel = w.sel();
    let pins = pins_in(&w, &sel);
    assert!(!pins.is_empty());
    for p in &pins {
        assert!((p[0] - x).abs() < 0.01, "Anschluss {p:?} auf der Leitung");
    }
    // a wire drawn through the terminal only afterwards still lies below it in the drawing order
    let later = put_line(&mut w, [x - 100.0, pins[0][1]], [x + 100.0, pins[0][1]]);
    let items = w.doc.page_items(PAGE);
    let pos = |o: usize| items.iter().position(|it| it.obj == Some(id(&w, o))).unwrap();
    let term = *sel.iter().find(|i| items.iter().any(|it| it.obj == Some(id(&w, **i)))).unwrap();
    assert!(pos(wire) < pos(term) && pos(later) < pos(term), "Leitungen unter der Klemme");
}

#[test]
fn place_tool_sets_a_device_with_a_tag_and_undo_removes_it() {
    let (mut w, _p) = open("place");
    let n0 = count(&w);
    start_place(&mut w, "schütz");
    assert_eq!(w.tool(), Tool::Place);
    let mv = w.input(ev("move", 130.0, 90.0));
    assert!(mv.snap.is_some());
    let out = w.input(ev("down", 130.0, 90.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w) > n0, "device missing");
    assert!(!w.view.selection().is_empty(), "the placed device is selected");
    assert_eq!(w.flags().sel_units, 1, "a device with all its parts counts once");
    let info = inspect(&w);
    let dev = info.device.expect("device with a tag");
    assert!(!dev.tag.is_empty());
    // the tool stays active: second symbol
    w.input(ev("down", 220.0, 90.0));
    assert!(count(&w) > n0 + 2);
    // Esc ends the tool
    w.input(ev("cancel", 0.0, 0.0));
    assert_eq!(w.tool(), Tool::Select);
    assert!(exec(&mut w, "edit.undo").ok);
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), n0);
}

#[test]
fn device_tag_can_be_changed_with_undo() {
    let (mut w, _p) = open("tag");
    start_place(&mut w, "schütz");
    w.input(ev("down", 130.0, 90.0));
    w.input(ev("cancel", 0.0, 0.0));
    let r = exec_arg(&mut w, "dev.tag", Some("K77"));
    assert!(r.ok, "{}", r.message);
    assert!(inspect(&w).device.unwrap().tag.contains("K77"));
    assert!(exec(&mut w, "edit.undo").ok);
    // after undo the selection is empty
    assert!(inspect(&w).device.is_none());
    assert!(!exec_arg(&mut w, "dev.tag", Some("")).ok);
    assert!(!exec_arg(&mut w, "tool.place", Some("NOPE")).ok);
}

#[test]
fn terminal_tool_sets_a_terminal_on_a_wire_with_undo() {
    let (mut w, _p) = open("terminal");
    let r = exec(&mut w, "tool.terminal");
    assert!(r.ok, "{}", r.message);
    assert!(r.ghost.is_some());
    // click into empty space: a hint, nothing changed
    let n0 = count(&w);
    w.input(ev("down", 1.0, 1.0));
    assert_eq!(count(&w), n0);
    // a long vertical wire on the free area: a terminal fits on it
    let x = FAR[0];
    put_line(&mut w, [x, FAR[1] - 200.0], [x, FAR[1] + 200.0]);
    let before = count(&w);
    let out = w.input(ev("down", x + 1.0, FAR[1] + 3.0));
    assert!(out.committed.is_some(), "{}", out.message);
    assert!(count(&w) > before, "terminal missing on the sheet");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), before, "undo takes the terminal away");
}

/// A device placed turned and inserted into a wire survives saving and opening unchanged (connections, split wire), and
/// the file reports no error when opened.
#[test]
fn a_rotated_device_bound_into_a_wire_survives_save_and_reopen() {
    let (mut w, p) = open("placeroundtrip");
    let orig = p.path().to_path_buf();
    start_place(&mut w, "schliesser");
    assert!(exec(&mut w, "tool.place.rotate").ok);
    // lay the wire so that the turned device inserts: read the axis from the connections of the plan
    let probe = w.input(ev("move", FAR[0], FAR[1]));
    let plan = probe.place_plan.expect("plan");
    let (p0, p1) = (plan.pins[0].p, plan.pins[1].p);
    let (a, b) = if (p0[0] - p1[0]).abs() < 1e-6 { ([p0[0], p0[1].min(p1[1]) - 50.0], [p0[0], p0[1].max(p1[1]) + 50.0]) } else { ([p0[0].min(p1[0]) - 50.0, p0[1]], [p0[0].max(p1[0]) + 50.0, p0[1]]) };
    put_line(&mut w, a, b);
    let model = |w: &Workspace| w.doc.model(PAGE).unwrap();
    let known: Vec<_> = model(&w).devices.iter().map(|d| d.id).collect();
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.expect("plan");
    assert!(plan.bind, "{plan:?}");
    assert!(w.input(ev("down", FAR[0], FAR[1])).committed.is_some());
    w.input(ev("cancel", 0.0, 0.0));
    let new_pins: usize = model(&w).devices.iter().filter(|d| !known.contains(&d.id)).map(|d| d.pins.len()).sum();
    assert_eq!(new_pins, plan.pins.len());
    // pins of all devices and ends of all wires, rounded and sorted: comparable across the reopened file
    let round = |p: P| [(p[0] * 100.0).round() as i64, (p[1] * 100.0).round() as i64];
    let shape = |w: &Workspace| {
        let m = model(w);
        let mut pins: Vec<[i64; 2]> = m.devices.iter().flat_map(|d| d.pins.iter().map(|p| round(p.at))).collect();
        let mut wires: Vec<[i64; 4]> = m.wires.iter().map(|l| [round(l.a), round(l.b)]).map(|[a, b]| if a <= b { [a[0], a[1], b[0], b[1]] } else { [b[0], b[1], a[0], a[1]] }).collect();
        pins.sort();
        wires.sort();
        (pins, wires)
    };
    let target = orig.parent().unwrap().join("Kopie_placeroundtrip.ewf");
    let r = exec_arg(&mut w, "file.saveas", Some(target.to_str().unwrap()));
    assert!(r.ok, "{}", r.message);
    let mut w2 = Workspace::open_ewf(&target); // needs the EWF session: the objects of the sheet file are counted
    assert!(w2.info().error.is_none(), "{:?}", w2.info().error);
    w2.doc.session.as_mut().unwrap().ensure_loaded(PAGE).unwrap();
    assert_eq!(count(&w2), count(&w), "same number of objects after opening");
    assert_eq!(shape(&w2), shape(&w), "pins of the turned device and the split wire stay");
}
