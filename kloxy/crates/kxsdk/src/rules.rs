//! Rules in one place.
//!
//! After every step [`check`] tests the new state against the rules, whether the step came from the mouse, the menu or
//! an AI tool. If the step breaks a rule, the caller rolls it back as a whole and shows the domain message
//! ([`Refusal::text`]); mouse and AI get the same one. Tools do not check a rule again themselves: a new rule goes here.
//!
//! The rules compare the state before ([`Before`]) with the current one, by the stable ids of the elements
//! (`kxmodel::op::diff`).

pub mod wiring;

use kxewf::session::{Before, Session};
use kxmodel::edit::{History, Schematic};
use kxmodel::op::{self, Act, Elem};
use kxmodel::{ElementId, Placement, PlacementId, Sheet};

/// A rule of the schematic.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    /// Locked by the user (`mod.lock`): stays where and as it is. Device texts the program keeps up (tag, terminal
    /// numbers, type) may change; position, shape and free texts may not.
    Locked,
    /// Outside the page: the sheet is the page, there is no room beside it.
    /// What an old file already has beside the sheet stays as long as it does not move.
    OffSheet,
    /// A wire on top of a wire of another net along a stretch: one sees a single line, but whether they connect cannot
    /// be seen; either they stay apart though they look joined, or the overlap joins two nets. A fold within one net
    /// is allowed, and so are overlaps an old file already has.
    Overlap,
    /// Moving, turning or mirroring a device joins no nets: no pin lands on a foreign pin or wire, no following wire
    /// runs over one. Connecting is done with the wire tool.
    JoinsNets,
}

/// A refused step: which rule, where, and the domain message for user and AI.
#[derive(Clone, Debug, PartialEq)]
pub struct Refusal {
    pub rule: Rule,
    pub page: i64,
    /// the elements concerned (for the AI: their handles)
    pub ids: Vec<ElementId>,
    pub text: String,
}

/// Checks what changed since `before`. `Err` names the first breach.
pub fn check(s: &Session, before: &Before) -> Result<(), Refusal> {
    for page in before.changed_pages(s) {
        let Some(now) = s.model(page) else { continue };
        // the sheet as it was, read once and only when a rule needs it
        let cell = std::cell::OnceCell::new();
        let was = || cell.get_or_init(|| before.model(s, page)).as_deref();
        if let Some(r) = off_sheet(page, &was, &now) {
            return Err(r);
        }
        if let Some(r) = was().and_then(|w| locked_change(page, w, &now)) {
            return Err(r);
        }
        if let Some(r) = overlap(page, &was, &now) {
            return Err(r);
        }
        let strip_tag = |p: PlacementId| s.devices().device_of(p).map(|x| s.device_tag(x.id, page));
        if let Some(r) = was().and_then(|w| joins_nets(page, w, &now, &strip_tag)) {
            return Err(r);
        }
    }
    Ok(())
}

/// [`check`] for any store: what changed since `mark`, sheet by sheet. `strip_tag` names the device a placement without
/// a tag of its own belongs to (see [`check_sheet`]).
pub fn check_since<S: History + Schematic>(s: &mut S, mark: &S::Mark, strip_tag: &dyn Fn(&S, PlacementId) -> Option<String>) -> Result<(), Refusal> {
    for page in s.changed_pages(mark) {
        let Some(id) = s.open_sheet(page) else { continue };
        let Some(now) = s.sheet(id) else { continue };
        let was = s.model_at(mark, page);
        check_sheet(page, was.as_deref(), &now, &|p| strip_tag(s, p))?;
    }
    Ok(())
}

