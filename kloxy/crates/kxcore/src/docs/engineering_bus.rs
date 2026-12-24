//! Buses of the project: what breaks the limits of a bus kind, and addresses given by rule.

use crate::base::settings::GENERATION_BUS_RULES;
use crate::plant::principle::catalog_dir;
use crate::workspace::Document;
use kxproject::bus::{AddressRow, BusFinding, ValueRow};
use kxproject::BusKind;
use kxproject::ObjectId;

impl Document {
    /// What breaks the limits of the buses of the project.
    pub fn engineering_bus_check(&self) -> Result<Vec<BusFinding>, String> {
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        Ok(project.bus_check(&kxcatalog::store::company(&catalog_dir()), &GENERATION_BUS_RULES.value_in(self)))
    }

    /// Gives the devices of a segment the addresses and places they lack; what is set stays. One undo step.
    pub fn engineering_bus_assign(&mut self, segment: ObjectId) -> Result<String, String> {
        self.engineering_bus_order(segment, false)
    }

    pub fn engineering_segments(&self) -> Vec<(ObjectId, String)> {
        let Some(p) = self.objects_project() else { return Vec::new() };
        p.objects()
            .bus_segments
            .iter()
            .map(|(id, _)| {
                let key = ObjectId::BusSegment(id);
                (key, p.label(key))
            })
            .collect()
    }

    pub fn engineering_bus_order(&mut self, segment: ObjectId, renumber: bool) -> Result<String, String> {
        let ObjectId::BusSegment(id) = segment else { return Err(format!("{} ist kein Bussegment.", segment.code())) };
        let rules = GENERATION_BUS_RULES.value_in(self);
        self.objects_commit(|p, _| {
            let deltas = p.bus_order(id, &rules, renumber)?;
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
        Ok(project.value_list(&kxcatalog::store::company(&catalog_dir()), kind))
    }
}

impl Document {
    /// Reserve a fresh directory before writing any files. Keep unfinished output visibly separate.
    pub fn engineering_bundle(&mut self, parent: &std::path::Path) -> Result<std::path::PathBuf, String> {
        self.engineering_run_bundle(parent, None)
    }

    pub fn engineering_run_bundle(&mut self, parent: &std::path::Path, run: Option<&crate::insert::ProjectRun>) -> Result<std::path::PathBuf, String> {
        use std::fs;
        let mut number = 1;
        let dir = loop {
            let dir = parent.join(format!("Projektlisten-{number}"));
            match fs::create_dir(&dir) {
                Ok(()) => break dir,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => number += 1,
                Err(e) => return Err(e.to_string()),
            }
        };
        let marker = dir.join("Unvollständig.txt");
        fs::write(&marker, "Export nicht abgeschlossen").map_err(|e| e.to_string())?;
        for kind in ["klemmen", "kabel", "stueck", "datenpunkte"] {
            self.list_export_csv(kind, &dir.join(format!("{kind}.csv")))?;
        }
        self.engineering_export(&dir.join("Anlagen.xlsx"), None)?;
        let differences = self.engineering_comparison()?;
        fs::write(dir.join("Vergleich.txt"), differences.join("\r\n")).map_err(|e| e.to_string())?;
        let mut addresses = String::from("Segment;Bus;Position;Gerät;Adresse;Aggregat;Netz\r\n");
        for a in self.engineering_address_list()? {
            line(&mut addresses, &[&a.segment, &a.kind, &a.position.to_string(), &a.device, &a.address, &a.aggregate, &a.network]);
        }
        let mut bus = String::from("Segment;Gerät;Adresse;Wert;Text;Register;Datentyp;Skalierung\r\n");
        for v in self.engineering_value_list(None)? {
            line(&mut bus, &[&v.segment, &v.device, &v.address, &v.key, &v.text, &v.register, &v.data_type, &v.scale]);
        }
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        let t = project.objects();
        let mut ip = String::from("Netz;Subnetz;VLAN;Gateway;Gerät;Adresse\r\n");
        for (_, device) in t.bus_devices.iter() {
            let net = device.network.and_then(|id| t.networks.get(id));
            let ethernet = device.segment.and_then(|id| t.bus_segments.get(id)).is_some_and(|s| s.kind.medium() == kxproject::PortMedium::Ethernet);
            if !ethernet && net.is_none() {
                continue;
            }
            line(
                &mut ip,
                &[
                    net.map_or("", |n| &n.name),
                    net.map_or("", |n| &n.subnet),
                    &net.and_then(|n| n.vlan).map(|v| v.to_string()).unwrap_or_default(),
                    net.map_or("", |n| &n.gateway),
                    &device.name,
                    &device.address,
                ],
            );
        }
        // The drawn cable list does not include project-only field connections.
        if t.field_cables.iter().next().is_some() || t.cabinets.iter().next().is_some() {
            let cabinets = t.cabinets.iter().map(|(id, c)| serde_json::json!({"id":kxproject::ObjectId::Cabinet(id),"name":c.name,"location":c.location,"sections":c.sections})).collect::<Vec<_>>();
            let mut cables = t.field_cables.iter().map(|(_, c)| c).collect::<Vec<_>>();
            cables.sort_by_key(|c| &c.number);
            let schedule = serde_json::json!({"version":1,"cabinets":cabinets,"cables":cables});
            fs::write(dir.join("Feldanschlüsse.json"), serde_json::to_vec_pretty(&schedule).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        let (ede, gaps) = ede_tables(&project, None)?;
        for (name, text) in [("IP", ip), ("Adressen", addresses), ("Buswerte", bus), ("EDE", ede), ("EDE-offen", gaps)] {
            fs::write(dir.join(format!("{name}.csv")), text).map_err(|e| e.to_string())?;
        }
        if let Some(run) = run {
            fs::write(dir.join("Generierung.json"), serde_json::to_vec_pretty(run).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
        }
        fs::remove_file(marker).map_err(|e| e.to_string())?;
        Ok(dir)
    }
}

fn line(out: &mut String, cells: &[&str]) {
    out.push_str(&cells.iter().map(|s| kxcatalog::pricelist::csv_field(s)).collect::<Vec<_>>().join(";"));
    out.push_str("\r\n");
}
pub(super) fn ede_tables(project: &kxproject::Project, plant_id: Option<kxproject::Id<kxproject::Plant>>) -> Result<(String, String), String> {
    let t = project.objects();
    let mut ede = String::from("#keyname;device obj.-instance;object-name;object-type;object-instance;description\r\n");
    let mut gaps = String::from("Datenpunkt;Grund\r\n");
    for (_, d) in t.data_points.iter().filter(|(_, d)| plant_id.is_none_or(|id| id == d.plant)) {
        let ty = match d.bacnet.code() {
            "AI" => "0",
            "AO" => "1",
            "AV" => "2",
            "BI" => "3",
            "BO" => "4",
            "BV" => "5",
            "MI" => "13",
            "MO" => "14",
            "MV" => "19",
            _ => continue,
        };
        let plant = t.plants.get(d.plant).ok_or("Anlage des Datenpunkts fehlt.")?;
        let key = d.key(&plant.code);
        let device = plant.station.and_then(|s| t.stations.get(s)).map_or(0, |s| s.bacnet_device);
        if device == 0 || d.bacnet_instance == 0 {
            line(&mut gaps, &[&key, "Geräte- oder Objektinstanz fehlt"]);
            continue;
        }
        line(&mut ede, &[&key, &device.to_string(), &key, ty, &d.bacnet_instance.to_string(), &d.text]);
    }
    Ok((ede, gaps))
}
