//! The plant model of a project: which aggregates a project has (`=H12 PU001 Heizgruppenpumpe`) and which text groups,
//! data point marks and reference texts the principle diagram carries for them.
//!
//! The model keeps only the **identity** of an aggregate: plant, AKS code, number, name, the link to the catalog and its
//! own parameter values. *Where* it appears in the schematic is never stored; it is looked up from the column titles.
//! A number, once given, is never given again (the model remembers it, also for removed ones). Text groups and marks are
//! ordinary texts and shapes on the sheet; the records only say which symbol they belong to and what was written last.
//!
//! The model is a record of the project: a kloxy project keeps it in `plant.json`, an EWF project in the file next to
//! it (`<Name>.kx.json`). Everything that needs the catalog is in `kxsdk::api::plant::aggregates`.

use crate::{DeviceId, PlacementId};
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PlantModel {
    /// the id the next aggregate gets
    #[cfg_attr(feature = "serde", serde(default))]
    pub next_id: u32,
    #[cfg_attr(feature = "serde", serde(default))]
    pub aggregates: Vec<Aggregate>,
    /// numbers handed out and later removed: never reused (`"H12/PU/003"`)
    #[cfg_attr(feature = "serde", serde(default))]
    pub retired: Vec<String>,
    /// text groups at principle symbols
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub princ_labels: Vec<PrincipleLabel>,
    /// data point marks at principle symbols
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub dp_marks: Vec<DpMarks>,
    /// reference texts at the electrical device into the principle diagram ("/3.4")
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Vec::is_empty"))]
    pub elec_refs: Vec<PrincipleLabel>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct Aggregate {
    pub id: u32,
    /// plant without `=`
    pub anl: String,
    /// AKS code (`PU`)
    pub code: String,
    /// running number within plant and code, as written (`001`)
    pub num: String,
    pub name: String,
    /// catalog entry; empty = unknown (read from a schema without a matching catalog type)
    #[cfg_attr(feature = "serde", serde(default))]
    pub type_id: String,
    /// version of the catalog entry when the project last looked at it
    #[cfg_attr(feature = "serde", serde(default))]
    pub type_seen: u32,
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub product_id: Option<String>,
    /// values of the catalog parameters (`drive` → `fu`); missing = catalog default
    #[cfg_attr(feature = "serde", serde(default))]
    pub params: BTreeMap<String, String>,
}

/// One line of a text group. `text` empty = there is no text object (yet).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct LineRec {
    /// what was written last
    pub text: String,
    /// what was written before (an undo brings it back)
    #[cfg_attr(feature = "serde", serde(default))]
    pub prev: String,
    /// lower left corner of the text relative to the symbol origin, in 0.1 pt
    pub rel: [i64; 2],
    /// text size in 0.1 pt
    pub size: i64,
}

/// The text group at a principle symbol: the lines beside a pump, valve or sensor.
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct PrincipleLabel {
    pub page: i64,
    /// the placement of the symbol
    pub sym: PlacementId,
    /// the AKS of the aggregate (`L01.TF21`); in the reference texts at an electrical device the key of that device
    pub aks: String,
    /// the linked electrical device when the link does not go through the AKS (sensor "-B7" without AKS). The record stays
    /// the same on renaming: -B7 becomes -B12 and the link holds
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "Option::is_none"))]
    pub ken: Option<DeviceId>,
    /// native link: the symbol is a part symbol of the device; tag, location, type and AKS show its own fields. The record
    /// has no lines; it only says that the reference into the principle diagram stands at the device
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "std::ops::Not::not"))]
    pub native: bool,
    /// name of the template the group was made with (empty: the first one)
    #[cfg_attr(feature = "serde", serde(default, skip_serializing_if = "String::is_empty"))]
    pub template: String,
    /// the symbol origin when the group was last put in order, in 0.1 pt
    pub at: [i64; 2],
    pub lines: Vec<LineRec>,
}

/// The data point marks of one symbol: one small oval with the code for every target data point of the aggregate.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
pub struct DpMarks {
    pub page: i64,
    /// the placement of the symbol
    pub sym: PlacementId,
    pub aks: String,
    /// where the symbol was when the marks were made (to see that it moved), in 1/100 pt
    pub at: [i64; 2],
    /// the codes shown, in order
    pub codes: Vec<String>,
    /// the frame of the symbol the marks were made for, relative to its insertion point, in 1/100 pt (zero: the frame as
    /// it is now). A turned symbol has another frame: the marks are made again around it
    #[cfg_attr(feature = "serde", serde(default))]
    pub frame: [i64; 4],
}

impl Aggregate {
    /// `PU001`
    pub fn tag(&self) -> String {
        format!("{}{}", self.code, self.num)
    }

    /// Column title in the schema: `PU001 Pumpe`
    pub fn title(&self) -> String {
        format!("{} {}", self.tag(), self.name).trim().to_string()
    }
}

impl PlantModel {
    /// Has the model nothing in it?
    pub fn is_empty(&self) -> bool {
        *self == PlantModel::default()
    }

    pub fn get(&self, id: u32) -> Option<&Aggregate> {
        self.aggregates.iter().find(|a| a.id == id)
    }

