//! Focused questions of an agent on the project: one plant, one device or point, one connection. They start in the
//! register of devices and the project file, which need no sheet, and read only the sheets the answer passes through:
//! the sheet of the device, and the sheet a reference leads to. Every answer says which sheets it read
//! ([`Answer::revision`]), what is open and which names fit more than one object.

use crate::answer::{Ambiguity, Answer, Boundary, BoundaryKind, Ref, Revision};
use kxmodel::{Class, Devices, ElementId, End, PlacementId, Role, Sheet, SheetId};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

/// At most this many sheets a connection is followed over; beyond, the answer names where it stopped.
pub const MAX_SHEETS: usize = 12;

/// What a query reads of the project.
pub trait Source {
    /// The devices, cables and placements of the project (no sheet is read for it).
    fn devices(&self) -> Arc<Devices>;
    fn sheet_id(&self, page: i64) -> Option<SheetId>;
    /// The model of sheet `page`: the only way a query reads a sheet.
    fn sheet(&self, page: i64) -> Option<Arc<Sheet>>;
    /// Number and plant of every sheet, from the sheet heads.
    fn sheet_plants(&self) -> Vec<(i64, String)>;
    /// The objects of the project file.
    fn objects(&self) -> Option<Cow<'_, kxproject::Project>>;
    /// The open schematic in the project file; `None` without a project.
    fn schematic(&self) -> Option<kxproject::Id<kxproject::Schematic>>;
    /// The revision of what was read, with the sheets `pages`.
    fn revision(&self, pages: &[i64]) -> Revision;
}

/// Reads sheets through a [`Source`] and remembers which.
struct Reader<'s> {
    src: &'s dyn Source,
    devices: Arc<Devices>,
    read: BTreeSet<i64>,
}

impl<'s> Reader<'s> {
    fn new(src: &'s dyn Source) -> Reader<'s> {
        Reader { src, devices: src.devices(), read: BTreeSet::new() }
    }

    fn sheet(&mut self, page: i64) -> Option<(SheetId, Arc<Sheet>)> {
        let m = self.src.sheet(page)?;
        self.read.insert(page);
        Some((self.src.sheet_id(page).unwrap_or(m.id), m))
    }

    fn answer<T>(&self) -> Answer<T> {
        Answer::new(self.src.revision(&self.read.iter().copied().collect::<Vec<_>>()))
    }
}

/// What an end or a passage of a connection is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EndRole {
    FieldDevice,
    /// PLC card, CPU or one of its channels
    Controller,
    Terminal,
    CableCore,
    /// a reference to a wire that goes on on another sheet
    Reference,
    Protection,
    Switching,
    Device,
}

impl EndRole {
    fn of(class: Class) -> EndRole {
        match class {
            Class::Field(_) => EndRole::FieldDevice,
            Class::PlcModule | Class::PlcChannel => EndRole::Controller,
            Class::Terminal => EndRole::Terminal,
            Class::Cable => EndRole::CableCore,
            Class::Break => EndRole::Reference,
            Class::Protection => EndRole::Protection,
            Class::Coil | Class::Switch => EndRole::Switching,
            Class::Equipment | Class::Other => EndRole::Device,
        }
    }
}

/// How a placement shows its device.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ShownAs {
    /// the device itself (coil, motor, first terminal)
    Main,
    /// a further part (contact, terminal of the strip)
    Part,
    /// the device shown elsewhere (principle diagram, PLC box)
    View,
}

/// A placement of a device on a sheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Shown {
    pub at: Ref,
    pub page: i64,
    /// sheet and path as printed (`104.3`)
    pub location: String,
    pub as_: ShownAs,
}

/// A pin of a device on a sheet, as an end or a passage of a connection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PinAt {
    /// the pin
    pub at: Ref,
    /// the device or cable, when it has a tag
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<Ref>,
    pub tag: String,
    pub pin: String,
    pub page: i64,
    pub role: EndRole,
}

