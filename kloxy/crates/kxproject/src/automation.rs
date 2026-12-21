//! The engineering model beside the schematic: aggregates of the plants, automation stations, bus segments and bus
//! devices, networks, consumers and field cables. A project holds what it is before anything is drawn; the schematic
//! is a view of it.

use crate::kinds::{Linked, ObjectId};
use crate::structure::join;
use crate::{Cabinet, Id, Location, Plant, Voltage};
use std::collections::BTreeMap;

choice! {
    /// How an aggregate reaches the automation station.
    Connection {
        /// each data point on a hardware channel
        #[default]
        Wired = "wired", "Konventionell verdrahtet";
        /// the data points are values of a bus device
        Bus = "bus", "Über Bus";
    }
}

/// An aggregate of a plant (`PU001 Umwälzpumpe` in `=H12`): what the schematic draws as a feeder and the principle
/// diagram as a symbol, and what its data points belong to.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Aggregate {
    pub plant: Id<Plant>,
    /// AKS code of the kind (`PU`)
    pub code: String,
    /// running number within plant and code, as written (`001`)
    pub number: String,
    pub name: String,
    /// key of the aggregate type in the company catalog; empty: unknown
    pub aggregate_type: String,
    /// version of the catalog entry when the project last looked at it
    pub type_seen: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub interface: Option<Box<kxcatalog::equipment::Interface>>,
    /// article number of the device the aggregate is built with
    pub article: String,
    #[serde(skip_serializing_if = "kxcatalog::identity::ArticleKey::is_empty")]
    pub article_key: kxcatalog::identity::ArticleKey,
    /// values of the parameters of the aggregate type (`drive` → `fu`); missing: the default of the type
    pub params: BTreeMap<String, String>,
    pub location: Option<Id<Location>>,
    pub connection: Connection,
}

impl Aggregate {
    /// Code and number (`PU001`).
    pub fn tag(&self) -> String {
        format!("{}{}", self.code, self.number)
    }
}

impl Linked for Aggregate {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.plant)];
        out.extend(self.location.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        join(&self.tag(), &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.code.trim().is_empty() && !self.number.trim().is_empty()).then(|| format!("{}/{}", self.plant.as_u32(), self.tag()))
    }
}

choice! {
    /// The medium of a communication port of a station or gateway.
    PortMedium {
        #[default]
        Rs485 = "rs485", "RS-485";
        MpBus = "mp-bus", "MP-Bus";
        MBus = "m-bus", "M-Bus";
        Ethernet = "ethernet", "Ethernet";
        Knx = "knx", "KNX";
        Dali = "dali", "DALI";
    }
}

/// A communication port of a station.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Port {
    /// name on the station (`COM1`, `X2`)
    pub name: String,
    pub medium: PortMedium,
}

/// An automation station: a PLC or DDC with its modules, the unit that reads and writes the data points of its
/// plants. The cards in its slots and the channels they carry are kept by the PLC project of the schematic that draws it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Station {
    /// Stable link to the drawn head. A sheet move or a new equipment tag keeps the same station.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cpu: Option<kxmodel::PlacementId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub schematic: Option<Id<crate::Schematic>>,
    pub cabinet: Option<Id<Cabinet>>,
    /// equipment designation, `-A1`
    pub tag: String,
    pub name: String,
    /// PLC family (`saia.pcd3`)
    pub family: String,
    /// order code of the CPU
    pub head: String,
    pub ports: Vec<Port>,
    /// BACnet device instance towards the building management; 0: none
    pub bacnet_device: u32,
}

impl Linked for Station {
    fn refs(&self) -> Vec<ObjectId> {
        self.cabinet.map(ObjectId::from).into_iter().chain(self.schematic.map(ObjectId::from)).collect()
    }

    fn name(&self) -> String {
        join(&self.tag, &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.tag.trim().is_empty()).then(|| format!("{}/{}", self.cabinet.map_or(0, |c| c.as_u32()), self.tag.trim()))
    }
}

choice! {
    /// The kind of a bus: the protocol its devices speak on a segment.
    BusKind {
        #[default]
        ModbusRtu = "modbus-rtu", "Modbus RTU";
        ModbusTcp = "modbus-tcp", "Modbus TCP";
        MpBus = "mp-bus", "MP-Bus";
        MBus = "m-bus", "M-Bus";
        Knx = "knx", "KNX";
        Dali = "dali", "DALI";
        BacnetMstp = "bacnet-mstp", "BACnet MS/TP";
        BacnetIp = "bacnet-ip", "BACnet IP";
        Ethernet = "ethernet", "Ethernet (weitere Protokolle)";
    }
}

impl BusKind {
    /// The medium a master needs for a segment of this kind.
    pub fn medium(self) -> PortMedium {
        match self {
            BusKind::ModbusRtu | BusKind::BacnetMstp => PortMedium::Rs485,
            BusKind::MpBus => PortMedium::MpBus,
            BusKind::MBus => PortMedium::MBus,
            BusKind::Knx => PortMedium::Knx,
            BusKind::Dali => PortMedium::Dali,
            BusKind::ModbusTcp | BusKind::BacnetIp | BusKind::Ethernet => PortMedium::Ethernet,
        }
    }
}