/// The rules one sheet keeps from `was` (the sheet before the step, `None` when it is new) to `now`: nothing locked
/// changes, nothing beside the page, no wire on top of another, no joined nets. `strip_tag` names the device a placement without
/// a tag of its own belongs to (a terminal of a strip).
pub fn check_sheet(page: i64, was: Option<&Sheet>, now: &Sheet, strip_tag: &dyn Fn(PlacementId) -> Option<String>) -> Result<(), Refusal> {
    let was_fn = || was;
    if let Some(r) = off_sheet(page, &was_fn, now) {
        return Err(r);
    }
    if let Some(r) = was.and_then(|w| locked_change(page, w, now)) {
        return Err(r);
    }
    if let Some(r) = overlap(page, &was_fn, now) {
        return Err(r);
    }
    match was.and_then(|w| joins_nets(page, w, now, strip_tag)) {
        Some(r) => Err(r),
        None => Ok(()),
    }
}

/// The first element the step put beside the page (new, moved or grown).
fn off_sheet<'a>(page: i64, was: &dyn Fn() -> Option<&'a Sheet>, now: &Sheet) -> Option<Refusal> {
    let p = now.header.paper;
    let out = now.outside(now.header.page_area()?);
    if out.is_empty() {
        return None;
    }
    // read the state before only if something lies beside: there exactly like this before means not from this step
    let was = was();
    let id = out.into_iter().find(|id| !was.is_some_and(|w| w.extent(*id).is_some() && w.extent(*id) == now.extent(*id)))?;
    let elem = op::elem_of(now, id);
    let r1 = |v: f64| (v * 10.0).round() / 10.0;
    Some(Refusal {
        rule: Rule::OffSheet,
        page,
        ids: vec![id],
        text: format!("{elem} läge ausserhalb des Blatts. Das Blatt ist die Seite (x {}..{}, y {}..{}), daneben gibt es keinen Platz.", r1(p[0]), r1(p[0] + p[2]), r1(p[1]), r1(p[1] + p[3])),
    })
}

/// Two wires of different nets the step laid on top of each other: the first pair that overlaps now but did not before,
/// and either is not connected now or belonged to two nets before (the step joined them along the overlap).
fn overlap<'a>(page: i64, was: &dyn Fn() -> Option<&'a Sheet>, now: &Sheet) -> Option<Refusal> {
    let pairs: Vec<(usize, usize)> = (0..now.wires.len()).flat_map(|i| (i + 1..now.wires.len()).map(move |j| (i, j))).filter(|&(i, j)| now.wires[i].overlap(&now.wires[j]) >= 0.01).collect();
    if pairs.is_empty() {
        return None;
    }
    // read the state before only if something overlaps
    let was = was();
    let old = |id: ElementId| was.and_then(|w| w.wires.iter().find(|x| x.id == id));
    let net_was = |id: ElementId| was.and_then(|w| w.net_of(id));
    let foreign = |x: ElementId, y: ElementId| now.net_of(x) != now.net_of(y) || matches!((old(x), old(y)), (Some(_), Some(_)) if net_was(x) != net_was(y));
    // a fold within one net (a following wire doubling back on its own conductor) only looks untidy: no rule
    let (i, j) = pairs.into_iter().find(|&(i, j)| {
        let (x, y) = (now.wires[i].id, now.wires[j].id);
        foreign(x, y) && !matches!((old(x), old(y)), (Some(a), Some(b)) if a.overlap(b) >= 0.01)
    })?;
    // name first the wire the step laid (new or moved), then the one it now lies on
    let laid = |w: &kxmodel::Wire| old(w.id).is_none_or(|o| !(kxmodel::same(o.a, w.a) && kxmodel::same(o.b, w.b)));
    let (a, b) = if laid(&now.wires[i]) { (&now.wires[i], &now.wires[j]) } else { (&now.wires[j], &now.wires[i]) };
    let (ea, eb) = (op::elem_of(now, a.id), op::elem_of(now, b.id));
    Some(Refusal {
        rule: Rule::Overlap,
        page,
        ids: vec![a.id, b.id],
        text: format!("{ea} läge auf {eb}, die zu einem anderen Netz gehört. Zwei Leitungen übereinander sieht man als eine, und ob sie verbunden sind, ist nicht zu erkennen."),
    })
}

