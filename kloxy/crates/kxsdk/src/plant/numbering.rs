//! Numbering on any store: the terminals of a strip and the cores of a cable, the tags of the devices of a project, and
//! the pairing of the break points. Everything is read from the models of the sheets and written through operations.

use kxmodel::edit::{Edit, EditError, Schematic, SheetEdit};
use kxmodel::placing::split_tag;
use kxmodel::{CableId, Class, DeviceId, Devices, ElementId, PlacementId, Role, SheetId, P};
use std::collections::{BTreeMap, HashMap};

/// What gets numbered one by one: the terminals of a strip or the cores of a cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbered {
    Terminals,
    Cores,
}

impl Numbered {
    /// The class of the symbols that are terminals or cores.
    fn class(self) -> Class {
        match self {
            Numbered::Terminals => Class::Terminal,
            Numbered::Cores => Class::Cable,
        }
    }
}

/// A terminal strip (a device) or a cable, whose connections are numbered one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Strip {
    Terminals(DeviceId),
    Cable(CableId),
}

/// A symbol of a strip or a cable on its sheet.
struct Member {
    sheet: SheetId,
    page: i64,
    placement: PlacementId,
    strip: Strip,
    at: P,
    /// the first connection: its text and its name
    pin: Option<(ElementId, String)>,
}

/// Opens every sheet and gives the symbols of the devices of `what` on all sheets, in the order of their placements.
fn members<S: Schematic + ?Sized>(s: &mut S, what: Numbered) -> Vec<Member> {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    let sheets: Vec<(i64, SheetId)> = numbers.into_iter().filter_map(|n| Some((n, s.open_sheet(n)?))).collect();
    let devs = s.devices();
    let mut out = Vec::new();
    for (page, sheet) in sheets {
        let Some(m) = s.sheet(sheet) else { continue };
        for d in m.devices.iter().filter(|d| d.class == what.class()) {
            let Some(placement) = d.placement else { continue };
            let strip = match what {
                Numbered::Terminals => devs.device_of(placement).map(|x| Strip::Terminals(x.id)),
                Numbered::Cores => devs.cable_of(placement).map(|x| Strip::Cable(x.id)),
            };
            let Some(strip) = strip else { continue };
            out.push(Member { sheet, page, placement, strip, at: d.at, pin: d.pins.first().map(|p| (p.id, p.name.clone())) });
        }
    }
    out.sort_by_key(|m| m.placement);
    out
}

/// The strips (terminal strips or cables) of the project with their tags, by tag.
pub fn strips(devs: &Devices, what: Numbered) -> Vec<(Strip, String)> {
    let mut out: Vec<(Strip, String)> = match what {
        Numbered::Terminals => devs.devices().iter().filter(|d| d.class == Class::Terminal).map(|d| (Strip::Terminals(d.id), d.tag.clone())).collect(),
        Numbered::Cores => devs.cables().iter().map(|c| (Strip::Cable(c.id), c.tag.clone())).collect(),
    };
    out.sort_by(|a, b| a.1.cmp(&b.1));
    out
}

/// Numbers the connections of the symbols of `what` of one strip or cable, or of all, from `start` in the order of sheet, height and
/// left to right. With `only_numbered` the names that are no numbers (`N`, `PE`) stay; names equal to `reserve` are counted
/// but kept. Returns the number of names that changed.
pub fn number<S: Schematic + ?Sized>(s: &mut S, what: Numbered, strip: Option<Strip>, start: i64, only_numbered: bool, reserve: &str) -> Result<usize, EditError> {
    let mut by_strip: BTreeMap<Strip, Vec<Member>> = BTreeMap::new();
    for m in members(s, what).into_iter().filter(|m| strip.is_none_or(|d| d == m.strip)) {
        by_strip.entry(m.strip).or_default().push(m);
    }
    let mut renames: Vec<(SheetId, ElementId, String)> = Vec::new();
    let mut count = 0;
    for (_, mut list) in by_strip {
        list.sort_by(|a, b| (a.page, a.at[1], a.at[0]).partial_cmp(&(b.page, b.at[1], b.at[0])).unwrap_or(std::cmp::Ordering::Equal));
        let mut n = start;
        for m in list {
            let name = m.pin.as_ref().map(|p| p.1.trim()).unwrap_or_default();
            if only_numbered && !name.is_empty() && name.parse::<i64>().is_err() && name != reserve {
                continue;
            }
            if !reserve.is_empty() && name == reserve {
                n += 1;
                continue;
            }
            if name != n.to_string() {
                count += 1;
                if let Some((pin, _)) = &m.pin {
                    renames.push((m.sheet, *pin, n.to_string()));
                }
            }
            n += 1;
        }
    }
    for (sheet, pin, name) in renames {
        s.apply(&Edit::SetPinName { sheet, pin, name })?;
    }
    Ok(count)
}

