//! Cabinet views: a view per place (`+place`) with the housing, DIN rails and ducts, and the device list that says which
//! device stands where on the rails. A project keeps the views and the dimensions of the device types; this module reads
//! them against the register and plans changes (completing a view with missing devices, moving a device), whichever
//! store holds the data.
//!
//! The order of the devices on the rails is the order of the device list; a rail shows the part `first … first+count-1`
//! of it (`first` from 1). A device moves together with its sub devices.

use crate::symbol::Component;
use crate::{Class, Devices, PlacementId, PlacementInfo, Role, P};

/// An entry of the device list of a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub enum CabSlot {
    /// a placement of the project
    Device(PlacementId),
    /// the end of a group on the rail: takes no room
    Break,
}

/// A rail or duct of the housing, in the local frame of the view (the frame of the page shifted by the housing symbol).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CabComp {
    pub component: Component,
    /// x, y, width and height in points
    pub rect: [f64; 4],
    /// red, green, blue
    pub color: [u8; 3],
    /// rails only: the first entry of the device list the rail shows (from 1) and how many entries follow
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub first: usize,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "is_zero"))]
    pub count: usize,
}

#[cfg(feature = "serde")]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// A cabinet view of a place.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CabinetRec {
    /// the place without its sign (`3E2`)
    pub place: String,
    /// the placement of the housing on the sheet that carries the view
    pub housing: PlacementId,
    /// insertion point of the housing on the sheet
    pub at: P,
    /// where the housing stands on the sheet: x, y, width, height
    pub frame: [f64; 4],
    /// points per millimetre of a device
    pub scale: f64,
    pub comps: Vec<CabComp>,
    pub list: Vec<CabSlot>,
}

/// What the project knows of the size of a device type: the room it takes on a rail and its picture.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct CabType {
    pub typ: String,
    /// width and height in millimetres
    pub width: f64,
    pub height: f64,
    /// mounting code of the article (`A-B`, `A-FC`, `A-FL` for a device on the front of another)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub mounting: String,
    /// the symbol of the cabinet picture of the article
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub picture: Option<String>,
}

/// The cabinet views of a project and the dimensions of its device types.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(deny_unknown_fields))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Cabinets {
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub views: Vec<CabinetRec>,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub types: Vec<CabType>,
}

impl Cabinets {
    pub fn is_empty(&self) -> bool {
        self.views.is_empty() && self.types.is_empty()
    }

    /// The view of `place`.
    pub fn view(&self, place: &str) -> Option<&CabinetRec> {
        self.views.iter().find(|v| v.place == place)
    }

    /// The dimensions of the type `typ`.
    pub fn typ(&self, typ: &str) -> Option<&CabType> {
        self.types.iter().find(|t| t.typ == typ.trim())
    }
}

/// A change of the cabinet views of a project that its sheets do not hold.
#[derive(Clone, Debug, PartialEq)]
pub enum CabinetEdit {
    /// A new view: the housing `rec.housing` stands on its sheet; the view is its work field with the rails and ducts
    /// `rec.comps`. The device list starts as `rec.list`. A place that has a view is refused.
    Add { rec: CabinetRec },
    /// The device list of the view of `place` becomes `list`; rail `i` shows `counts[i]` entries, one after the other.
    SetList { place: String, list: Vec<CabSlot>, counts: Vec<usize> },
    /// The dimensions of the device type `typ.typ` become `typ`; a type the project does not know yet is added.
    SetType { typ: CabType },
}

/// How a device moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CabMove {
    Left,
    Right,
    /// to the end of rail n (0-based)
    ToRail(usize),
    /// to rail n (0-based), as the `i`-th device there (0 = leftmost; the moved device itself is not counted)
    ToRailAt(usize, usize),
}

/// One entry of the device list with what the view needs of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabItem {
    /// `break` entry (no device)
    pub brk: bool,
    /// main device, not a sub device
    pub master: bool,
    pub tag: String,
    pub typ: String,
    /// size of the type in mm (0 = unknown)
    pub w: f64,
    pub h: f64,
    /// mounting code of the type
    pub montage: String,
    /// the symbol of the cabinet picture
    pub picture: Option<String>,
    /// the list entry and the main device it belongs to
    pub sym: PlacementId,
    pub master_sym: PlacementId,
}

