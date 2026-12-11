//! Devices of the project and their placements.
//!
//! A device (`Device`) is a tag in the project: `-K1` with place and plant. It appears in placements
//! (`PlacementInfo`) on one or more sheets: the coil in the circuit diagram, its contacts as part symbols, the box in
//! the principle schematic, the terminals of a strip. Cross references follow from it: who looks for the coil of a
//! contact asks `master`; who looks for all sheets of a device asks `placements_of`. What a placement shows on its sheet
//! (symbol, texts, pins with position) is in the model of the sheet (`crate::Placement`).

use crate::{CableAttrs, ChannelAttrs, Class, DeviceId, Known, PlacementId, Role, TerminalKind};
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
    /// the device it shows; none for references, graphics and parts without a tag (e.g. terminals of a strip other than
    /// the first, which find the device through their main symbol)
    pub device: Option<DeviceId>,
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
    /// attributes of a cable at its main symbol; `None` for cores and everything that is no cable
    pub cable: Option<CableAttrs>,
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

/// All devices and placements of a project.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Devices {
    devices: Vec<Device>,
    placements: Vec<PlacementInfo>,
    device_index: HashMap<DeviceId, usize>,
    placement_index: HashMap<PlacementId, usize>,
    /// placements per main symbol that refer to it
    parts: HashMap<PlacementId, Vec<PlacementId>>,
}

impl Devices {
    /// From devices and placements; orders both by id and fills `Device::placements`.
    pub fn new(mut devices: Vec<Device>, mut placements: Vec<PlacementInfo>) -> Devices {
        devices.sort_by_key(|d| d.id);
        placements.sort_by_key(|p| p.id);
        let device_index: HashMap<DeviceId, usize> = devices.iter().enumerate().map(|(i, d)| (d.id, i)).collect();
        let placement_index = placements.iter().enumerate().map(|(i, p)| (p.id, i)).collect();
        for d in devices.iter_mut() {
            d.placements.clear();
        }
        let mut parts: HashMap<PlacementId, Vec<PlacementId>> = HashMap::new();
        for p in &placements {
            if let Some(i) = p.device.and_then(|d| device_index.get(&d)) {
                devices[*i].placements.push(p.id);
            }
            if let Some(m) = p.master.filter(|m| *m != p.id) {
                parts.entry(m).or_default().push(p.id);
            }
        }
        Devices { devices, placements, device_index, placement_index, parts }
    }

    pub fn devices(&self) -> &[Device] {
        &self.devices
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
            cable: None,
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
}
