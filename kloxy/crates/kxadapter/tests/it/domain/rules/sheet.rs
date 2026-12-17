//! The rules checked after every step (lock, off the sheet, joined nets, wires on top of each other) on the sheets of
//! an EWF session.

use kxewf::session::{Before, Session};
use kxmodel::{ElementId, Placement};
use kxsdk::api::rules::{check_sheet, Refusal, Rule};

/// The rules for what changed in the EWF session since `before`, sheet by sheet.
fn check(s: &Session, before: &Before) -> Result<(), Refusal> {
    for page in before.changed_pages(s) {
        let Some(now) = s.model(page) else { continue };
        let was = before.model(s, page);
        check_sheet(page, was.as_deref(), &now, &|p| s.devices().device_of(p).map(|x| s.device_tag(x.id, page)))?;
    }
    Ok(())
}

/// Sample project Mehrzweckhalle Nord (changed in memory only, never saved).
fn demo() -> Session {
    Session::open(&kxtest::mehrzweckhalle()).expect("Beispielprojekt Mehrzweckhalle Nord")
}

/// A device with a tag and a wire not attached to it, on sheet `page`.
fn device_and_wire(s: &mut Session, page: i64) -> (Placement, ElementId) {
    s.ensure_loaded(page).unwrap();
    let m = s.model(page).unwrap();
    let dev = m.devices.iter().find(|d| !d.tag().is_empty() && !d.pins.is_empty()).expect("ein Gerät").clone();
    let wire = m.wires.iter().find(|w| !dev.pins.iter().any(|p| kxmodel::same(p.at, w.a) || kxmodel::same(p.at, w.b))).expect("eine Leitung").id;
    (dev, wire)
}

#[test]
fn a_locked_element_stays_where_and_how_it_is() {
    let mut s = demo();
    let page = 102;
    let (dev, wire) = device_and_wire(&mut s, page);
    s.set_user_lock(page, &[dev.id, wire], true);

    // nothing changed, or only other things: fine
    let before = s.before();
    assert_eq!(check(&s, &before), Ok(()));
    s.add_point(page, [33.0, 44.0]);
    assert_eq!(check(&s, &before), Ok(()), "Neues neben Gesperrtem");

    // move, delete: refused, with the element in the message
    let before = s.before();
    s.move_objects(page, &dev.members, 20.0, 0.0);
    let r = check(&s, &before).unwrap_err();
    assert_eq!((r.rule, r.page, r.ids.clone()), (Rule::Locked, page, vec![dev.id]));
    assert!(r.text.starts_with(&format!("Gerät {}", dev.tag())) && r.text.contains("würde verschoben"), "{}", r.text);
    before.restore_pages(&mut s);
    assert_eq!(check(&s, &before), Ok(()), "zurückgesetzt ist nichts mehr geändert");
    s.delete_objects(page, &[wire]);
    let r = check(&s, &before).unwrap_err();
    assert!(r.text.starts_with("Leitung") && r.text.ends_with("würde gelöscht. Erst entsperren."), "{}", r.text);
    before.restore_pages(&mut s);

    // the program keeps the tag: allowed
    let tag = dev.text(&kxmodel::Field::Tag).expect("Kennzeichen").id;
    s.set_object_text(page, tag, "-Q99");
    assert_eq!(check(&s, &before), Ok(()));
}

/// The sheet is the page: the rule refuses new or moved things beside the page, old things there stay.
#[test]
fn nothing_goes_beside_the_sheet() {
    let mut s = demo();
    let page = 102;
    let (dev, _) = device_and_wire(&mut s, page);
    let p = s.model(page).unwrap().header.paper;
    let (right, top) = (p[0] + p[2], p[1] + p[3]);

    // on the page: fine, also at the edge
    let before = s.before();
    s.add_point(page, [right - 1.0, top - 1.0]);
    assert_eq!(check(&s, &before), Ok(()));

    // a point beside the page: refused, with the page's bounds in the message
    let before = s.before();
    let off = s.add_point(page, [right + 30.0, p[1] + 50.0]).expect("Punkt");
    let r = check(&s, &before).unwrap_err();
    assert_eq!((r.rule, r.page, r.ids.clone()), (Rule::OffSheet, page, vec![off]));
    assert!(r.text.contains("ausserhalb des Blatts") && r.text.contains(&format!("x {}..", p[0])), "{}", r.text);

    // a device pushed over the edge: refused, the device is named
    before.restore_pages(&mut s);
    let before = s.before();
    s.move_objects(page, &dev.members, right, 0.0);
    let r = check(&s, &before).unwrap_err();
    assert_eq!((r.rule, r.ids.clone()), (Rule::OffSheet, vec![dev.id]));
    assert!(r.text.starts_with(&format!("Gerät {}", dev.tag())), "{}", r.text);
    before.restore_pages(&mut s);

    // what an old file already has beside the sheet does not stop other steps, but does not move further away
    let old = s.add_point(page, [right + 30.0, p[1] + 50.0]).expect("Punkt");
    let before = s.before();
    s.add_point(page, [p[0] + 40.0, p[1] + 40.0]);
    assert_eq!(check(&s, &before), Ok(()), "Altes neben dem Blatt bleibt");
    let before = s.before();
    s.move_objects(page, &[old], 10.0, 0.0);
    assert_eq!(check(&s, &before).map_err(|r| r.ids), Err(vec![old]));
}