impl CabItem {
    /// Does the device take room on the rail?
    pub fn takes_room(&self) -> bool {
        !self.brk && self.w > 0.0 && !matches!(self.montage.as_str(), "A-FC" | "A-FL")
    }
}

/// The main device a placement belongs to (itself for a main device).
fn master_of(p: &PlacementInfo) -> PlacementId {
    p.master.filter(|m| *m != p.id).unwrap_or(p.id)
}

/// The cabinet data of a placement: `None` when the project knows no dimensions for its type.
fn item_of(p: &PlacementInfo, devs: &Devices, types: &[CabType]) -> Option<CabItem> {
    let typ = p.article.trim().to_string();
    let t = types.iter().find(|t| t.typ == typ)?;
    let tag = devs.device_of(p.id).map(|d| d.tag.trim().to_string()).unwrap_or_default();
    Some(CabItem {
        brk: false,
        master: p.role == Role::Main,
        tag,
        typ,
        w: t.width,
        h: t.height,
        montage: t.mounting.trim().to_string(),
        picture: t.picture.clone().filter(|s| !s.is_empty()),
        sym: p.id,
        master_sym: master_of(p),
    })
}

/// The entries of the device list of `view`, one item per entry; an entry whose type has no dimensions takes no room.
pub fn items(view: &CabinetRec, devs: &Devices, types: &[CabType]) -> Vec<CabItem> {
    view.list
        .iter()
        .map(|slot| match slot {
            CabSlot::Break => CabItem { brk: true, ..Default::default() },
            CabSlot::Device(id) => match devs.placement(*id) {
                Some(p) => item_of(p, devs, types).unwrap_or_else(|| CabItem {
                    master: p.role == Role::Main,
                    typ: p.article.trim().to_string(),
                    tag: devs.device_of(p.id).map(|d| d.tag.trim().to_string()).unwrap_or_default(),
                    sym: p.id,
                    master_sym: master_of(p),
                    ..Default::default()
                }),
                None => CabItem { sym: *id, master_sym: *id, ..Default::default() },
            },
        })
        .collect()
}

/// A rail: the part of the list it shows and its length.
#[derive(Clone, Debug, PartialEq)]
pub struct RailRef {
    /// first entry (from 1)
    pub first: usize,
    pub count: usize,
    pub length_mm: f64,
}

/// The rails of a view in order.
pub fn rails(view: &CabinetRec) -> Vec<RailRef> {
    let scale = if view.scale > 0.0 { view.scale } else { 0.8 };
    view.comps.iter().filter(|c| c.component == Component::Rail).map(|c| RailRef { first: c.first.max(1), count: c.count, length_mm: c.rect[2] / scale }).collect()
}

/// A device (with its sub devices) on a rail.
#[derive(Clone, Debug, PartialEq)]
pub struct CabGroup {
    /// the main device
    pub sym: PlacementId,
    pub tag: String,
    pub typ: String,
    /// width of the device and its sub devices in mm
    pub width_mm: f64,
}

/// A rail with its devices.
#[derive(Clone, Debug, PartialEq)]
pub struct CabRail {
    pub length_mm: f64,
    pub groups: Vec<CabGroup>,
}

impl CabRail {
    pub fn used_mm(&self) -> f64 {
        self.groups.iter().map(|g| g.width_mm).sum()
    }
}

/// The result of a plan: the new list, how many entries each rail shows and what was done.
#[derive(Clone, Debug, PartialEq)]
pub struct CabPlan {
    pub list: Vec<CabSlot>,
    pub counts: Vec<usize>,
}

/// What an update did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabinetUpdate {
    /// (tag, type, rail number 1…)
    pub added: Vec<(String, String, usize)>,
    /// added although the rail is full
    pub too_wide: Vec<String>,
}

impl CabinetRec {
    /// The view with the device list `list`; rail `i` shows `counts[i]` entries, one after the other.
    pub fn with_list(&self, list: &[CabSlot], counts: &[usize]) -> Result<CabinetRec, String> {
        let mut view = self.clone();
        let rails: Vec<&mut CabComp> = view.comps.iter_mut().filter(|c| c.component == Component::Rail).collect();
        if rails.len() != counts.len() {
            return Err("Die Schaltschrank-Ansicht hat nicht so viele Schienen.".into());
        }
        let mut first = 1;
        for (r, c) in rails.into_iter().zip(counts) {
            (r.first, r.count) = (first, *c);
            first += c;
        }
        view.list = list.to_vec();
        Ok(view)
    }
}

