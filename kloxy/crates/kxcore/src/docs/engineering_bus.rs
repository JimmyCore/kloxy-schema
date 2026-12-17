//! Buses of the project: what breaks the limits of a bus kind, and addresses given by rule.

use crate::base::settings::GENERATION_BUS_RULES;
use crate::plant::principle::catalog_dir;
use crate::workspace::Document;
use kxcatalog::Catalog;
use kxproject::bus::{AddressRow, BusFinding, ValueRow};
use kxproject::BusKind;
use kxproject::ObjectId;

impl Document {
    /// What breaks the limits of the buses of the project.
    pub fn engineering_bus_check(&self) -> Result<Vec<BusFinding>, String> {
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        Ok(project.bus_check(&Catalog::open(&catalog_dir()), &GENERATION_BUS_RULES.value_in(self)))
    }

    /// Gives the devices of a segment the addresses and places they lack; what is set stays. One undo step.
    pub fn engineering_bus_assign(&mut self, segment: ObjectId) -> Result<String, String> {
        let ObjectId::BusSegment(id) = segment else { return Err(format!("{} ist kein Bussegment.", segment.code())) };
        let rules = GENERATION_BUS_RULES.value_in(self);
        self.objects_commit(|p, _| {
            let deltas = p.bus_assign(id, &rules)?;
            let message =
                if deltas.is_empty() { "Alle Geräte haben schon eine Adresse und eine Stelle.".to_string() } else { format!("{} Geräte haben eine Adresse und eine Stelle bekommen.", deltas.len()) };
            Ok((deltas, message))
        })
    }

    /// The address list: every bus device in its segment, in the order of the line.
    pub fn engineering_address_list(&self) -> Result<Vec<AddressRow>, String> {
        Ok(self.objects_project().ok_or("Kein Schema geöffnet.")?.address_list())
    }

    /// The values of the bus devices as their profiles give them (Modbus registers, MP-Bus values …); `kind` limits it
    /// to one bus kind (`modbus-rtu`).
    pub fn engineering_value_list(&self, kind: Option<&str>) -> Result<Vec<ValueRow>, String> {
        let kind = match kind.map(str::trim).filter(|k| !k.is_empty()) {
            Some(k) => Some(BusKind::from_code(k).ok_or_else(|| format!("Die Busart «{k}» gibt es nicht."))?),
            None => None,
        };
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        Ok(project.value_list(&Catalog::open(&catalog_dir()), kind))
    }
}