/// A segment of a bus: the cable from a port of a station or gateway along its devices in line order.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BusSegment {
    pub name: String,
    pub kind: BusKind,
    /// the station whose port feeds it; or the gateway (a bus device) that does
    pub master_station: Option<Id<Station>>,
    pub master_gateway: Option<Id<BusDevice>>,
    /// the port of the station or gateway
    pub port: String,
    /// termination at the first and at the last device
    pub terminated_first: bool,
    pub terminated_last: bool,
    /// the bus cable carries the supply of its devices (MP-Bus, M-Bus, DALI)
    pub supply_on_cable: bool,
    pub cable_type: String,
    pub length_m: Option<f64>,
}

impl Linked for BusSegment {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.master_station.map(ObjectId::from).into_iter().collect();
        out.extend(self.master_gateway.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        join(self.kind.label(), &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.name.trim().is_empty()).then(|| self.name.trim().to_string())
    }
}

/// A device on a bus: a frequency converter on Modbus, a damper drive on MP-Bus, a meter on M-Bus, a gateway or a
/// switch. Its data points are the values of its profile.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct BusDevice {
    pub name: String,
    /// the segment it sits on; none: not placed on a bus yet
    pub segment: Option<Id<BusSegment>>,
    /// place in the line of the segment, from 1; 0: not placed
    pub position: u32,
    /// address on the bus as the protocol writes it: Modbus unit id, MP-Bus address, M-Bus primary address, KNX
    /// individual address (`1.1.5`), DALI short address, IP address
    pub address: String,
    /// the aggregate it is the connection of
    pub aggregate: Option<Id<Aggregate>>,
    /// article number of the device
    pub article: String,
    /// key of the device profile that gives its values
    pub profile: String,
    pub network: Option<Id<Network>>,
}

impl Linked for BusDevice {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out: Vec<ObjectId> = self.segment.map(ObjectId::from).into_iter().collect();
        out.extend(self.aggregate.map(ObjectId::from));
        out.extend(self.network.map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        join(&self.address, &self.name)
    }
}

/// A network of Ethernet devices: subnet and VLAN.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Network {
    pub name: String,
    /// subnet with prefix length (`192.168.10.0/24`)
    pub subnet: String,
    pub vlan: Option<u16>,
    pub gateway: String,
    pub cabinet: Option<Id<Cabinet>>,
}

impl Linked for Network {
    fn refs(&self) -> Vec<ObjectId> {
        self.cabinet.map(ObjectId::from).into_iter().collect()
    }

    fn name(&self) -> String {
        join(&self.name, &self.subnet)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.name.trim().is_empty()).then(|| self.name.trim().to_string())
    }
}

choice! {
    /// How a motor is started; it decides the protection and the switching device.
    StartKind {
        #[default]
        Direct = "direct", "Direkt";
        StarDelta = "star-delta", "Stern-Dreieck";
        SoftStarter = "soft-starter", "Sanftanlauf";
        Converter = "converter", "Frequenzumrichter";
    }
}

/// What an aggregate draws from the supply: power, voltage and start, and the devices that follow from them. Values
/// the generator derives are written here, and what the planner sets stays.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Consumer {
    pub aggregate: Id<Aggregate>,
    pub power_kw: Option<f64>,
    pub voltage: Option<Voltage>,
    pub start: StartKind,
    /// article numbers of the protection device, the switching device and the cable; empty: not chosen
    pub protection: String,
    pub switching: String,
    pub cable: String,
}

impl Linked for Consumer {
    fn refs(&self) -> Vec<ObjectId> {
        vec![ObjectId::from(self.aggregate)]
    }

    fn name(&self) -> String {
        match self.power_kw {
            Some(p) => format!("{p} kW"),
            None => String::new(),
        }
    }

    fn unique_key(&self) -> Option<String> {
        Some(format!("aggregat {}", self.aggregate.as_u32()))
    }
}

/// One end of a field cable: the cabinet, aggregate or bus device it ends at and the terminal there.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct CableEnd {
    pub object: Option<ObjectId>,
    /// terminal or connection on that object (`-X1:3`)
    pub terminal: String,
}

/// A cable in the field: from a cabinet terminal to a field device, or from bus device to bus device.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct FieldCable {
    /// its number by the tag rule (`W12`)
    pub number: String,
    pub cable_type: String,
    pub from: CableEnd,
    pub to: CableEnd,
    pub length_m: Option<f64>,
}

impl Linked for FieldCable {
    fn refs(&self) -> Vec<ObjectId> {
        self.from.object.into_iter().chain(self.to.object).collect()
    }

    fn name(&self) -> String {
        join(&self.number, &self.cable_type)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.number.trim().is_empty()).then(|| self.number.trim().to_string())
    }
}