/// The slices of the list of every rail (from, to), which must follow each other.
fn slices(view: &CabinetRec) -> Result<Vec<(usize, usize)>, String> {
    let rails = rails(view);
    if rails.is_empty() {
        return Err("Die Schaltschrank-Ansicht hat keine Hutschiene.".into());
    }
    let mut next = 1;
    let mut out = Vec::new();
    for r in &rails {
        if r.first != next {
            return Err("Die Schienenbereiche der Ansicht sind nicht lückenlos. Bitte die Ansicht neu aufbauen.".into());
        }
        let start = r.first - 1;
        let end = (start + r.count).min(view.list.len());
        out.push((start.min(end), end));
        next = r.first + r.count;
    }
    Ok(out)
}

/// The devices on the rails, left to right.
pub fn layout(view: &CabinetRec, devs: &Devices, types: &[CabType]) -> Result<Vec<CabRail>, String> {
    let slices = slices(view)?;
    let items = items(view, devs, types);
    let lens: Vec<f64> = rails(view).iter().map(|r| r.length_mm).collect();
    let mut out = Vec::new();
    for ((a, b), len) in slices.into_iter().zip(lens) {
        let mut groups: Vec<CabGroup> = Vec::new();
        for it in items[a..b].iter().filter(|i| i.takes_room()) {
            let m = it.master_sym;
            match groups.iter_mut().find(|g| g.sym == m) {
                Some(g) => g.width_mm += it.w,
                None => {
                    let (tag, typ) = if m == it.sym {
                        (it.tag.clone(), it.typ.clone())
                    } else {
                        devs.placement(m).and_then(|p| item_of(p, devs, types)).map(|x| (x.tag, x.typ)).unwrap_or((it.tag.clone(), it.typ.clone()))
                    };
                    groups.push(CabGroup { sym: m, tag, typ, width_mm: it.w });
                }
            }
        }
        out.push(CabRail { length_mm: len, groups });
    }
    Ok(out)
}

/// The family of a device for the choice of its rail: devices of a family stand together.
fn family(p: &PlacementInfo) -> String {
    format!("{:?}/{}", p.class, p.letter)
}

/// The place of the placement `p`: the place of its device, else the one of its sheet.
fn place_of(p: &PlacementInfo, devs: &Devices, page_place: &dyn Fn(i64) -> String) -> String {
    let own = devs.device_of(p.id).map(|d| d.place.trim().trim_matches('-').to_string()).filter(|o| !o.is_empty());
    own.unwrap_or_else(|| page_place(p.page).trim().trim_matches('-').to_string())
}

/// Is the placement a candidate for a cabinet view: a main or sub symbol of a device that is no cable or reference?
fn is_candidate(p: &PlacementInfo) -> bool {
    matches!(p.role, Role::Main | Role::Part) && !matches!(p.class, Class::Cable | Class::Break | Class::PlcChannel)
}

