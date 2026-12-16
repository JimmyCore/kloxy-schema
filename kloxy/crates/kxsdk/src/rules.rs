//! Rules in one place.
//!
//! After every step [`check`] tests the new state against the rules, whether the step came from the mouse, the menu or
//! an AI tool. If the step breaks a rule, the caller rolls it back as a whole and shows the domain message
//! ([`Refusal::text`]); mouse and AI get the same one. Tools do not check a rule again themselves: a new rule goes here.
//!
//! The rules compare the state before ([`Before`]) with the current one, by the stable ids of the elements
//! (`kxmodel::op::diff`).

pub mod wiring;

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
