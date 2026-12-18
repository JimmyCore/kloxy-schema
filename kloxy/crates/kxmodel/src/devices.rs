//! Devices and cables of the project and their placements.
//!
//! A device (`Device`) is a tag in the project: `-K1` with place and plant. A cable (`Cable`) is a tag of its own kind:
//! `-W1` with its type data; it connects devices and is not one of them. Both appear in placements
//! (`PlacementInfo`) on one or more sheets: the coil in the circuit diagram, its contacts as part symbols, the box in
//! the principle schematic, the terminals of a strip. Cross references follow from it: who looks for the coil of a
//! contact asks `master`; who looks for all sheets of a device asks `placements_of`. What a placement shows on its sheet
//! (symbol, texts, pins with position) is in the model of the sheet (`crate::Placement`).

use crate::{CableAttrs, CableId, ChannelAttrs, Class, DeviceId, Known, PlacementId, Role, TerminalKind};
use std::collections::HashMap;

/// A device of the project.
#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    pub id: DeviceId,
    /// tag without prefix and without plant and place (`101Q1`, `K1`)
    pub tag: String,
    pub class: Class,
    /// plant (`=`), empty when none
    pub plant: String,
    /// place (`+`), empty when none
    pub place: String,
    /// all placements, by id
    pub placements: Vec<PlacementId>,
}

/// A cable of the project: its tag, its type data and the symbols that show it (the cable symbol and its cores on the
/// wires). It may have no symbol at all.
#[derive(Clone, Debug, PartialEq)]
pub struct Cable {
    pub id: CableId,
    /// tag without prefix and without plant and place (`W1`)
    pub tag: String,
    /// plant (`=`), empty when none
    pub plant: String,
    /// place (`+`), empty when none
    pub place: String,
    /// article, type data and where it runs
    pub attrs: CableAttrs,
    /// what is known of each core, set at the cable or taken from its type ([`Cable::typed`])
    pub cores: Vec<crate::Core>,
    /// all placements, by id
    pub placements: Vec<PlacementId>,
}

/// A device or a cable: what carries a tag.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tagged<'a> {
    Device(&'a Device),
    Cable(&'a Cable),
}

/// The id of a device or a cable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum TagId {
    Device(DeviceId),
    Cable(CableId),
}

impl<'a> Tagged<'a> {
    pub fn id(&self) -> TagId {
        match self {
            Tagged::Device(d) => TagId::Device(d.id),
            Tagged::Cable(c) => TagId::Cable(c.id),
        }
    }

    pub fn tag(&self) -> &'a str {
        match self {
            Tagged::Device(d) => &d.tag,
            Tagged::Cable(c) => &c.tag,
        }
    }

    pub fn plant(&self) -> &'a str {
        match self {
            Tagged::Device(d) => &d.plant,
            Tagged::Cable(c) => &c.plant,
        }
    }

    pub fn place(&self) -> &'a str {
        match self {
            Tagged::Device(d) => &d.place,
            Tagged::Cable(c) => &c.place,
        }
    }

    pub fn placements(&self) -> &'a [PlacementId] {
        match self {
            Tagged::Device(d) => &d.placements,
            Tagged::Cable(c) => &c.placements,
        }
    }
}

/// What the project keeps of a device besides its tag and its views: set by hand, not drawn on a sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceAttrs {
    /// supplied by others: checked for what is drawn, not ordered
    pub foreign: bool,
    /// options of its device type, by option key
    pub options: Vec<String>,
    /// add-ons mounted on it, by device type id, in the order they were mounted
    pub addons: Vec<String>,
    /// the carrier it is plugged into and the slot there
    pub seat: Option<(DeviceId, String)>,
}

impl DeviceAttrs {
    /// Is nothing set?
    pub fn is_empty(&self) -> bool {
        *self == DeviceAttrs::default()
    }

    /// Is option `key` chosen?
    pub fn has_option(&self, key: &str) -> bool {
        self.options.iter().any(|k| k.eq_ignore_ascii_case(key.trim()))
    }

    /// Chooses option `key` or takes it away; returns whether that changed anything. Choosing an option of a choice
    /// (`others`: the other keys of its choice) takes those away.
    pub fn set_option(&mut self, key: &str, on: bool, others: &[String]) -> bool {
        let key = key.trim();
        if self.has_option(key) == on {
            return false;
        }
        let gone = |k: &String| k.eq_ignore_ascii_case(key) || (on && others.iter().any(|o| o.eq_ignore_ascii_case(k)));
        self.options.retain(|k| !gone(k));
        if on {
            self.options.push(key.to_string());
        }
        true
    }

