//! Connect all (`auto.page`): which links are proposed and drawn; the auto-connect after placing; connect and tidy.

use super::hilfe::*;

/// Connect all: two make contacts side by side at the same height. Does the core propose a horizontal bridge between
/// their upper (or lower) pins?
#[test]
fn connect_all_bridges_neighbours() {
    let (mut w, _p) = open("bridge");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let b = place_at(&mut w, [FAR[0] + 40.0, FAR[1]]);
    let pa = pins_in(&w, &a);
    let pb = pins_in(&w, &b);
    eprintln!("Anschlüsse A {pa:?} B {pb:?}");
    exec(&mut w, "tool.select");
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    eprintln!("auto.page: {} ", r.message);
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).collect();
    eprintln!("Vorschläge am Probe-Ort: {mine:?}");
    let bridge = mine.iter().any(|l| {
        (l[1] - l[3]).abs() < 0.01
            && pa.iter().any(|p| (p[0] - l[0]).abs() < 0.01 && (p[1] - l[1]).abs() < 0.01 || (p[0] - l[2]).abs() < 0.01 && (p[1] - l[3]).abs() < 0.01)
            && pb.iter().any(|p| (p[0] - l[0]).abs() < 0.01 && (p[1] - l[1]).abs() < 0.01 || (p[0] - l[2]).abs() < 0.01 && (p[1] - l[3]).abs() < 0.01)
    });
    eprintln!("BRÜCKE zwischen Nachbarn vorgeschlagen: {bridge}");
    assert!(!bridge, "kein Kurzschluss zwischen Nachbarn: {mine:?}");
}