/// Nets the step joined while it moved, turned or mirrored a device: a pin landed on a foreign pin or wire, or a
/// following wire ran over one. Drawing a wire or placing a symbol on one connects on purpose and stays allowed.
fn joins_nets(page: i64, was: &Sheet, now: &Sheet, strip_tag: &dyn Fn(PlacementId) -> Option<String>) -> Option<Refusal> {
    let pins_moved =
        now.devices.iter().any(|d| was.devices.iter().find(|o| o.id == d.id).is_some_and(|o| o.pins.len() == d.pins.len() && o.pins.iter().zip(&d.pins).any(|(a, b)| !kxmodel::same(a.at, b.at))));
    if !pins_moved {
        return None;
    }
    let (a, b) = kxmodel::joined_pins(was, now).into_iter().next()?;
    let name = |id: ElementId| {
        now.devices
            .iter()
            .find_map(|d| {
                let p = d.pins.iter().find(|p| p.id == id)?;
                // a terminal of a strip has no tag of its own: the device it belongs to has
                let tag = Some(d.tag()).filter(|t| !t.is_empty()).or_else(|| strip_tag(d.placement?)).unwrap_or_default();
                Some(if tag.is_empty() { format!("Anschluss {}", p.name.trim()) } else { format!("{tag}:{}", p.name.trim()) })
            })
            .unwrap_or_else(|| "ein Anschluss".into())
    };
    Some(Refusal {
        rule: Rule::JoinsNets,
        page,
        ids: vec![a, b],
        text: format!("Das Verschieben verbände {} mit {}, die in verschiedenen Netzen sind. Verbinden geht mit dem Leitungswerkzeug.", name(a), name(b)),
    })
}

/// The first change to an element `was` has locked (`Sheet::user_locked`) from `was` to `now`.
fn locked_change(page: i64, was: &Sheet, now: &Sheet) -> Option<Refusal> {
    if was.user_locked.is_empty() {
        return None;
    }
    for o in op::diff(was, now).into_iter().filter(|o| was.user_locked.contains(&o.id)) {
        let verb = match (&o.elem, &o.act) {
            (_, Act::Add | Act::Reorder) => continue,
            (_, Act::Remove) => "gelöscht",
            (_, Act::Move { .. }) => "verschoben",
            // the program keeps tags and numbers up (numbering, renaming)
            (Elem::Device { .. }, Act::SetText { .. }) => continue,
            (Elem::Device { .. }, Act::Change) if !device_reshaped(was, now, o.id) => continue,
            (Elem::Text { .. }, Act::SetText { .. }) => "umgeschrieben",
            (Elem::Form, _) => continue,
            (_, Act::SetText { .. } | Act::Change) => "verändert",
        };
        // the element as it stands (not where it would go)
        let elem = op::elem_of(was, o.id);
        return Some(Refusal { rule: Rule::Locked, page, ids: vec![o.id], text: format!("{elem} ist gesperrt und würde {verb}. Erst entsperren.") });
    }
    None
}

/// Did the position or shape of device `id` change (symbol, insertion point, frame, position of the connections)?
fn device_reshaped(was: &Sheet, now: &Sheet, id: ElementId) -> bool {
    let shape = |d: &Placement| (d.symbol_name.clone(), d.at, d.frame, d.pins.iter().map(|p| (p.id, p.at)).collect::<Vec<_>>());
    match (was.devices.iter().find(|d| d.id == id), now.devices.iter().find(|d| d.id == id)) {
        (Some(a), Some(b)) => shape(a) != shape(b),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Sample project Mehrzweckhalle Nord (changed in memory only, never saved).
    fn demo() -> Session {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../marketing/demo-aufnahmen/projekt/stand-3/Mehrzweckhalle_Nord.ewf");
        Session::open(&p).expect("Beispielprojekt Mehrzweckhalle Nord")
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
}
