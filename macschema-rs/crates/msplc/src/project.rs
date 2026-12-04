//! Stations of a project as stored in the project file (sidecar): which CPU, which module holders,
//! which module in which slot, which channel carries which data point.
//!
//! Only identity is stored: module order codes, slot numbers, channel names, data point keys. Terminals,
//! signals and addresses always come from the catalog and [`crate::layout`].

use crate::signal::{IoClass, Signal};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PlcProject {
    #[serde(default)]
    pub stations: Vec<Station>,
}

/// One automation station: a CPU with its slots and holders, or one RIO module on a field bus.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Station {
    /// stable id within the project (never reused)
    pub id: u32,
    /// equipment designation, `-A1`
    pub tag: String,
    #[serde(default)]
    pub name: String,
    /// `saia.pcd3`
    pub family: String,
    /// order code of the CPU or of the RIO module
    pub head: String,
    /// module holders in order after the CPU
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub holders: Vec<String>,
    /// bus address (E-Line RIO, S-Bus/Modbus)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bus_addr: Option<u16>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub modules: Vec<Placed>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub uses: Vec<ChannelUse>,
    /// settings of channels of the head itself (RIO), channel → option
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub head_config: BTreeMap<String, String>,
    /// settings of the head itself (RIO: protocol, termination)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub head_settings: BTreeMap<String, String>,    /// symbol in the schematic that is this station (Sym record; RIO: the module's overview). The drawing is the
    /// truth for the designation: the tag follows the symbol.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sym: Option<i64>,
}

/// A module in a slot.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Placed {
    pub slot: u16,
    pub typ: String,
    /// own designation of the module (`-A1.2`); empty: station tag + `.` + slot
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub tag: String,
    /// channel → setting (`E3` → `T`)
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub config: BTreeMap<String, String>,
    /// settings of the module (termination switch, option module on a port …): key → value
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub settings: BTreeMap<String, String>,    /// card overview in the schematic that is this module (Sym record); its designation is the module's tag
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sym: Option<i64>,
}

/// A data point on a channel.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ChannelUse {
    /// slot of the module; RIO stations use slot 0 for the head
    pub slot: u16,
    pub channel: String,
    /// data point key (`L01.TF21.X01`) or, without plant model, the device designation
    pub dp: String,
    /// field device (AKS or equipment designation) as shown in lists
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub device: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub class: Option<IoClass>,
    /// signal of the field device (from its article)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signal: Option<Signal>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub text: String,
}

impl PlcProject {
    pub fn station(&self, id: u32) -> Option<&Station> {
        self.stations.iter().find(|s| s.id == id)
    }

    pub fn station_mut(&mut self, id: u32) -> Option<&mut Station> {
        self.stations.iter_mut().find(|s| s.id == id)
    }

    pub fn station_by_tag(&self, tag: &str) -> Option<&Station> {
        let t = norm(tag);
        self.stations.iter().find(|s| norm(&s.tag) == t)
    }

    /// Next unused station id.
    pub fn next_id(&self) -> u32 {
        self.stations.iter().map(|s| s.id).max().unwrap_or(0) + 1
    }

    /// Next free designation `-A<n>`.
    pub fn next_tag(&self) -> String {
        (1..).map(|n| format!("-A{n}")).find(|t| self.station_by_tag(t).is_none()).expect("unendliche Folge")
    }

    /// Where a data point sits: (station id, slot, channel).
    pub fn find_dp(&self, dp: &str) -> Vec<(u32, u16, &str)> {
        let mut out = Vec::new();
        for s in &self.stations {
            for u in &s.uses {
                if u.dp == dp {
                    out.push((s.id, u.slot, u.channel.as_str()));
                }
            }
        }
        out
    }
}

impl Station {
    pub fn module_at(&self, slot: u16) -> Option<&Placed> {
        self.modules.iter().find(|m| m.slot == slot)
    }

    pub fn module_at_mut(&mut self, slot: u16) -> Option<&mut Placed> {
        self.modules.iter_mut().find(|m| m.slot == slot)
    }

    /// Designation of a module: its own or `<station>.<slot>`.
    pub fn module_tag(&self, slot: u16) -> String {
        match self.module_at(slot) {
            Some(p) if !p.tag.is_empty() => p.tag.clone(),
            _ => format!("{}.{}", self.tag, slot),
        }
    }

    pub fn uses_of(&self, slot: u16, channel: &str) -> Vec<&ChannelUse> {
        self.uses.iter().filter(|u| u.slot == slot && u.channel.eq_ignore_ascii_case(channel)).collect()
    }

    /// Module settings of a slot (or of the head for RIO stations).
    pub fn settings_of(&self, slot: u16, rio: bool) -> Option<&BTreeMap<String, String>> {
        if rio {
            Some(&self.head_settings)
        } else {
            self.module_at(slot).map(|m| &m.settings)
        }
    }

    /// Setting of a channel: from the placed module, or of the head for RIO stations.
    pub fn config_of(&self, slot: u16, channel: &str, rio: bool) -> Option<&str> {
        let map = if rio { Some(&self.head_config) } else { self.module_at(slot).map(|m| &m.config) };
        map.and_then(|m| m.iter().find(|(k, _)| k.eq_ignore_ascii_case(channel)).map(|(_, v)| v.as_str()))
    }
}

fn norm(t: &str) -> String {
    t.trim().trim_start_matches('-').to_ascii_uppercase()
}

impl PlcProject {
    /// Nothing configured (the project file then leaves the field out).
    pub fn is_empty(&self) -> bool {
        self.stations.is_empty()
    }
}