/// Where one pin leads: what it passes (terminals, cores, references) and where it ends.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Connection {
    pub from: PinAt,
    pub via: Vec<PinAt>,
    pub ends: Vec<PinAt>,
    /// the sheets the connection runs over
    pub pages: Vec<i64>,
}

/// A device or a cable with its placements and where its pins lead.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PointItem {
    pub device: Ref,
    pub tag: String,
    pub plant: String,
    pub place: String,
    pub role: EndRole,
    pub shown: Vec<Shown>,
    pub connections: Vec<Connection>,
}

/// A plant: its object in the project file, its sheets and devices, its aggregates and data points.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlantItem {
    /// the plant in the project file; none when only the drawing names it
    #[serde(skip_serializing_if = "Option::is_none")]
    pub plant: Option<Ref>,
    pub code: String,
    pub name: String,
    pub plant_type: String,
    /// sheets whose head names the plant
    pub pages: Vec<i64>,
    pub devices: Vec<Tagged>,
    pub aggregates: Vec<Named>,
    pub data_points: Vec<Named>,
}

/// A device or cable of a plant, without reading its sheets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Tagged {
    pub device: Ref,
    pub tag: String,
    pub role: EndRole,
    pub pages: Vec<i64>,
}

/// An object of the project file with what names it (`PU001 Pumpe`, `PU001.X01 AI Vorlauf`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Named {
    pub at: Ref,
    pub name: String,
}

/// A tag without signs, plant and place, in upper case: `=L01+TZ01-104R2` → `104R2`.
fn bare(tag: &str) -> String {
    let t = tag.trim();
    let t = t.rsplit_once('-').map_or(t, |(_, r)| r);
    t.trim().to_uppercase()
}

/// The plant a tag names (`=L01-104R2` → `L01`), empty when none.
fn plant_in(tag: &str) -> String {
    let t = tag.trim();
    let Some(rest) = t.strip_prefix('=') else { return String::new() };
    rest.split(['-', '+']).next().unwrap_or("").trim().to_uppercase()
}

/// The devices and cables a name means: those with exactly this tag or a text of exactly this (a point key such as
/// `L01.TF02`), else those whose tag or one-word text contains it. Several with the same tag (other plants) stay
/// several unless the name gives the plant.
fn named(devs: &Devices, asked: &str) -> Vec<(Ref, String)> {
    let want = bare(asked);
    let key = asked.trim().to_uppercase();
    let plant = plant_in(asked);
    if want.is_empty() {
        return Vec::new();
    }
    // tag, plant and the one-word texts of the placements, from the register
    let words = |placements: &[PlacementId]| -> Vec<String> {
        placements.iter().filter_map(|p| devs.placement(*p)).flat_map(|p| p.texts.iter().map(|t| t.1.trim().to_uppercase())).filter(|t| !t.is_empty() && !t.contains(char::is_whitespace)).collect()
    };
    let all: Vec<(Ref, String, String, Vec<String>)> = devs
        .devices()
        .iter()
        .map(|d| (Ref::Device(d.id), d.tag.clone(), d.plant.clone(), words(&d.placements)))
        .chain(devs.cables().iter().map(|c| (Ref::Cable(c.id), c.tag.clone(), c.plant.clone(), words(&c.placements))))
        .filter(|(_, _, p, _)| plant.is_empty() || p.eq_ignore_ascii_case(&plant))
        .collect();
    let pick = |fits: &dyn Fn(&str, &[String]) -> bool| -> Vec<(Ref, String)> { all.iter().filter(|(_, t, _, w)| fits(&t.to_uppercase(), w)).map(|(r, t, _, _)| (*r, t.clone())).collect() };
    let exact = pick(&|t, w| t == want || w.contains(&key));
    if !exact.is_empty() {
        return exact;
    }
    pick(&|t, w| t.contains(&want) || w.iter().any(|x| x.contains(&key)))
}

