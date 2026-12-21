//! Read-only projection for the symbol browser and agents. Only a placement can identify an actual device.

use crate::tools::SymInfo;
use kxmodel::{Class, FieldKind, Role};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Electrical,
    Principle,
    Cabinet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Meaning {
    pub device_class: &'static str,
    pub title: &'static str,
    pub role: Role,
    pub view: View,
}

impl Meaning {
    pub fn of(symbol: &SymInfo, principle: bool, cabinet: bool) -> Self {
        let (class, role) = kxmodel::kindcode::class_and_role(&symbol.kind);
        let (device_class, title) = match class {
            Class::Field(FieldKind::Motor) => ("motor", "Motoren"),
            Class::Field(FieldKind::Sensor) => ("sensor", "Sensoren"),
            Class::Field(FieldKind::Actuator) => ("actuator", "Stellantriebe"),
            Class::Field(FieldKind::Heater) => ("heater", "Heizungen und Leuchten"),
            Class::Terminal => ("terminal", "Klemmen"),
            Class::Cable => ("cable", "Kabel"),
            Class::Protection => ("protection", "Schutzgeräte"),
            Class::Coil => ("coil", "Spulen und Schütze"),
            Class::Switch => ("switch", "Schalter und Kontakte"),
            Class::PlcChannel => ("plc_channel", "SPS-Kanäle"),
            Class::PlcModule => ("plc_module", "SPS-Module"),
            Class::Break => ("break", "Abbruchstellen"),
            Class::Equipment => ("equipment", "Weitere Geräte"),
            Class::Other => ("other", "Weitere Symbole"),
        };
        let view = if cabinet {
            View::Cabinet
        } else if principle {
            View::Principle
        } else {
            View::Electrical
        };
        Self { device_class, title, role, view }
    }
}