/// Moving a device so that a pin lands on a neighbour's pin joins two nets: refused, naming both pins. Drawing a wire
/// between two nets connects on purpose and stays allowed.
#[test]
fn moving_a_device_joins_no_nets() {
    let mut s = demo();
    let page = 101;
    s.ensure_loaded(page).unwrap();
    let m = s.model(page).unwrap();
    let x1 = m.devices.iter().find(|d| d.tag() == "-101X1").expect("terminal -101X1").clone();
    let l1 = x1.pins.iter().find(|p| p.name.trim() == "L1").expect("pin L1").clone();
    let l2 = m.devices.iter().flat_map(|d| d.pins.iter()).find(|p| p.name.trim() == "L2" && kxmodel::same(p.at, [l1.at[0] + 20.0, l1.at[1]])).expect("the L2 terminal beside").clone();
    assert_ne!(m.net_of(l1.id), m.net_of(l2.id));

    // pushed onto its neighbour: L1 on L2
    let before = s.before();
    s.move_objects(page, &x1.members, 20.0, 0.0);
    let r = check(&s, &before).unwrap_err();
    assert_eq!((r.rule, r.page), (Rule::JoinsNets, page));
    assert!(r.ids.contains(&l1.id) && r.ids.contains(&l2.id), "{r:?}");
    assert!(r.text.contains("-101X1:L1") && r.text.contains("L2") && r.text.ends_with("Verbinden geht mit dem Leitungswerkzeug."), "{}", r.text);
    // the model rules alone, as a store without the EWF session checks them, refuse the same
    let now = s.model(page).unwrap();
    let tag = |p: kxmodel::PlacementId| s.devices().device_of(p).map(|x| s.device_tag(x.id, page));
    assert_eq!(check_sheet(page, Some(&m), &now, &tag), Err(r));
    assert_eq!(check_sheet(page, Some(&m), &m, &tag), Ok(()), "nothing changed");
    before.restore_pages(&mut s);

    // moved where nothing foreign is: fine
    let before = s.before();
    s.move_objects(page, &x1.members, 0.0, 30.0);
    assert_eq!(check(&s, &before).map_err(|r| r.rule), Ok(()));
    before.restore_pages(&mut s);

    // a wire drawn between the two nets connects on purpose
    let before = s.before();
    let st = kxewf::session::default_line_style();
    s.add_line(page, l1.at, [l1.at[0], l1.at[1] + 10.0], &st);
    s.add_line(page, [l1.at[0], l1.at[1] + 10.0], [l2.at[0], l2.at[1] + 10.0], &st);
    s.add_line(page, [l2.at[0], l2.at[1] + 10.0], l2.at, &st);
    assert_eq!(s.model(page).unwrap().net_of(l1.id), s.model(page).unwrap().net_of(l2.id), "the wire joins them");
    assert_eq!(check(&s, &before).map_err(|r| r.rule), Ok(()));
}

/// Wires must not lie on top of each other: a new or moved piece along another one is refused; touching, a T and
/// a crossing are fine, and overlaps an old file already has stay.
#[test]
fn no_wire_on_top_of_another() {
    let mut s = demo();
    let page = 102;
    s.ensure_loaded(page).unwrap();
    let st = kxewf::session::default_line_style();
    // a strip near the top of the page, off the grid, so no wire of the sample lies there
    let p = s.model(page).unwrap().header.paper;
    let (x, y) = (p[0] + 100.0, p[1] + p[3] - 7.3);
    let rail = s.add_line(page, [x, y], [x + 200.0, y], &st).expect("rail");

    // end to end, a T, a crossing: fine; so is a fold within the rail's own net (starts at its end)
    let before = s.before();
    s.add_line(page, [x + 200.0, y], [x + 250.0, y], &st);
    s.add_line(page, [x + 100.0, y], [x + 100.0, y - 3.0], &st);
    s.add_line(page, [x + 50.0, y + 2.0], [x + 50.0, y - 2.0], &st);
    assert_eq!(check(&s, &before), Ok(()));
    s.add_line(page, [x, y], [x + 30.0, y], &st);
    assert_eq!(check(&s, &before), Ok(()), "fold within one net");
    before.restore_pages(&mut s);

    // a new piece along the rail: refused, naming the new piece first, then the rail
    let before = s.before();
    let new = s.add_line(page, [x + 120.0, y], [x + 170.0, y], &st).expect("piece");
    let r = check(&s, &before).unwrap_err();
    assert_eq!((r.rule, r.page, r.ids.clone()), (Rule::Overlap, page, vec![new, rail]));
    assert!(r.text.starts_with("Leitung ") && r.text.contains(" läge auf Leitung "), "{}", r.text);
    before.restore_pages(&mut s);

    // a wire moved onto the rail: refused, naming the moved one first
    let stub = s.add_line(page, [x + 120.0, y - 5.0], [x + 170.0, y - 5.0], &st).expect("stub");
    let before = s.before();
    s.move_objects(page, &[stub], 0.0, 5.0);
    assert_eq!(check(&s, &before).map_err(|r| (r.rule, r.ids)), Err((Rule::Overlap, vec![stub, rail])));

    // an old overlap stays: other steps go on, and so does moving the pair together
    let before = s.before();
    s.add_point(page, [x + 300.0, y - 20.0]);
    assert_eq!(check(&s, &before), Ok(()));
    let before = s.before();
    s.move_objects(page, &[stub, rail], 0.0, -2.0);
    assert_eq!(check(&s, &before), Ok(()));
}
