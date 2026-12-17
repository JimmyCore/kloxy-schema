//! Device profiles: the values a device on a bus gives, in the terms of its protocol (Modbus register, MP-Bus value,
//! M-Bus record, KNX group object, BACnet object). An article names its profile; an aggregate that reaches the
//! station over a bus gets its data points from the profile where the aggregate type's template has a point of the
//! same key.

use crate::model::{Entry, Function, Meta};
use serde::{Deserialize, Serialize};

/// One value of a device.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProfileValue {
    /// what the value is, as the data point template of the aggregate type names it (`run`, `fault`, `speed`)
    pub key: String,
    pub function: Function,
    pub text: String,
    /// where it is on the device: register (`40001`), object, group object
    pub address: String,
    /// `uint16`, `float32` …
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub data_type: String,
    /// scaling or unit (`0.1 K`, `x10`)
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub scale: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeviceProfile {
    #[serde(flatten)]
    pub meta: Meta,
    pub name: String,
    /// the bus kind it speaks, as the project names it (`modbus-rtu`, `mp-bus`)
    pub bus: String,
    #[serde(default)]
    pub values: Vec<ProfileValue>,
    /// what the device takes from the bus supply in mA; 0: nothing or not known
    #[serde(default, skip_serializing_if = "is_zero")]
    pub supply_ma: u32,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

fn is_zero(n: &u32) -> bool {
    *n == 0
}

impl Entry for DeviceProfile {
    const DIR: &'static str = "geraeteprofile";
    const KIND: &'static str = "geraeteprofil";
    fn meta(&self) -> &Meta {
        &self.meta
    }
    fn meta_mut(&mut self) -> &mut Meta {
        &mut self.meta
    }
}

impl DeviceProfile {
    /// The value of `key`.
    pub fn value(&self, key: &str) -> Option<&ProfileValue> {
        self.values.iter().find(|v| v.key == key)
    }
}