/// Completes the view with the devices of its place that are not in its list: each goes to the rail that already carries
/// the most devices of its family if there is room, else to the first rail with room (terminals to the lowest), else to
/// the rail with the most devices of the family. Only devices whose type has dimensions are taken. Nothing is added when
/// nothing is missing. `page_place` gives the place of a sheet by its number.
pub fn plan_update(view: &CabinetRec, devs: &Devices, types: &[CabType], page_place: &dyn Fn(i64) -> String) -> Result<(CabPlan, CabinetUpdate), String> {
    let mut rails = rails(view);
    if rails.is_empty() {
        return Err("Die Schaltschrank-Ansicht hat keine Hutschiene.".into());
    }
    let mut items = items(view, devs, types);
    let in_list: std::collections::HashSet<PlacementId> = view.list.iter().filter_map(|s| if let CabSlot::Device(id) = s { Some(*id) } else { None }).collect();
    let mut missing: Vec<(&PlacementInfo, CabItem)> = Vec::new();
    for p in devs.placements() {
        if in_list.contains(&p.id) || !is_candidate(p) || place_of(p, devs, page_place) != view.place {
            continue;
        }
        if let Some(it) = item_of(p, devs, types).filter(CabItem::takes_room) {
            missing.push((p, it));
        }
    }
    missing.sort_by_key(|(p, _)| (p.role != Role::Main, p.id));
    let mut out = CabinetUpdate::default();
    if missing.is_empty() {
        return Ok((CabPlan { list: view.list.clone(), counts: rails.iter().map(|r| r.count).collect() }, out));
    }
    let mut kinds: Vec<String> = view.list.iter().map(|s| if let CabSlot::Device(id) = s { devs.placement(*id).map(family).unwrap_or_default() } else { String::new() }).collect();
    let mut list = view.list.clone();
    for (p, it) in &missing {
        let fam = family(p);
        let used = |r: &RailRef, items: &[CabItem]| -> f64 { items.iter().skip(r.first - 1).take(r.count).filter(|x| x.takes_room()).map(|x| x.w).sum() };
        let same = |r: &RailRef, kinds: &[String]| kinds.iter().skip(r.first - 1).take(r.count).filter(|k| **k == fam).count();
        let fits = |r: &RailRef, items: &[CabItem]| r.length_mm - used(r, items) >= it.w;
        let mut best: Option<usize> = None;
        for (ri, r) in rails.iter().enumerate() {
            if same(r, &kinds) > 0 && fits(r, &items) && best.map(|b| same(r, &kinds) > same(&rails[b], &kinds)).unwrap_or(true) {
                best = Some(ri);
            }
        }
        if best.is_none() {
            // terminals go to the lowest rail, everything else to the first with room
            best = if p.class == Class::Terminal { rails.iter().rposition(|r| fits(r, &items)) } else { rails.iter().position(|r| fits(r, &items)) };
        }
        let (ri, full) = match best {
            Some(b) => (b, false),
            None => {
                // nothing fits: the rail with the most devices of the family, else the last one
                let b = (0..rails.len()).max_by_key(|i| (same(&rails[*i], &kinds), *i)).unwrap_or(rails.len() - 1);
                (b, true)
            }
        };
        // position: end of the rail range, before a trailing break
        let r = &rails[ri];
        let mut pos = (r.first - 1 + r.count).min(items.len());
        if pos > r.first - 1 && items.get(pos - 1).map(|x| x.brk).unwrap_or(false) {
            pos -= 1;
        }
        items.insert(pos, it.clone());
        kinds.insert(pos.min(kinds.len()), fam);
        list.insert(pos.min(list.len()), CabSlot::Device(p.id));
        rails[ri].count += 1;
        for later in rails.iter_mut().skip(ri + 1) {
            later.first += 1;
        }
        if full {
            out.too_wide.push(it.tag.clone());
        }
        out.added.push((it.tag.clone(), it.typ.clone(), ri + 1));
    }
    Ok((CabPlan { list, counts: rails.iter().map(|r| r.count).collect() }, out))
}