impl crate::Project {
    /// The plant of `code` that a schematic sees; one the project lacks is added (its delta goes to `deltas`).
    fn plant_for_code(&mut self, schematic: Option<Id<crate::Schematic>>, code: &str, deltas: &mut Vec<crate::Delta>) -> Result<Id<Plant>, crate::EditError> {
        use crate::{Edit, Object};
        if let Some(p) = self.plant_of(code, schematic) {
            return Ok(p);
        }
        let new = Plant { code: code.to_string(), schematic: self.plant_home(schematic), ..Plant::default() };
        let applied = self.apply(&Edit::Add(Object::Plant(new)))?;
        deltas.push(applied.delta);
        match applied.new {
            Some(ObjectId::Plant(p)) => Ok(p),
            _ => Err(crate::EditError::Broken(format!("Die Anlage {code} wurde nicht angelegt."))),
        }
    }

    /// The aggregates a schematic sees (those of the plants it sees) as its plant model has them: the id of each is the
    /// project's.
    pub fn aggregates_of(&self, schematic: Option<Id<crate::Schematic>>) -> Vec<kxmodel::Aggregate> {
        let plants: std::collections::BTreeMap<Id<Plant>, &Plant> = self.plants_of(schematic).collect();
        self.objects()
            .aggregates
            .iter()
            .filter_map(|(id, a)| {
                let plant = plants.get(&a.plant)?;
                Some(kxmodel::Aggregate {
                    id: id.as_u32(),
                    anl: kxmodel::plant_key(&plant.code),
                    code: a.code.clone(),
                    num: a.number.clone(),
                    name: a.name.clone(),
                    type_id: a.aggregate_type.clone(),
                    type_seen: a.type_seen,
                    product_id: (!a.article.is_empty()).then(|| a.article.clone()),
                    params: a.params.clone(),
                })
            })
            .collect()
    }

    /// Writes what a schematic changed in its plant model back: `before` is what [`Project::aggregates_of`] gave (and
    /// aggregates of an older file the schematic still keeps itself), `after` what it has now. An aggregate with the
    /// id of one of the project that is no longer there is deleted, one that changed is set (what only the project
    /// knows stays), every other is added. Plants go by code. Nothing is changed when one operation is refused.
    pub fn put_aggregates(&mut self, schematic: Option<Id<crate::Schematic>>, before: &[kxmodel::Aggregate], after: &[kxmodel::Aggregate]) -> Result<Vec<crate::Delta>, crate::EditError> {
        use crate::{Edit, Object};
        let backup = self.clone();
        let result = (|| {
            let mut deltas = Vec::new();
            let live = |p: &crate::Project, id: u32| p.objects().aggregates.get(Id::from_u32(id)).is_some();
            let gone: Vec<u32> = before.iter().filter(|b| live(self, b.id) && !after.iter().any(|a| a.id == b.id)).map(|b| b.id).collect();
            for id in gone {
                deltas.push(self.apply(&Edit::Remove(ObjectId::Aggregate(Id::from_u32(id))))?.delta);
            }
            for a in after {
                let known = before.iter().find(|b| b.id == a.id).filter(|_| live(self, a.id));
                let plant = self.plant_for_code(schematic, a.anl.trim().trim_start_matches('='), &mut deltas)?;
                let mut mine = Aggregate {
                    plant,
                    code: a.code.clone(),
                    number: a.num.clone(),
                    name: a.name.clone(),
                    aggregate_type: a.type_id.clone(),
                    type_seen: a.type_seen,
                    article: a.product_id.clone().unwrap_or_default(),
                    params: a.params.clone(),
                    ..Aggregate::default()
                };
                match known {
                    Some(b) if b == a => {}
                    Some(_) => {
                        let id = Id::from_u32(a.id);
                        let now = self.objects().aggregates.get(id).cloned().unwrap_or_default();
                        if mine.article == now.article {
                            mine.article_key = now.article_key.clone();
                            if mine.aggregate_type == now.aggregate_type && mine.type_seen == now.type_seen {
                                mine.interface = now.interface.clone();
                            }
                        }
                        mine.location = now.location;
                        mine.connection = now.connection;
                        if mine != now {
                            deltas.push(self.apply(&Edit::Set(ObjectId::Aggregate(id), Object::Aggregate(mine)))?.delta);
                        }
                    }
                    None => deltas.push(self.apply(&Edit::Add(Object::Aggregate(mine)))?.delta),
                }
            }
            Ok(deltas)
        })();
        if result.is_err() {
            *self = backup;
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bus_kind_says_the_medium_of_its_port() {
        assert_eq!(BusKind::ModbusRtu.medium(), PortMedium::Rs485);
        assert_eq!(BusKind::BacnetIp.medium(), PortMedium::Ethernet);
        assert_eq!(BusKind::MpBus.medium(), PortMedium::MpBus);
        for k in BusKind::ALL {
            assert_eq!(BusKind::from_code(k.code()), Some(*k));
        }
    }

    #[test]
    fn an_aggregate_is_named_by_its_tag() {
        let a = Aggregate { code: "PU".into(), number: "001".into(), name: "Umwälzpumpe".into(), ..Aggregate::default() };
        assert_eq!(a.tag(), "PU001");
        assert_eq!(a.name(), "PU001 Umwälzpumpe");
        assert_eq!(a.unique_key(), Some("0/PU001".into()));
    }
}