    /// Plugs the device into a slot of a carrier, or takes it out (`None`); returns whether that changed anything.
    pub fn set_seat(&mut self, at: Option<(DeviceId, &str)>) -> bool {
        let new = at.map(|(carrier, slot)| (carrier, slot.trim().to_string()));
        if self.seat == new {
            return false;
        }
        self.seat = new;
        true
    }
}

/// A placement as the project knows it, without loading the sheet.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacementInfo {
    pub id: PlacementId,
    /// the device it shows; none for cables, references, graphics and parts without a tag (e.g. terminals of a strip
    /// other than the first, which find the device through their main symbol)
    pub device: Option<DeviceId>,
    /// the cable it shows; none for everything else and for cores, which find it through their main symbol
    pub cable: Option<CableId>,
    /// sheet number
    pub page: i64,
    /// sheet and path as printed (`101.3`)
    pub location: String,
    pub class: Class,
    pub role: Role,
    /// letter of the kind (`K`, `M`, `B`, `X`), empty when none
    pub letter: String,
    /// id of the symbol in the library (`ETK003`), empty when none
    pub symbol: String,
    /// name of the symbol
    pub name: String,
    /// article (type), empty when none
    pub article: String,
    /// names of the pins, in the order of the symbol
    pub pins: Vec<String>,
    /// main symbol of a part symbol (contact → coil), target of a reference, placement in the circuit diagram of a
    /// principle symbol
    pub master: Option<PlacementId>,
    /// counterpart of a page reference (break → continuation)
    pub partner: Option<PlacementId>,
    /// slots for part symbols at the main symbol (contact mirror, channels): kind and the placement that takes it
    pub slots: Vec<(String, Option<PlacementId>)>,
    /// free texts of the symbol, by number (`1` = first), empty when none
    pub texts: Vec<(u8, String)>,
    /// card of a PLC channel row (the row belongs to its card overview)
    pub card: Option<PlacementId>,
    /// kind of a terminal; `None` for everything that is no terminal
    pub terminal: Option<Known<TerminalKind>>,
    /// attributes of a PLC channel (channel row or its box), or the signal a field device delivers or needs; `None` for
    /// everything else
    pub channel: Option<ChannelAttrs>,
}

impl PlacementInfo {
    /// Free text number `n` (from 1), empty when none.
    pub fn text(&self, n: u8) -> &str {
        self.texts.iter().find(|t| t.0 == n).map(|t| t.1.as_str()).unwrap_or("")
    }
}

/// All devices, cables and placements of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    devices: Vec<Device>,
    cables: Vec<Cable>,
    placements: Vec<PlacementInfo>,
    device_index: HashMap<DeviceId, usize>,
    cable_index: HashMap<CableId, usize>,
    placement_index: HashMap<PlacementId, usize>,
    /// placements per main symbol that refer to it
    parts: HashMap<PlacementId, Vec<PlacementId>>,
}

impl Devices {
    /// From devices, cables and placements; orders them by id and fills their `placements`.
    pub fn new(mut devices: Vec<Device>, mut cables: Vec<Cable>, mut placements: Vec<PlacementInfo>) -> Devices {
        devices.sort_by_key(|d| d.id);
        cables.sort_by_key(|c| c.id);
        placements.sort_by_key(|p| p.id);
        let device_index: HashMap<DeviceId, usize> = devices.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
        let cable_index: HashMap<CableId, usize> = cables.iter().enumerate().map(|(i, c)| (c.id, i)).collect();
        let placement_index = placements.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        devices.iter_mut().for_each(|d| d.placements.clear());
        cables.iter_mut().for_each(|c| c.placements.clear());
        let mut parts: HashMap<PlacementId, Vec<PlacementId>> = HashMap::new();
        for p in &placements {
            if let Some(i) = p.device.and_then(|d| device_index.get(&d)) {
                devices[*i].placements.push(p.id);
            }
            if let Some(i) = p.cable.and_then(|c| cable_index.get(&c)) {
                cables[*i].placements.push(p.id);
            }
            if let Some(m) = p.master.filter(|m| *m != p.id) {
                parts.entry(m).or_default().push(p.id);
            }
        }
        Devices { devices, cables, placements, device_index, cable_index, placement_index, parts }
    }