    pub fn get_mut(&mut self, id: u32) -> Option<&mut Aggregate> {
        self.aggregates.iter_mut().find(|a| a.id == id)
    }

    pub fn find_tag(&self, anl: &str, tag: &str) -> Option<&Aggregate> {
        let anl = plant_key(anl);
        self.aggregates.iter().find(|a| a.anl == anl && a.tag() == tag)
    }

    pub fn of_plant<'a>(&'a self, anl: &str) -> impl Iterator<Item = &'a Aggregate> {
        let anl = plant_key(anl);
        self.aggregates.iter().filter(move |a| a.anl == anl)
    }

    /// Next free number for `code` in a plant: above everything in the model, everything ever handed out and every tag
    /// already in the schema (`schema_tags`: `["PU001", …]`).
    pub fn next_num(&self, anl: &str, code: &str, schema_tags: &[String]) -> String {
        let anl = plant_key(anl);
        let digits = |s: &str| -> Option<u32> { s.strip_prefix(code).filter(|r| !r.is_empty() && r.chars().all(|c| c.is_ascii_digit())).and_then(|r| r.parse().ok()) };
        let mut max = 0;
        for a in self.aggregates.iter().filter(|a| a.anl == anl && a.code == code) {
            max = max.max(a.num.parse::<u32>().unwrap_or(0));
        }
        for r in &self.retired {
            if let Some(rest) = r.strip_prefix(&format!("{anl}/{code}/")) {
                max = max.max(rest.parse::<u32>().unwrap_or(0));
            }
        }
        for t in schema_tags {
            if let Some(n) = digits(t) {
                max = max.max(n);
            }
        }
        format!("{:03}", max + 1)
    }

    /// Adds an aggregate with a number the person chose (the dialog's "Nummer" field).
    /// `type_id` empty = no catalog type (older list of the editor). Returns `None` when the tag is taken.
    #[allow(clippy::too_many_arguments)]
    pub fn add_numbered(&mut self, anl: &str, code: &str, num: &str, name: &str, type_id: &str, type_seen: u32, params: BTreeMap<String, String>) -> Option<u32> {
        if self.find_tag(anl, &format!("{code}{num}")).is_some() {
            return None;
        }
        Some(self.insert(anl, code, num, name, type_id, type_seen, params))
    }

    /// Adds an aggregate whose tag the caller has checked. Returns its id.
    #[allow(clippy::too_many_arguments)]
    pub fn insert(&mut self, anl: &str, code: &str, num: &str, name: &str, type_id: &str, type_seen: u32, params: BTreeMap<String, String>) -> u32 {
        self.next_id += 1;
        // ids of an older file that was edited by hand must not collide
        while self.aggregates.iter().any(|a| a.id == self.next_id) {
            self.next_id += 1;
        }
        let id = self.next_id;
        self.aggregates.push(Aggregate { id, anl: plant_key(anl), code: code.into(), num: num.into(), name: name.trim().into(), type_id: type_id.into(), type_seen, product_id: None, params });
        id
    }

    /// Removes an aggregate from the model. Its number stays reserved. The schema is not touched.
    pub fn remove(&mut self, id: u32) -> Option<Aggregate> {
        let i = self.aggregates.iter().position(|a| a.id == id)?;
        let a = self.aggregates.remove(i);
        self.retired.push(format!("{}/{}/{}", a.anl, a.code, a.num));
        Some(a)
    }
}

/// Plant as the model keeps it: without `=` and blanks.
pub fn plant_key(anl: &str) -> String {
    anl.trim().trim_start_matches('=').trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pump(m: &mut PlantModel, anl: &str, name: &str) -> u32 {
        let num = m.next_num(anl, "PU", &[]);
        m.insert(anl, "PU", &num, name, "aggr.pu", 1, BTreeMap::new())
    }

    #[test]
    fn numbers_run_per_plant_and_code_and_are_never_reused() {
        let mut m = PlantModel::default();
        let a = pump(&mut m, "H12", "Pumpe 1");
        let b = pump(&mut m, "H12", "Pumpe 2");
        let c = pump(&mut m, "H13", "Pumpe 1");
        assert_eq!((m.get(a).unwrap().tag(), m.get(b).unwrap().tag(), m.get(c).unwrap().tag()), ("PU001".into(), "PU002".into(), "PU001".into()));
        m.remove(b).unwrap();
        assert_eq!(m.next_num("H12", "PU", &[]), "003");
        assert_eq!(m.next_num("H12", "PU", &["PU007".into(), "VE009".into(), "PUxx".into()]), "008");
        assert_eq!(m.next_num("H12", "VE", &[]), "001");
    }

    #[test]
    fn a_chosen_number_is_refused_when_taken_and_the_equal_sign_is_ignored() {
        let mut m = PlantModel::default();
        let id = m.add_numbered("=H12", "PU", "005", "Pumpe", "aggr.pu", 1, BTreeMap::new()).unwrap();
        assert_eq!(m.get(id).unwrap().title(), "PU005 Pumpe");
        assert_eq!(m.add_numbered("H12", "PU", "005", "doppelt", "", 0, BTreeMap::new()), None);
        assert!(m.find_tag(" =H12 ", "PU005").is_some() && m.find_tag("H13", "PU005").is_none());
        assert_eq!(m.of_plant("=H12").count(), 1);
    }
}