/// Moves a device (with its sub devices) on its rail or to another rail.
pub fn plan_move(view: &CabinetRec, devs: &Devices, types: &[CabType], sym: PlacementId, mv: CabMove) -> Result<CabPlan, String> {
    let slices = slices(view)?;
    let items = items(view, devs, types);
    let master_at = |i: usize| items[i].master_sym;
    let m = devs.placement(sym).map(master_of).unwrap_or(sym);
    // the list in parts per rail, each entry with its item
    let mut parts: Vec<Vec<(CabSlot, CabItem)>> = slices.iter().map(|(a, b)| (*a..*b).map(|i| (view.list[i], items[i].clone())).collect()).collect();
    let tail: Vec<CabSlot> = view.list[slices.last().map(|s| s.1).unwrap_or(0)..].to_vec();
    let _ = master_at;
    let is_mine = |e: &(CabSlot, CabItem)| matches!(e.0, CabSlot::Device(_)) && e.1.master_sym == m;
    let ri = parts.iter().position(|part| part.iter().any(is_mine)).ok_or("Das Gerät steht auf keiner Schiene.")?;
    match mv {
        CabMove::Left | CabMove::Right => {
            // only the devices that take room change places; everything else keeps its slot
            let part = &parts[ri];
            let slots: Vec<usize> = part.iter().enumerate().filter(|(_, e)| matches!(e.0, CabSlot::Device(_)) && e.1.takes_room()).map(|(i, _)| i).collect();
            let mut groups: Vec<(PlacementId, Vec<(CabSlot, CabItem)>)> = Vec::new();
            for i in &slots {
                let e = part[*i].clone();
                match groups.iter_mut().find(|g| g.0 == e.1.master_sym) {
                    Some(g) => g.1.push(e),
                    None => groups.push((e.1.master_sym, vec![e])),
                }
            }
            let gi = groups.iter().position(|g| g.0 == m).ok_or("Das Gerät hat keine Maße und steht nicht in der Ansicht.")?;
            let other = match mv {
                CabMove::Left if gi > 0 => gi - 1,
                CabMove::Right if gi + 1 < groups.len() => gi + 1,
                CabMove::Left => return Err("Das Gerät steht schon ganz links.".into()),
                _ => return Err("Das Gerät steht schon ganz rechts.".into()),
            };
            groups.swap(gi, other);
            let flat: Vec<(CabSlot, CabItem)> = groups.into_iter().flat_map(|g| g.1).collect();
            for (slot, e) in slots.iter().zip(flat) {
                parts[ri][*slot] = e;
            }
        }
        CabMove::ToRail(_) | CabMove::ToRailAt(_, _) => {
            let (t, at) = match mv {
                CabMove::ToRail(t) => (t, usize::MAX),
                CabMove::ToRailAt(t, i) => (t, i),
                _ => unreachable!(),
            };
            if t >= parts.len() {
                return Err("Diese Schiene gibt es nicht.".into());
            }
            if t == ri && at == usize::MAX {
                return Ok(CabPlan { list: view.list.clone(), counts: parts.iter().map(|p| p.len()).collect() });
            }
            let moved: Vec<(CabSlot, CabItem)> = parts[ri].iter().filter(|e| is_mine(e)).cloned().collect();
            parts[ri].retain(|e| !is_mine(e));
            // position: before the `at`-th device (group) of the target rail, else at the end (before a trailing break)
            let mut seen: Vec<PlacementId> = Vec::new();
            let mut pos = None;
            for (i, e) in parts[t].iter().enumerate() {
                if !matches!(e.0, CabSlot::Device(_)) || !e.1.takes_room() {
                    continue;
                }
                if !seen.contains(&e.1.master_sym) {
                    if seen.len() == at {
                        pos = Some(i);
                        break;
                    }
                    seen.push(e.1.master_sym);
                }
            }
            let mut pos = pos.unwrap_or_else(|| {
                let n = parts[t].len();
                if n > 0 && matches!(parts[t][n - 1].0, CabSlot::Break) {
                    n - 1
                } else {
                    n
                }
            });
            pos = pos.min(parts[t].len());
            for (k, e) in moved.into_iter().enumerate() {
                parts[t].insert(pos + k, e);
            }
        }
    }
    let mut list: Vec<CabSlot> = parts.iter().flatten().map(|e| e.0).collect();
    list.extend(tail);
    Ok(CabPlan { list, counts: parts.iter().map(|p| p.len()).collect() })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Device, DeviceId};

    fn id(n: i64) -> PlacementId {
        PlacementId::from_i64(n)
    }

    fn placement(n: i64, class: Class, role: Role, typ: &str, device: Option<i64>, master: Option<i64>) -> PlacementInfo {
        PlacementInfo {
            id: id(n),
            device: device.map(DeviceId::from_i64),
            cable: None,
            page: 5,
            location: String::new(),
            class,
            role,
            letter: "K".into(),
            symbol: String::new(),
            name: String::new(),
            article: typ.into(),
            pins: vec![],
            master: master.map(id),
            partner: None,
            slots: vec![],
            texts: vec![],
            card: None,
            terminal: None,
            channel: None,
        }
    }

    fn device(n: i64, tag: &str) -> Device {
        Device { id: DeviceId::from_i64(n), tag: tag.into(), class: Class::Coil, plant: String::new(), place: "3E2".into(), placements: vec![] }
    }

    fn types() -> Vec<CabType> {
        vec![
            CabType { typ: "KA".into(), width: 20.0, height: 80.0, mounting: String::new(), picture: None },
            CabType { typ: "KB".into(), width: 40.0, height: 80.0, mounting: String::new(), picture: Some("ESK001".into()) },
            CabType { typ: "FRONT".into(), width: 10.0, height: 20.0, mounting: "A-FC".into(), picture: None },
        ]
    }

    /// Two rails of 100 mm (80 pt at 0.8) and `list`, the first rail showing `first` entries.
    fn view(list: Vec<CabSlot>, first: usize) -> CabinetRec {
        let rail = |from: usize, count: usize| CabComp { component: Component::Rail, rect: [0.0, 0.0, 80.0, 35.0], color: [255, 255, 255], first: from, count };
        let n = list.len();
        CabinetRec { place: "3E2".into(), housing: id(1), at: [0.0, 0.0], frame: [0.0, 0.0, 100.0, 100.0], scale: 0.8, comps: vec![rail(1, first), rail(first + 1, n - first)], list }
    }

    fn register() -> Devices {
        let ps = vec![
            placement(10, Class::Coil, Role::Main, "KA", Some(1), None),
            placement(11, Class::Coil, Role::Main, "KB", Some(2), None),
            placement(12, Class::Coil, Role::Main, "KA", Some(3), None),
            placement(13, Class::Switch, Role::Part, "FRONT", Some(3), Some(12)),
            placement(14, Class::Cable, Role::Main, "KA", None, None),
        ];
        Devices::new(vec![device(1, "K1"), device(2, "K2"), device(3, "K3")], vec![], ps)
    }

    fn devices_of(rails: &[CabRail]) -> Vec<Vec<&str>> {
        rails.iter().map(|r| r.groups.iter().map(|g| g.tag.as_str()).collect()).collect()
    }

    #[test]
    fn the_rails_show_the_devices_that_take_room_with_their_sub_devices() {
        let v = view(vec![CabSlot::Device(id(10)), CabSlot::Device(id(11)), CabSlot::Break, CabSlot::Device(id(12)), CabSlot::Device(id(13))], 3);
        let l = layout(&v, &register(), &types()).unwrap();
        assert_eq!(devices_of(&l), vec![vec!["K1", "K2"], vec!["K3"]], "a device on the front of another takes no room");
        assert_eq!((l[0].length_mm, l[0].used_mm(), l[1].used_mm()), (100.0, 60.0, 20.0));
    }

    #[test]
    fn a_view_whose_rail_ranges_leave_a_gap_is_refused() {
        let mut v = view(vec![CabSlot::Device(id(10)), CabSlot::Device(id(11))], 1);
        v.comps[1].first = 3;
        assert!(layout(&v, &register(), &types()).unwrap_err().contains("lückenlos"));
        v.comps.clear();
        assert!(layout(&v, &register(), &types()).unwrap_err().contains("Hutschiene"));
    }

    #[test]
    fn an_update_adds_a_missing_device_to_the_rail_with_its_family_if_there_is_room() {
        // K1 is on rail 1, K2 on rail 2; K3 (20 mm) is missing and its family is on both: the first with room wins on a tie
        let v = view(vec![CabSlot::Device(id(10)), CabSlot::Device(id(11))], 1);
        let (plan, done) = plan_update(&v, &register(), &types(), &|_| String::new()).unwrap();
        assert_eq!(done.added, vec![("K3".to_string(), "KA".to_string(), 1)]);
        assert_eq!((plan.list.len(), plan.counts.clone()), (3, vec![2, 1]));
        assert_eq!(plan.list[1], CabSlot::Device(id(12)), "at the end of rail 1");
        // the part symbol on the front is not taken: it takes no room; the cable is no candidate
        assert!(!plan.list.contains(&CabSlot::Device(id(13))) && !plan.list.contains(&CabSlot::Device(id(14))));
        // a second run adds nothing
        let again = CabinetRec { list: plan.list.clone(), comps: view(plan.list.clone(), plan.counts[0]).comps, ..v };
        let (same, done) = plan_update(&again, &register(), &types(), &|_| String::new()).unwrap();
        assert!(done.added.is_empty() && same.list == plan.list);
    }

    #[test]
    fn a_device_of_another_place_is_not_taken_and_the_sheet_place_counts_without_one_of_its_own() {
        let mut devs = register();
        let v = view(vec![CabSlot::Device(id(10))], 1);
        let other = CabinetRec { place: "9Z".into(), ..v.clone() };
        assert!(plan_update(&other, &devs, &types(), &|_| String::new()).unwrap().1.added.is_empty());
        // the devices have no place of their own: the sheet says
        let mut ds: Vec<Device> = devs.devices().to_vec();
        ds.iter_mut().for_each(|d| d.place.clear());
        devs = Devices::new(ds, vec![], devs.placements().to_vec());
        assert!(plan_update(&v, &devs, &types(), &|_| String::new()).unwrap().1.added.is_empty());
        assert_eq!(plan_update(&v, &devs, &types(), &|n| format!("-3E2{n}")).unwrap().1.added.len(), 0);
        assert_eq!(plan_update(&v, &devs, &types(), &|_| "3E2".into()).unwrap().1.added.len(), 2);
    }

    #[test]
    fn a_device_that_fits_no_rail_goes_to_the_last_rail_of_its_family_and_is_named() {
        // two rails of 100 mm, both with 80 mm used; K3 needs 40 mm
        let mut ps: Vec<PlacementInfo> = [(11, 2), (15, 1), (16, 2), (17, 1)].iter().map(|(n, d)| placement(*n, Class::Coil, Role::Main, "KB", Some(*d), None)).collect();
        ps.push(placement(18, Class::Coil, Role::Main, "KB", Some(3), None));
        let devs = Devices::new(register().devices().to_vec(), vec![], ps);
        let v = view([11, 15, 16, 17].iter().map(|n| CabSlot::Device(id(*n))).collect(), 2);
        let (plan, done) = plan_update(&v, &devs, &types(), &|_| String::new()).unwrap();
        assert_eq!((done.added, done.too_wide), (vec![("K3".to_string(), "KB".to_string(), 2)], vec!["K3".to_string()]));
        assert_eq!((plan.counts, plan.list.last().copied()), (vec![2, 3], Some(CabSlot::Device(id(18)))));
    }

    #[test]
    fn a_device_moves_with_its_sub_devices_and_the_moves_are_checked() {
        let v = view(vec![CabSlot::Device(id(10)), CabSlot::Device(id(11)), CabSlot::Device(id(12)), CabSlot::Device(id(13))], 2);
        let devs = register();
        let right = plan_move(&v, &devs, &types(), id(10), CabMove::Right).unwrap();
        assert_eq!(right.list[..2], [CabSlot::Device(id(11)), CabSlot::Device(id(10))]);
        assert!(plan_move(&v, &devs, &types(), id(10), CabMove::Left).unwrap_err().contains("ganz links"));
        // a sub device named: its main device moves, and the sub device goes along to the first place of rail 1
        let to = plan_move(&v, &devs, &types(), id(13), CabMove::ToRailAt(0, 0)).unwrap();
        assert_eq!(to.counts, vec![4, 0]);
        assert_eq!(to.list, vec![CabSlot::Device(id(12)), CabSlot::Device(id(13)), CabSlot::Device(id(10)), CabSlot::Device(id(11))]);
        let first = plan_move(&v, &devs, &types(), id(10), CabMove::ToRailAt(1, 0)).unwrap();
        assert_eq!((first.counts, first.list[0]), (vec![1, 3], CabSlot::Device(id(11))));
        let back = plan_move(&v, &devs, &types(), id(12), CabMove::ToRail(0)).unwrap();
        assert_eq!((back.counts, back.list[2]), (vec![4, 0], CabSlot::Device(id(12))));
        assert_eq!(plan_move(&v, &devs, &types(), id(10), CabMove::ToRail(0)).unwrap().list, v.list, "nothing to do");
        assert!(plan_move(&v, &devs, &types(), id(10), CabMove::ToRail(9)).unwrap_err().contains("gibt es nicht"));
        assert!(plan_move(&v, &devs, &types(), id(999), CabMove::Left).unwrap_err().contains("keiner Schiene"));
    }
}

/// A device of the view (page coordinates).
#[derive(Clone, Debug, PartialEq)]
pub struct DevBox {
    /// the list entry (Sym)
    pub sym: crate::PlacementId,
    /// the main device it belongs to (itself for a main device)
    pub master: crate::PlacementId,
    pub tag: String,
    /// rail number, 0-based
    pub rail: usize,
    /// `[x0, y0, x1, y1]`
    pub rect: [f64; 4],
}

/// Where things stand in a cabinet view (page coordinates).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabGeometry {
    pub ort: String,
    /// bounding rectangle of the whole view (housing and rulers), `[x0, y0, x1, y1]`
    pub bounds: [f64; 4],
    /// rails, `[x0, y0, x1, y1]`
    pub rails: Vec<[f64; 4]>,
    pub devices: Vec<DevBox>,
}