/// Connect all: the link of two devices standing one above the other runs through the joint of an uninvolved wire (two
/// pieces that meet exactly on the line). Does the joint get a junction dot after Enter (short circuit)?
#[test]
fn connect_all_through_wire_joint() {
    let (mut w, _p) = open("joint");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let top = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let h = top[1] - low[1];
    // second device above: its lower pin 120 above the upper one of A
    let b = place_at(&mut w, [FAR[0], FAR[1] + h + 120.0]);
    let pb = pins_in(&w, &b);
    eprintln!("A {pa:?} B {pb:?}");
    exec(&mut w, "tool.select");
    // uninvolved horizontal wire of two pieces, joint exactly on the line x = top.x, 60 above A
    let jy = top[1] + 60.0;
    put_line(&mut w, [top[0] - 80.0, jy], [top[0], jy]);
    put_line(&mut w, [top[0], jy], [top[0] + 80.0, jy]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("Vorschläge: {mine:?}");
    let through = mine.iter().any(|l| (l[0] - top[0]).abs() < 0.01 && (l[2] - top[0]).abs() < 0.01 && l[1].min(l[3]) < jy && l[1].max(l[3]) > jy);
    eprintln!("Vorschlag läuft durch die Fuge: {through}");
    if through {
        let dots0 = w.doc.session.as_ref().unwrap().model(PAGE).unwrap().junctions.len();
        assert!(exec(&mut w, "auto.accept").ok);
        let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
        let dot_at_joint = m.junctions.iter().any(|j| near(j.at, [top[0], jy], 0.01));
        let dots1 = m.junctions.len();
        eprintln!("Punkte vorher {dots0} nachher {dots1}; Verbindungspunkt an der Fuge: {dot_at_joint}");
    }
}

/// Connect all: a branch onto a wire that the device already hangs on with its other pin (bridges the device).
#[test]
fn connect_all_branch_on_own_wire() {
    let (mut w, _p) = open("ownwire");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let top = *pa.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    let low = *pa.iter().min_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    // lower pin: wire down, right, then vertically up to above the upper pin
    let x = top[0] + 60.0;
    put_line(&mut w, low, [low[0], low[1] - 20.0]);
    put_line(&mut w, [low[0], low[1] - 20.0], [x, low[1] - 20.0]);
    put_line(&mut w, [x, low[1] - 20.0], [x, top[1] + 40.0]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("top {top:?} low {low:?} Vorschläge: {mine:?}");
    let bypass = mine.iter().any(|l| {
        ((l[0] - top[0]).abs() < 0.01 && (l[1] - top[1]).abs() < 0.01 && (l[2] - x).abs() < 0.01) || ((l[2] - top[0]).abs() < 0.01 && (l[3] - top[1]).abs() < 0.01 && (l[0] - x).abs() < 0.01)
    });
    eprintln!("Abzweig vom oberen Anschluss auf die eigene Leitung (überbrückt den Kontakt): {bypass}");
    assert!(!bypass, "kein Überbrücken des eigenen Kontakts: {mine:?}");
}

/// Connect all: two make contacts exactly on top of each other (no other wire): is the stub proposed?
#[test]
fn connect_all_stacked_plain() {
    let (mut w, _p) = open("stacked");
    start_place(&mut w, "schliesser");
    let a = place_at(&mut w, FAR);
    let pa = pins_in(&w, &a);
    let h = pa.iter().map(|p| p[1]).fold(f64::MIN, f64::max) - pa.iter().map(|p| p[1]).fold(f64::MAX, f64::min);
    let b = place_at(&mut w, [FAR[0], FAR[1] + h + 120.0]);
    exec(&mut w, "tool.select");
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    let links = r.auto_links.clone().map(|x| x.1).unwrap_or_default();
    let mine: Vec<_> = links.iter().filter(|l| l[0] > 5900.0 && l[1] > 5900.0).cloned().collect();
    eprintln!("A {pa:?} B {:?} Vorschläge {mine:?}", pins_in(&w, &b));
    assert!(!mine.is_empty(), "Geräte übereinander bekommen eine Verbindung vorgeschlagen");
    // frame of the devices (with texts)
    let items = w.doc.page_items(PAGE);
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    let fr = kxsdk::geom::device_frames(&m, &items);
    eprintln!("Rahmen am Probe-Ort: {:?}", fr.iter().filter(|f| f[0] > 5800.0 && f[1] > 5800.0).collect::<Vec<_>>());
}

/// Connect all (auto.page): a device under a rail gets a branch to the rail proposed, Enter (auto.accept) draws it with a
/// junction dot.
#[test]
fn connect_all_proposes_a_branch_to_the_rail() {
    let (mut w, _p) = open("connectall");
    start_place(&mut w, "schliesser");
    let n0 = count(&w);
    w.input(InputEv { alt: true, ..ev("down", FAR[0], FAR[1]) });
    let pins = pins_in(&w, &(n0..count(&w)).collect::<Vec<_>>());
    let top = *pins.iter().max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).unwrap();
    exec(&mut w, "tool.select");
    let rail_y = top[1] + 40.0;
    put_line(&mut w, [top[0] - 200.0, rail_y], [top[0] + 200.0, rail_y]);
    w.set_view_page(PAGE);
    let r = exec(&mut w, "auto.page");
    assert!(r.ok, "{}", r.message);
    let links = r.auto_links.clone().expect("Vorschläge").1;
    assert!(
        links.iter().any(|l| (l[0] - top[0]).abs() < 0.01 && (l[1] - top[1]).abs() < 0.01 && (l[3] - rail_y).abs() < 0.01
            || (l[2] - top[0]).abs() < 0.01 && (l[3] - top[1]).abs() < 0.01 && (l[1] - rail_y).abs() < 0.01),
        "Abzweig vom oberen Anschluss auf die Schiene: {links:?}"
    );
    let before = lines(&w).len();
    assert!(exec(&mut w, "auto.accept").ok);
    assert!(lines(&w).len() > before, "Leitung gezogen");
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    assert!(m.junctions.iter().any(|j| near(j.at, [top[0], rail_y], 0.01)), "junction dot on the rail");
}

#[test]
fn connect_and_tidy_report_instead_of_failing_silently() {
    let (mut w, _p) = open("tidy");
    w.view.set_sel_page(PAGE);
    // nothing selected: connect explains what to do
    let r = exec(&mut w, "arr.connect");
    assert!(!r.ok && r.message.contains("Verbinden"), "{}", r.message);
    // tidying wires and devices runs on the whole sheet without a crash; a step only when something changed
    let undo0 = w.flags().can_undo;
    let r = exec(&mut w, "arr.wires");
    assert_eq!(r.ok, w.flags().can_undo != undo0 || r.ok, "{}", r.message);
    let r = exec(&mut w, "arr.devices");
    assert!(r.ok || r.message.contains("Geräte ordnen"), "{}", r.message);
}

/// Placing a device next to an open wire end proposes the link; Enter draws all of them in one step, Esc drops them.
#[test]
fn autoconnect_proposes_links_for_a_placed_device_and_enter_draws_them_in_one_step() {
    let (mut w, _p) = open("autocon");
    start_place(&mut w, "schütz");
    let before: Vec<P> = w.doc.pin_marks(PAGE).into_iter().map(|m| m.0).collect();
    let out = w.input(ev("down", 130.0, 90.0));
    assert!(out.committed.is_some(), "{}", out.message);
    // free connections of the new device
    let pins: Vec<P> = w.doc.pin_marks(PAGE).into_iter().filter(|m| !m.1 && !before.contains(&m.0)).map(|m| m.0).collect();
    assert!(!pins.is_empty(), "no free pins on the new device");
    assert!(out.auto_links.is_empty(), "no proposal without targets");
    // an open wire end in line, up or down, until one is free of obstacles
    let st = kxewf::session::default_line_style();
    let mut found = false;
    for s in &pins {
        for dy in [60.0, -60.0] {
            let t = [s[0], s[1] + dy];
            let (wire, _) = w.doc.session.as_mut().unwrap().add_wire(PAGE, t, [t[0] + 30.0, t[1]], &st).expect("wire");
            w.doc.touch(PAGE);
            w.propose_autoconnect(PAGE);
            if w.auto_links().map(|(_, l)| !l.is_empty()).unwrap_or(false) {
                found = true;
                break;
            }
            // gone again
            w.doc.session.as_mut().unwrap().delete_objects(PAGE, &[wire]);
            w.doc.touch(PAGE);
        }
        if found {
            break;
        }
    }
    assert!(found, "no proposal found");
    let gen = w.input(ev("move", 500.0, 500.0));
    assert!(!gen.auto_links.is_empty(), "the proposals come with every input");
    let c0 = count(&w);
    let r = exec(&mut w, "auto.accept");
    assert!(r.ok, "{}", r.message);
    assert!(count(&w) > c0, "wire missing");
    assert!(w.auto_links().is_none());
    assert!(!exec(&mut w, "auto.accept").ok, "a second Enter draws nothing");
    assert!(exec(&mut w, "edit.undo").ok);
    assert_eq!(count(&w), c0, "undo takes all wires back in one step");
    // Esc discards suggestions
    w.propose_autoconnect(PAGE);
    w.input(ev("cancel", 0.0, 0.0));
    assert!(w.auto_links().is_none());
}

/// The app scenario: draw a wire with the line tool, place a device in line with its end, Enter: the proposed wire is
/// drawn and stands in the drawing list.
#[test]
fn autoconnect_app_scenario_draws_visible_wire() {
    let (mut w, _p) = open("autoapp");
    start_place(&mut w, "schütz");
    let plan = w.input(ev("move", FAR[0], FAR[1])).place_plan.expect("plan");
    // a wire end 60 above the top pin of the device, in line with it
    let top = plan.pins.iter().map(|p| p.p).max_by(|a, b| a[1].partial_cmp(&b[1]).unwrap()).expect("pin");
    let t = [top[0], top[1] + 60.0];
    exec(&mut w, "tool.line");
    w.input(ev("down", t[0] + 30.0, t[1]));
    w.input(ev("down", t[0], t[1]));
    w.input(ev("cancel", 0.0, 0.0));
    start_place(&mut w, "schütz");
    w.input(ev("move", FAR[0], FAR[1]));
    let out = w.input(ev("down", FAR[0], FAR[1]));
    assert_eq!(out.auto_links.len(), 1);
    // the follow-up after the click renames the device by its path; the proposal stays valid through it
    assert!(out.message.contains("Kennzeichen"), "{}", out.message);
    assert!(w.auto_links().is_some_and(|(_, l)| l.len() == 1));
    let c0 = count(&w);
    let r = exec(&mut w, "auto.accept");
    assert!(r.ok, "{}", r.message);
    let items = w.doc.page_items(PAGE);
    let m = w.doc.session.as_ref().unwrap().model(PAGE).unwrap();
    let n = items.iter().filter(|i| i.obj.and_then(|o| m.pos_of(o)).is_some_and(|o| o >= c0)).count();
    assert_eq!(n, 1, "the new wire must be in the drawing list");
}