/// Finds the device or cable `tag` names (`-104R2`, `=L01-104R2`, `104R`) and follows its pins (only `pin` when given)
/// over terminals, cable cores and references to where they end. A name that fits several gives no item but an
/// ambiguity with all of them, without reading a sheet.
pub fn point(src: &dyn Source, tag: &str, pin: Option<&str>) -> Result<Answer<PointItem>, String> {
    let mut r = Reader::new(src);
    let found = named(&r.devices, tag);
    match found.as_slice() {
        [] => Err(format!("Kein Gerät und kein Kabel heisst «{}». Prüfe das Kennzeichen (z. B. -104R2) oder frage nach der Anlage.", tag.trim())),
        [(one, _)] => {
            let (item, open) = follow_device(&mut r, *one, pin)?;
            let mut out = r.answer();
            out.items.push(item);
            out.open = open;
            Ok(out)
        }
        many => {
            let mut out = r.answer();
            out.ambiguous.push(Ambiguity { asked: tag.trim().to_string(), candidates: many.iter().map(|(r, _)| *r).collect() });
            Ok(out)
        }
    }
}

/// The placements of a device or cable as the register knows them, the views (principle diagram) last.
fn placements_of(devs: &Devices, device: Ref) -> Vec<&kxmodel::PlacementInfo> {
    let mut v: Vec<&kxmodel::PlacementInfo> = match device {
        Ref::Device(d) => devs.placements_of(d).collect(),
        Ref::Cable(c) => devs.placements_of_cable(c).collect(),
        _ => Vec::new(),
    };
    v.sort_by_key(|p| (matches!(p.role, Role::Linked | Role::LinkedPart), p.page, p.id));
    v
}

fn follow_device(r: &mut Reader, device: Ref, pin: Option<&str>) -> Result<(PointItem, Vec<Boundary>), String> {
    let devs = r.devices.clone();
    let (tag, plant, place, class) = match device {
        Ref::Device(d) => devs.device(d).map(|d| (d.tag.clone(), d.plant.clone(), d.place.clone(), d.class)),
        Ref::Cable(c) => devs.cable(c).map(|c| (c.tag.clone(), c.plant.clone(), c.place.clone(), Class::Cable)),
        _ => None,
    }
    .ok_or("Das Gerät gibt es nicht mehr.")?;
    let mut item = PointItem { device, tag: format!("-{tag}"), plant, place, role: EndRole::of(class), shown: Vec::new(), connections: Vec::new() };
    let mut open = Vec::new();
    let mut traced = false;
    for p in placements_of(&devs, device) {
        let Some((sid, m)) = r.sheet(p.page) else { continue };
        let Some(dev) = m.devices.iter().chain(&m.locked_devices).find(|d| d.placement == Some(p.id)) else { continue };
        let as_ = match p.role {
            Role::Main => ShownAs::Main,
            Role::Part => ShownAs::Part,
            _ => ShownAs::View,
        };
        item.shown.push(Shown { at: Ref::Element { sheet: sid, id: dev.id }, page: p.page, location: p.location.clone(), as_ });
        if as_ == ShownAs::View {
            continue;
        }
        for pn in dev.pins.iter().filter(|x| pin.is_none_or(|want| x.name.trim().eq_ignore_ascii_case(want.trim()))) {
            traced = true;
            let from = PinAt { at: Ref::Element { sheet: sid, id: pn.id }, device: Some(device), tag: item.tag.clone(), pin: pn.name.trim().to_string(), page: p.page, role: item.role };
            let wired = m.net_of(pn.id).is_some_and(|k| m.nets.get(k).is_some_and(|n| !n.conductors.is_empty() || n.pins.len() > 1));
            if !wired {
                // an unused channel of a controller is a reserve; any other pin should be wired
                let kind = if item.role == EndRole::Controller { BoundaryKind::Intended } else { BoundaryKind::Missing };
                open.push(Boundary { at: from.at, what: format!("{}:{} hat keine Leitung", item.tag, from.pin), kind });
                continue;
            }
            let (c, b) = trace(r, p.page, &m, pn.id, from);
            item.connections.push(c);
            open.extend(b);
        }
    }
    if let (Some(want), false) = (pin, traced) {
        return Err(format!("{} hat keinen Anschluss «{}».", item.tag, want.trim()));
    }
    Ok((item, open))
}