    /// Append an ordered delta of new records. Existing owners receive the new placement ids.
    /// Return false without modifying the index when ids require a rebuild.
    pub fn append_new(&mut self, delta: Devices) -> bool {
        if self.devices.last().zip(delta.devices.first()).is_some_and(|(a, b)| a.id >= b.id)
            || self.cables.last().zip(delta.cables.first()).is_some_and(|(a, b)| a.id >= b.id)
            || self.placements.last().zip(delta.placements.first()).is_some_and(|(a, b)| a.id >= b.id)
        {
            return false;
        }
        for mut device in delta.devices {
            device.placements.clear();
            self.device_index.insert(device.id, self.devices.len());
            self.devices.push(device);
        }
        for mut cable in delta.cables {
            cable.placements.clear();
            self.cable_index.insert(cable.id, self.cables.len());
            self.cables.push(cable);
        }
        for p in delta.placements {
            self.placement_index.insert(p.id, self.placements.len());
            if let Some(&i) = p.device.and_then(|id| self.device_index.get(&id)) {
                self.devices[i].placements.push(p.id);
            }
            if let Some(&i) = p.cable.and_then(|id| self.cable_index.get(&id)) {
                self.cables[i].placements.push(p.id);
            }
            if let Some(master) = p.master.filter(|id| *id != p.id) {
                self.parts.entry(master).or_default().push(p.id);
            }
            self.placements.push(p);
        }
        true
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
    }

    pub fn cables(&self) -> &[Cable] {
        &self.cables
    }

    pub fn cable(&self, id: CableId) -> Option<&Cable> {
        self.cable_index.get(&id).map(|i| &self.cables[*i])
    }

    /// The cable a placement shows: the cable symbol itself, or a core through its main symbol.
    pub fn cable_of(&self, id: PlacementId) -> Option<&Cable> {
        let p = self.placement(id)?;
        match p.cable {
            Some(c) => self.cable(c),
            None => p.master.filter(|m| *m != id).and_then(|m| self.placement(m)?.cable).and_then(|c| self.cable(c)),
        }
    }

    /// The placements of a cable: its symbol and its cores.
    pub fn placements_of_cable(&self, id: CableId) -> impl Iterator<Item = &PlacementInfo> {
        self.cable(id).into_iter().flat_map(|c| c.placements.iter()).filter_map(|p| self.placement(*p))
    }

    /// Cable by tag; prefix, spaces and case do not count.
    pub fn cable_by_tag(&self, tag: &str) -> Option<&Cable> {
        let want = norm_tag(tag);
        self.cables.iter().find(|c| norm_tag(&c.tag) == want)
    }

    /// The device or cable a placement shows.
    pub fn tagged_of(&self, id: PlacementId) -> Option<Tagged<'_>> {
        self.device_of(id).map(Tagged::Device).or_else(|| self.cable_of(id).map(Tagged::Cable))
    }

    /// The device or cable of `id`.
    pub fn tagged_by_id(&self, id: TagId) -> Option<Tagged<'_>> {
        match id {
            TagId::Device(d) => self.device(d).map(Tagged::Device),
            TagId::Cable(c) => self.cable(c).map(Tagged::Cable),
        }
    }

    /// The device or cable with this tag; prefix, spaces and case do not count.
    pub fn tagged_by_tag(&self, tag: &str) -> Option<Tagged<'_>> {
        self.by_tag(tag).map(Tagged::Device).or_else(|| self.cable_by_tag(tag).map(Tagged::Cable))
    }

    /// Every device and cable, devices first, each by id.
    pub fn tagged(&self) -> impl Iterator<Item = Tagged<'_>> {
        self.devices.iter().map(Tagged::Device).chain(self.cables.iter().map(Tagged::Cable))
    }

    pub fn placements(&self) -> &[PlacementInfo] {
        &self.placements
    }

    pub fn device(&self, id: DeviceId) -> Option<&Device> {
        self.device_index.get(&id).map(|i| &self.devices[*i])
    }

    pub fn placement(&self, id: PlacementId) -> Option<&PlacementInfo> {
        self.placement_index.get(&id).map(|i| &self.placements[*i])
    }

    /// The device a placement shows; without an own tag (further terminals of a strip, contact) the one of its main
    /// symbol.
    pub fn device_of(&self, id: PlacementId) -> Option<&Device> {
        let p = self.placement(id)?;
        match p.device {
            Some(d) => self.device(d),
            None => p.master.filter(|m| *m != id).and_then(|m| self.placement(m)?.device).and_then(|d| self.device(d)),
        }
    }

    /// The placements of a device.
    pub fn placements_of(&self, id: DeviceId) -> impl Iterator<Item = &PlacementInfo> {
        self.device(id).into_iter().flat_map(|d| d.placements.iter()).filter_map(|p| self.placement(*p))
    }

    /// The placements whose main symbol is `master`: contacts of a coil, further terminals of a strip, box in the
    /// principle schematic; by id.
    pub fn parts_of(&self, master: PlacementId) -> impl Iterator<Item = &PlacementInfo> {
        self.parts.get(&master).into_iter().flatten().filter_map(|p| self.placement(*p))
    }

    /// Device by tag; prefix (`-`, `=`, `+`), spaces and case do not count.
    pub fn by_tag(&self, tag: &str) -> Option<&Device> {
        let want = norm_tag(tag);
        self.devices.iter().find(|d| norm_tag(&d.tag) == want)
    }

    /// The placements on a sheet.
    pub fn on_page(&self, page: i64) -> impl Iterator<Item = &PlacementInfo> {
        self.placements.iter().filter(move |p| p.page == page)
    }
}