/// Where a device stands on its sheet: sheet, path, height, x.
type Place = (i64, i64, f64, f64);

/// A part of a device on its sheet, to name the device by.
type View = (SheetId, ElementId);

/// The devices of one letter, each with the place of its first main symbol.
type Group = Vec<(DeviceId, Place, View)>;

/// A part of each placement on its sheet, to name the device by: sheet, element and place.
pub(crate) fn handles<S: Schematic + ?Sized>(s: &S, sheets: &[(i64, SheetId)]) -> HashMap<PlacementId, (SheetId, ElementId, P)> {
    let mut handle = HashMap::new();
    for (_, sheet) in sheets {
        let Some(m) = s.sheet(*sheet) else { continue };
        for d in &m.devices {
            if let Some(p) = d.placement {
                handle.insert(p, (*sheet, d.id, d.at));
            }
        }
    }
    handle
}

/// Opens every sheet of the project: its number and id, in the order of the book.
pub(crate) fn open_all<S: Schematic + ?Sized>(s: &mut S) -> Vec<(i64, SheetId)> {
    let numbers: Vec<i64> = s.sheets().iter().map(|i| i.number).collect();
    numbers.into_iter().filter_map(|n| Some((n, s.open_sheet(n)?))).collect()
}

/// Renumbers the tags of the devices per letter, with `per_plant` also per plant, in the order of sheet, path, height and x of
/// their first main symbol. Terminals, cables and break points keep their tags. Returns the number of devices that got
/// another tag.
pub fn renumber_tags<S: Schematic + ?Sized>(s: &mut S, per_plant: bool) -> Result<usize, EditError> {
    let sheets = open_all(s);
    let devs = s.devices();
    let handle = handles(s, &sheets);
    // the first main symbol of every device
    let mut first: HashMap<DeviceId, (Place, View)> = HashMap::new();
    for p in devs.placements().iter().filter(|p| p.role == Role::Main && !matches!(p.class, Class::Terminal | Class::Cable | Class::Break)) {
        let (Some(device), Some((sheet, view, at))) = (p.device, handle.get(&p.id)) else { continue };
        let col: i64 = p.location.split('.').nth(1).and_then(|c| c.trim().parse().ok()).unwrap_or(0);
        let place = (p.page, col, at[1], at[0]);
        match first.get(&device) {
            Some((was, _)) if *was <= place => {}
            _ => {
                first.insert(device, (place, (*sheet, *view)));
            }
        }
    }
    // per plant and letter
    let mut groups: BTreeMap<(String, String), Group> = BTreeMap::new();
    for (device, (place, at)) in first {
        let Some(dev) = devs.device(device) else { continue };
        let (letter, n) = split_tag(&dev.tag);
        if letter.is_empty() || n.is_none() {
            continue;
        }
        let plant = if per_plant { dev.plant.clone() } else { String::new() };
        groups.entry((plant, letter)).or_default().push((device, place, at));
    }
    let mut renames: Vec<(View, String)> = Vec::new();
    for ((_, letter), mut list) in groups {
        list.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        for (i, (device, _, at)) in list.into_iter().enumerate() {
            let tag = format!("{letter}{}", i + 1);
            if devs.device(device).is_some_and(|d| d.tag != tag) {
                renames.push((at, tag));
            }
        }
    }
    // first free every tag that changes, then give the new ones: two devices never meet on one tag
    for (k, ((sheet, device), _)) in renames.iter().enumerate() {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: format!("~{k}") })?;
    }
    for ((sheet, device), tag) in &renames {
        s.apply(&Edit::RenameDevice { sheet: *sheet, device: *device, tag: tag.clone() })?;
    }
    Ok(renames.len())
}

/// Pairs the break points of the project again. Returns the number of break points whose counterpart changed.
pub fn link_breaks<S: Schematic + ?Sized>(s: &mut S) -> Result<usize, EditError> {
    let links =
        |s: &S| -> Vec<(PlacementId, Option<PlacementId>, Option<PlacementId>)> { s.devices().placements().iter().filter(|p| p.class == Class::Break).map(|p| (p.id, p.master, p.partner)).collect() };
    let before = links(s);
    s.apply_sheet(&SheetEdit::LinkBreaks)?;
    Ok(before.iter().zip(links(s)).filter(|(a, b)| *a != b).count())
}