/// One pin of a placement on a sheet, as an end or passage.
fn pin_at(r: &Reader, sid: SheetId, page: i64, m: &Sheet, pin: ElementId) -> PinAt {
    let dev = m.device_of(pin);
    let info = dev.and_then(|d| d.placement).and_then(|p| r.devices.placement(p));
    let device = info.and_then(|i| i.device.map(Ref::Device).or(i.cable.map(Ref::Cable))).or_else(|| {
        // a part symbol (further terminal, further core) finds its device through its main symbol
        let master = info?.master?;
        let mi = r.devices.placement(master)?;
        mi.device.map(Ref::Device).or(mi.cable.map(Ref::Cable))
    });
    let tag = match device {
        Some(Ref::Device(d)) => r.devices.device(d).map(|d| format!("-{}", d.tag)),
        Some(Ref::Cable(c)) => r.devices.cable(c).map(|c| format!("-{}", c.tag)),
        _ => None,
    }
    .unwrap_or_else(|| dev.map(|d| d.tag()).unwrap_or_default());
    let name = dev.and_then(|d| d.pins.iter().find(|x| x.id == pin)).map(|x| x.name.trim().to_string()).unwrap_or_default();
    PinAt { at: Ref::Element { sheet: sid, id: pin }, device, tag, pin: name, page, role: dev.map_or(EndRole::Device, |d| EndRole::of(d.class)) }
}

/// Follows the net of `start` over terminals, two-pin cable cores and references to other sheets.
fn trace(r: &mut Reader, page: i64, m: &Arc<Sheet>, start: ElementId, from: PinAt) -> (Connection, Vec<Boundary>) {
    let mut c = Connection { from, via: Vec::new(), ends: Vec::new(), pages: vec![page] };
    let mut open: Vec<Boundary> = Vec::new();
    let mut seen_nets: HashSet<(i64, usize)> = HashSet::new();
    let mut seen_pins: HashSet<(i64, ElementId)> = HashSet::from([(page, start)]);
    let mut todo: Vec<(i64, Arc<Sheet>, ElementId)> = vec![(page, m.clone(), start)];
    while let Some((pg, m, at)) = todo.pop() {
        let Some(net) = m.net_of(at) else { continue };
        if !seen_nets.insert((pg, net)) {
            continue;
        }
        let sid = r.src.sheet_id(pg).unwrap_or(m.id);
        if !c.pages.contains(&pg) {
            c.pages.push(pg);
        }
        let n = &m.nets[net];
        // free wire ends: something should be connected there
        for ci in &n.conductors {
            let cd = &m.conductors[*ci];
            if cd.ends().contains(&End::Free) {
                let near = last_pin_before_free(&m, cd).map(|p| pin_at(r, sid, pg, &m, p));
                let what = match near {
                    Some(p) => format!("Leitung an {}:{} endet frei", p.tag, p.pin),
                    None => "Leitung endet frei".to_string(),
                };
                open.push(Boundary { at: Ref::Element { sheet: sid, id: cd.id }, what, kind: BoundaryKind::Missing });
            }
            for e in cd.ends().into_iter().chain(cd.taps.iter().copied()) {
                if let End::Through { port, to } = e {
                    match to {
                        Some(t) => todo.push((pg, m.clone(), t)),
                        None => open.push(Boundary { at: Ref::Element { sheet: sid, id: port }, what: "Durchgang ohne Gegenstück".into(), kind: BoundaryKind::Missing }),
                    }
                }
            }
        }
        for p in &n.pins {
            if !seen_pins.insert((pg, *p)) {
                continue;
            }
            let here = pin_at(r, sid, pg, &m, *p);
            let Some(dev) = m.device_of(*p) else {
                c.ends.push(here);
                continue;
            };
            match dev.class {
                // a terminal and a cable core lie on the way: on to their other side, if they have one
                Class::Terminal | Class::Cable => {
                    c.via.push(here);
                    for other in dev.pins.iter().filter(|x| x.id != *p) {
                        seen_pins.insert((pg, other.id));
                        todo.push((pg, m.clone(), other.id));
                    }
                }
                cl if cl.is_reference() && matches!(dev.role, Role::Linked | Role::LinkedPart) => {
                    c.via.push(here.clone());
                    let targets = reference_targets(r, dev.placement);
                    if targets.is_empty() {
                        // one of a pair on the sheet passes the wire on to no further sheet; a lone one leads nowhere
                        let paired = dev.placement.and_then(|p| r.devices.placement(p)).is_some_and(|p| p.partner.is_some());
                        let (what, kind) = if paired { ("führt auf kein weiteres Blatt", BoundaryKind::Intended) } else { ("ohne Gegenstück", BoundaryKind::Missing) };
                        open.push(Boundary { at: here.at, what: format!("Verweis {}{} {what}", dev.tag(), if here.pin.is_empty() { String::new() } else { format!(" ({})", here.pin) }), kind });
                    }
                    for (tp, target) in targets {
                        if tp != pg && !r.read.contains(&tp) && r.read.len() >= MAX_SHEETS {
                            open.push(Boundary { at: here.at, what: format!("nicht weiter verfolgt: geht auf Blatt {tp} weiter"), kind: BoundaryKind::Intended });
                            continue;
                        }
                        let Some((_, tm)) = r.sheet(tp) else { continue };
                        let Some(td) = tm.devices.iter().chain(&tm.locked_devices).find(|d| d.placement == Some(target)) else { continue };
                        // the wire goes on at the first pin of the counterpart
                        if let Some(first) = td.pins.first() {
                            if seen_pins.insert((tp, first.id)) {
                                let sid_t = r.src.sheet_id(tp).unwrap_or(tm.id);
                                c.via.push(pin_at(r, sid_t, tp, &tm, first.id));
                                todo.push((tp, tm.clone(), first.id));
                            }
                        }
                    }
                }
                _ => c.ends.push(here),
            }
        }
    }
    (c, open)
}