/// Tag compared without prefix and case: `-A1`, `a1` and `=A1` are the same.
pub fn norm_tag(tag: &str) -> String {
    tag.trim().trim_start_matches(['-', '=', '+']).to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pl(id: i64, device: Option<i64>, role: Role, master: Option<i64>, page: i64) -> PlacementInfo {
        PlacementInfo {
            id: PlacementId::from_i64(id),
            device: device.map(DeviceId::from_i64),
            cable: None,
            page,
            location: format!("{page}.1"),
            class: Class::Coil,
            role,
            letter: "K".into(),
            symbol: String::new(),
            name: String::new(),
            article: String::new(),
            pins: vec![],
            master: master.map(PlacementId::from_i64),
            partner: None,
            slots: vec![],
            texts: vec![(3, "L01.TF01".into())],
            card: None,
            terminal: None,
            channel: None,
        }
    }

    #[test]
    fn a_coil_with_its_contacts_and_a_box_in_the_principle_diagram() {
        let k1 = Device { id: DeviceId::from_i64(1), tag: "K1".into(), class: Class::Coil, plant: String::new(), place: String::new(), placements: vec![] };
        let p = PlacementId::from_i64;
        // coil on 101, contact on 102 (own tag), contact on 103 without, principle symbol on 100
        let d = Devices::new(
            vec![k1],
            vec![],
            vec![pl(30, Some(1), Role::Linked, Some(10), 100), pl(12, None, Role::Part, Some(10), 103), pl(10, Some(1), Role::Main, None, 101), pl(11, Some(1), Role::Part, Some(10), 102)],
        );
        assert_eq!(d.device(DeviceId::from_i64(1)).map(|x| x.placements.clone()), Some(vec![p(10), p(11), p(30)]));
        assert_eq!(d.device_of(p(12)).map(|x| x.tag.as_str()), Some("K1"), "a part symbol without tag finds the device through its main symbol");
        assert_eq!(d.parts_of(p(10)).map(|x| x.id).collect::<Vec<_>>(), vec![p(11), p(12), p(30)]);
        assert_eq!(d.by_tag(" -k1").map(|x| x.id), Some(DeviceId::from_i64(1)));
        assert_eq!(d.placements_of(DeviceId::from_i64(1)).map(|x| x.page).collect::<Vec<_>>(), vec![101, 102, 100]);
        assert_eq!(d.on_page(103).count(), 1);
        assert_eq!((d.placement(p(30)).map(|x| x.text(3)), d.placement(p(30)).map(|x| x.text(1))), (Some("L01.TF01"), Some("")));
        assert!(d.device_of(p(99)).is_none() && d.by_tag("K2").is_none());
    }

    #[test]
    fn a_cable_is_found_from_its_symbol_and_its_cores_but_is_no_device() {
        let w1 = Cable { id: CableId::from_i64(7), tag: "W1".into(), plant: String::new(), place: String::new(), attrs: CableAttrs::default(), cores: vec![], placements: vec![] };
        let w2 = Cable { id: CableId::from_i64(8), tag: "W2".into(), plant: String::new(), place: String::new(), attrs: CableAttrs::default(), cores: vec![], placements: vec![] };
        let p = PlacementId::from_i64;
        let mut symbol = pl(20, None, Role::Main, None, 101);
        symbol.cable = Some(CableId::from_i64(7));
        let core = pl(21, None, Role::Part, Some(20), 101);
        let d = Devices::new(vec![], vec![w2, w1], vec![core, symbol]);
        assert_eq!(d.cables().iter().map(|c| c.tag.as_str()).collect::<Vec<_>>(), vec!["W1", "W2"]);
        assert_eq!(d.cable_of(p(21)).map(|c| c.tag.as_str()), Some("W1"), "a core finds its cable through the cable symbol");
        assert!(d.device_of(p(20)).is_none() && d.device_of(p(21)).is_none());
        assert_eq!(d.tagged_of(p(21)).map(|t| t.tag()), Some("W1"));
        assert_eq!(d.cable(CableId::from_i64(7)).map(|c| c.placements.clone()), Some(vec![p(20)]));
        assert_eq!(d.tagged_by_tag("-w2").map(|t| t.tag()), Some("W2"), "a cable without a symbol is in the register");
        assert!(d.by_tag("W1").is_none());
        assert_eq!(d.tagged().count(), 2);
    }
}
