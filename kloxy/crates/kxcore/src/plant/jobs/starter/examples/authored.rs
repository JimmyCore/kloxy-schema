//! Resolve the supported drawing roles against the host-selected project.
use super::*;
use kxproject::planning::{Kind, Property, Status, Value as Fact};
use std::collections::BTreeSet;

#[derive(serde::Deserialize, serde::Serialize, Clone, Copy)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Family {
    Ventilation,
    Cooling,
    Rooms,
    Combined,
}

impl Family {
    pub(super) fn groups(self) -> &'static [Assembly] {
        match self {
            Self::Ventilation => &[AIR],
            Self::Cooling => &[COLD],
            Self::Rooms => &[ROOMS],
            Self::Combined => &[HOT, SUPPLY],
        }
    }
}

#[derive(Default)]
pub(super) struct Inputs {
    pub names: BTreeMap<String, String>,
    pub signals: BTreeMap<String, String>,
    pub room: Option<(u32, String)>,
}

pub(super) fn resolve(project: &kxproject::Project, family: Family) -> Result<Inputs, String> {
    let plan = project.planning();
    let mut used = BTreeSet::new();
    let mut inputs = Inputs::default();
    let mut row = |id: &str, kind: Kind, parent: Option<&str>| {
        let item = plan.items().get(id).ok_or_else(|| format!("{id} fehlt."))?;
        if item.kind != kind
            || item.parent.as_deref() != parent
            || item.binding.is_some()
            || (kind != Kind::RoomType && item.quantity.unwrap_or(1) != 1)
            || item.fields.values().any(|d| d.deferred || !d.alternatives.is_empty() || !matches!(d.status, Status::Proposed | Status::Confirmed))
        {
            return Err(format!("{id} ist nicht eindeutig."));
        }
        used.insert(id.to_owned());
        inputs.names.insert(id.into(), item.name.clone());
        Ok(item)
    };
    for g in family.groups() {
        if g.code == "R01" {
            let rooms = row(g.code, Kind::RoomType, None)?;
            let count = rooms.quantity.filter(|n| *n >= 2).ok_or("Raumanzahl fehlt.")?;
            let mut exceptions = plan.items().iter().filter(|(_, v)| v.parent.as_deref() == Some(g.code));
            let (key, _) = exceptions.next().ok_or("Raumausnahme fehlt.")?;
            if exceptions.next().is_some() {
                return Err("Raumzuordnung prüfen.".into());
            }
            let exception = row(key, Kind::Room, Some(g.code))?;
            let enabled = |key| rooms.fields.get(&key).and_then(|d| d.selected.value.as_ref()) == Some(&Fact::Flag(true));
            if ![Property::Heating, Property::Ventilation, Property::Cooling].into_iter().all(enabled)
                || !matches!(rooms.fields.get(&Property::Sensor).and_then(|d|d.selected.value.as_ref()),Some(Fact::Text(s)) if s=="CO₂"||s=="CO2")
                || exception.fields.len() != 1
                || exception.fields.get(&Property::Cooling).and_then(|d| d.selected.value.as_ref()) != Some(&Fact::Flag(false))
            {
                return Err("Raumfunktionen prüfen.".into());
            }
            inputs.room = Some((count, exception.name.clone()));
            continue;
        }
        let plant = row(g.code, Kind::Plant, None)?;
        let medium = match g.code {
            "K01" => "Kaltwasser",
            "H02" => "Heizwasser",
            _ => "Luft",
        };
        if !matches!(plant.fields.get(&Property::Medium).and_then(|d|d.selected.value.as_ref()),Some(Fact::Text(s)) if s==medium) {
            return Err(format!("Medium für {} prüfen.", g.code));
        }
        for d in g.devices {
            let kind = match d.part {
                Fan => Kind::Fan,
                Pump => Kind::Pump,
                Valve => Kind::Valve,
                Damper => Kind::Damper,
                Sensor => Kind::Sensor,
                Room => return Err("Raumtyp prüfen.".into()),
            };
            let item = row(d.source, kind, Some(g.code))?;
            let actuator = matches!(d.part, Valve | Damper);
            let property = if actuator { Property::Actuation } else { Property::Communication };
            let Some(Fact::Text(signal)) = item.fields.get(&property).and_then(|d| d.selected.value.as_ref()) else {
                return Err(format!("Schnittstelle für {} fehlt.", d.source));
            };
            if actuator {
                if !matches!(signal.as_str(), "0-10V" | "2-10V") {
                    return Err("Stellsignal nicht unterstützt.".into());
                }
                inputs.signals.insert(d.source.into(), signal.clone());
            } else if signal != if matches!(d.part, Pump) { "bus" } else { "wired" } {
                return Err(format!("Anbindung für {} prüfen.", d.source));
            }
        }
    }
    if used.len() != plan.items().len() {
        return Err("Weitere Anforderungen vorhanden.".into());
    }
    Ok(inputs)
}