/// The pin on conductor `cd` nearest to its free end: what the wire last passes before it ends (only to name it).
fn last_pin_before_free(m: &Sheet, cd: &kxmodel::Conductor) -> Option<ElementId> {
    let (a, b) = cd.end_points()?;
    let free = if cd.a == End::Free { a } else { b };
    let at = |p: ElementId| m.device_of(p).and_then(|d| d.pins.iter().find(|x| x.id == p)).map(|x| x.at);
    cd.ends()
        .into_iter()
        .chain(cd.taps.iter().copied())
        .filter_map(|e| if let End::Pin(p) = e { Some((p, at(p)?)) } else { None })
        .min_by(|x, y| dist(x.1, free).total_cmp(&dist(y.1, free)))
        .map(|x| x.0)
}

fn dist(a: kxmodel::P, b: kxmodel::P) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// Where a reference leads: its main symbol, and the references that name it as theirs; with their sheets.
fn reference_targets(r: &Reader, at: Option<PlacementId>) -> Vec<(i64, PlacementId)> {
    let Some(at) = at else { return Vec::new() };
    let devs = &r.devices;
    let mut out: Vec<(i64, PlacementId)> = Vec::new();
    if let Some(m) = devs.placement(at).and_then(|p| p.master).and_then(|m| devs.placement(m)) {
        out.push((m.page, m.id));
    }
    for p in devs.parts_of(at) {
        if p.class.is_reference() {
            out.push((p.page, p.id));
        }
    }
    out
}

/// The plant `code` (with or without `=`): its object in the project file, the sheets that name it and its devices,
/// aggregates and data points. No sheet is read. The plant is the one the open schematic sees (its own before one of
/// the whole project); several it sees with this code give an ambiguity.
pub fn plant(src: &dyn Source, code: &str) -> Result<Answer<PlantItem>, String> {
    let r = Reader::new(src);
    let want = code.trim().trim_start_matches('=').trim().to_uppercase();
    if want.is_empty() {
        return Err("Welche Anlage? Nenne ihr Kennzeichen, z. B. L01.".into());
    }
    let mut out = r.answer();
    let objects = src.objects();
    let schematic = src.schematic();
    let mut plants: Vec<(kxproject::Id<kxproject::Plant>, &kxproject::Plant)> =
        objects.as_ref().map(|p| p.plants_of(schematic).filter(|(_, pl)| pl.code.trim().eq_ignore_ascii_case(&want)).collect()).unwrap_or_default();
    if plants.len() > 1 {
        // the schematic's own before one of the whole project
        if let Some(id) = objects.as_ref().and_then(|p| p.plant_of(&plants[0].1.code, schematic)) {
            plants.retain(|(x, _)| *x == id);
        }
    }
    if plants.len() > 1 {
        out.ambiguous.push(Ambiguity { asked: code.trim().to_string(), candidates: plants.iter().map(|(id, _)| Ref::Object((*id).into())).collect() });
        return Ok(out);
    }
    let pages: Vec<i64> = src.sheet_plants().into_iter().filter(|(_, p)| p.trim().eq_ignore_ascii_case(&want)).map(|(n, _)| n).collect();
    let devs = &r.devices;
    let mut devices: Vec<Tagged> = devs
        .devices()
        .iter()
        .filter(|d| d.plant.eq_ignore_ascii_case(&want))
        .map(|d| Tagged { device: Ref::Device(d.id), tag: format!("-{}", d.tag), role: EndRole::of(d.class), pages: pages_of(devs, &d.placements) })
        .chain(devs.cables().iter().filter(|c| c.plant.eq_ignore_ascii_case(&want)).map(|c| Tagged {
            device: Ref::Cable(c.id),
            tag: format!("-{}", c.tag),
            role: EndRole::CableCore,
            pages: pages_of(devs, &c.placements),
        }))
        .collect();
    devices.sort_by(|a, b| a.tag.cmp(&b.tag));
    if plants.is_empty() && pages.is_empty() && devices.is_empty() {
        return Err(format!("Die Anlage ={want} gibt es weder im Projekt noch im Schema."));
    }
    let mut item = PlantItem { plant: None, code: want.clone(), name: String::new(), plant_type: String::new(), pages, devices, aggregates: Vec::new(), data_points: Vec::new() };
    if let (Some((id, pl)), Some(p)) = (plants.first(), objects.as_ref()) {
        item.plant = Some(Ref::Object((*id).into()));
        item.name = pl.name.trim().to_string();
        item.plant_type = pl.plant_type.trim().to_string();
        let t = p.objects();
        item.aggregates = t
            .aggregates
            .iter()
            .filter(|(_, a)| a.plant == *id)
            .map(|(aid, a)| Named { at: Ref::Object(aid.into()), name: format!("{}{} {}", a.code.trim(), a.number.trim(), a.name.trim()).trim().to_string() })
            .collect();
        item.data_points = t
            .data_points
            .iter()
            .filter(|(_, d)| d.plant == *id)
            .map(|(did, d)| {
                let io = d.io.class().map_or("Bus".to_string(), |c| c.code().to_string());
                Named { at: Ref::Object(did.into()), name: format!("{} {io} {}", d.key(&pl.code), d.text.trim()).trim().to_string() }
            })
            .collect();
    }
    out.items.push(item);
    Ok(out)
}

fn pages_of(devs: &Devices, placements: &[PlacementId]) -> Vec<i64> {
    let mut v: Vec<i64> = placements.iter().filter_map(|p| devs.placement(*p)).map(|p| p.page).collect();
    v.sort_unstable();
    v.dedup();
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_lose_plant_place_and_sign() {
        assert_eq!(bare("=L01+TZ01-104R2"), "104R2");
        assert_eq!(bare(" -104r2 "), "104R2");
        assert_eq!(bare("104R"), "104R");
        assert_eq!(plant_in("=L01+TZ01-104R2"), "L01");
        assert_eq!(plant_in("-104R2"), "");
    }
}
