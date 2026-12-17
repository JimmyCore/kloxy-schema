//! Reading schematics of an older version of the format and bringing them up to the current one.
//!
//! Version 1 kept a cable as a device of class `cable` and its type data at its main symbol (`cable` object of the
//! placement). Since version 2 a cable is a record of its own in `cables.jsonl` and a placement names its cable by id.
//! Version 2 kept the symbols of a project as EWF symbol files; since version 3 they are definitions. This crate knows
//! no other format, so reading the EWF files takes the reader as an argument ([`symbols_of_v2`]). Version 4 gives
//! every lockable element the flag `user_lock`; a file without it reads as unlocked ([`locks_of_v3`]).

use crate::file::{CableRec, DeviceRec, FormRec, PlacementRec, PotentialRec, ProjectData, ProjectFile, SymbolRec};
use crate::io::{read_rows, ReadError, DEVICES, FORMS, PLACEMENTS, POTENTIALS, SYMBOLS};
use kxmodel::symbol::SymbolDefinition;
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::path::Path;

/// The version a folder of version 1 is brought to by [`read_v1`].
const V2: u32 = 2;

/// The version [`symbols_of_v2`] brings a project to.
const V3: u32 = 3;

/// Reads a version 1 folder as version 2.
pub(crate) fn read_v1(dir: &Path, mut project: ProjectFile) -> Result<ProjectData, ReadError> {
    let devices: Vec<Map<String, Value>> = read_rows(dir, DEVICES)?;
    let placements: Vec<Map<String, Value>> = read_rows(dir, PLACEMENTS)?;
    let (devices, cables, placements) = cables_of_v1(devices, placements).map_err(|(file, what)| ReadError::Bad(file.into(), 0, what))?;
    let potentials: Vec<PotentialRec> = read_rows(dir, POTENTIALS)?;
    let symbols: Vec<SymbolRec> = read_rows(dir, SYMBOLS)?;
    let forms: Vec<FormRec> = read_rows(dir, FORMS)?;
    let plant = crate::io::read_plant(dir)?;
    let checks = crate::io::read_checks(dir)?;
    let objects = crate::io::read_objects(dir)?;
    project.version = V2;
    Ok(ProjectData { project, devices, cables, placements, potentials, symbols, forms, plant, checks, objects })
}

type Upgraded = (Vec<DeviceRec>, Vec<CableRec>, Vec<PlacementRec>);

/// Devices of class `cable` become cables with the type data of their main symbol; their placements name the cable.
pub(crate) fn cables_of_v1(devices: Vec<Map<String, Value>>, placements: Vec<Map<String, Value>>) -> Result<Upgraded, (&'static str, String)> {
    let is_cable = |d: &Map<String, Value>| d.get("class").and_then(Value::as_str) == Some("cable");
    let cable_ids: Vec<i64> = devices.iter().filter(|d| is_cable(d)).filter_map(|d| d.get("id").and_then(Value::as_i64)).collect();
    let mut type_data: HashMap<i64, Map<String, Value>> = HashMap::new();
    let mut out_placements = Vec::with_capacity(placements.len());
    for mut p in placements {
        let attrs = if p.get("cable").is_some_and(Value::is_object) { p.remove("cable") } else { None };
        let device = p.get("device").and_then(Value::as_i64);
        if let Some(id) = device.filter(|d| cable_ids.contains(d)) {
            p.remove("device");
            p.insert("cable".into(), Value::from(id));
            if let (Some(Value::Object(a)), Some("main")) = (attrs, p.get("role").and_then(Value::as_str)) {
                type_data.entry(id).or_insert(a);
            }
        }
        out_placements.push(serde_json::from_value::<PlacementRec>(Value::Object(p)).map_err(|e| (PLACEMENTS, e.to_string()))?);
    }
    let mut out_devices = Vec::new();
    let mut cables = Vec::new();
    for mut d in devices {
        if is_cable(&d) {
            let id = d.get("id").and_then(Value::as_i64).unwrap_or(0);
            let mut c = type_data.remove(&id).unwrap_or_default();
            for key in ["id", "tag", "plant", "place"] {
                if let Some(v) = d.remove(key) {
                    c.insert(key.into(), v);
                }
            }
            cables.push(serde_json::from_value::<CableRec>(Value::Object(c)).map_err(|e| (DEVICES, e.to_string()))?);
        } else {
            out_devices.push(serde_json::from_value::<DeviceRec>(Value::Object(d)).map_err(|e| (DEVICES, e.to_string()))?);
        }
    }
    Ok((out_devices, cables, out_placements))
}

/// What [`symbols_of_v2`] did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolsUpgraded {
    /// symbol rows that now hold a definition
    pub symbols: usize,
    /// symbols that stay as the EWF file they were, with the reason
    pub kept: Vec<(String, String)>,
}

/// Brings `data` of version 2 to version 3: every symbol row that is an EWF symbol file becomes a definition, read by
/// `convert`. A row `convert` refuses stays as it is and is named in the result. Nothing changes for a project of
/// version 3 or later.
pub fn symbols_of_v2(data: &mut ProjectData, convert: &dyn Fn(&[u8]) -> Result<SymbolDefinition, String>) -> SymbolsUpgraded {
    let mut done = SymbolsUpgraded::default();
    if data.project.version >= V3 {
        return done;
    }
    for row in data.symbols.iter_mut().filter(|r| r.definition.is_none()) {
        let Some(bytes) = row.ewf_bytes() else { continue };
        match convert(&bytes) {
            Ok(def) => {
                row.definition = Some(def);
                row.format.clear();
                row.body.clear();
                done.symbols += 1;
            }
            Err(why) => done.kept.push((row.name.clone(), why)),
        }
    }
    data.project.version = V3;
    done
}

/// Brings `data` of version 3 to version 4: the elements are unlocked, as a file without the flag says. Nothing
/// changes for a project of version 4 or later.
pub fn locks_of_v3(data: &mut ProjectData) {
    if data.project.version == V3 {
        data.project.version = V3 + 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::file::{ProjectFile, VERSION};
    use serde_json::json;

    fn data(version: u32) -> ProjectData {
        let project = ProjectFile {
            format: crate::file::FORMAT.into(),
            version,
            name: "p".into(),
            next_sheet: 1,
            next_placement: 1,
            next_device: 1,
            next_potential: 1,
            sheets: vec![],
            tag_rule: Default::default(),
            path_tags: None,
            texts: Default::default(),
            levels: Default::default(),
            tag_profile: String::new(),
            attributes: None,
            received: None,
            logo: None,
            plc: None,
            generated: None,
            tables: Default::default(),
            cabinets: None,
            header: None,
            settings: Default::default(),
        };
        ProjectData {
            project,
            devices: vec![],
            cables: vec![],
            placements: vec![],
            potentials: vec![],
            symbols: vec![SymbolRec::ewf("A", None, b"ok"), SymbolRec::ewf("B", Some("Lib".into()), b"bad")],
            forms: vec![],
            plant: Default::default(),
            checks: Default::default(),
            objects: String::new(),
        }
    }

    fn convert(bytes: &[u8]) -> Result<SymbolDefinition, String> {
        if bytes == b"ok" {
            Ok(SymbolDefinition { id: "A".into(), ..Default::default() })
        } else {
            Err("kein Symbol".into())
        }
    }

    #[test]
    fn version_two_symbol_files_become_definitions_and_what_cannot_stays() {
        let mut d = data(2);
        let up = symbols_of_v2(&mut d, &convert);
        assert_eq!((up.symbols, up.kept.clone()), (1, vec![("B".to_string(), "kein Symbol".to_string())]));
        assert_eq!(d.project.version, V3);
        assert!(d.symbols[0].definition.is_some() && d.symbols[0].body.is_empty());
        assert!(d.symbols[1].definition.is_none() && d.symbols[1].definition().is_some(), "the old row is still read");
    }

    #[test]
    fn a_project_that_is_up_to_date_is_left_alone() {
        let mut d = data(VERSION);
        assert_eq!(symbols_of_v2(&mut d, &convert), SymbolsUpgraded::default());
        assert!(d.symbols.iter().all(|r| r.definition.is_none()));
        locks_of_v3(&mut d);
        assert_eq!(d.project.version, VERSION);
    }

    #[test]
    fn a_project_of_version_3_reads_as_unlocked_and_becomes_version_4() {
        let mut d = data(V3);
        locks_of_v3(&mut d);
        assert_eq!(d.project.version, V3 + 1);
        // an older one is first brought to version 3 and then goes on
        let mut old = data(2);
        symbols_of_v2(&mut old, &convert);
        locks_of_v3(&mut old);
        assert_eq!(old.project.version, V3 + 1);
    }

    fn obj(v: Value) -> Map<String, Value> {
        v.as_object().cloned().unwrap()
    }

    #[test]
    fn a_cable_device_of_version_1_becomes_a_cable_with_the_type_data_of_its_symbol() {
        let devices = vec![obj(json!({"id": 1, "tag": "K1", "class": "coil"})), obj(json!({"id": 2, "tag": "W1", "class": "cable", "plant": "L01"}))];
        let placements = vec![
            obj(json!({"id": 10, "device": 1, "sheet": 1, "class": "coil", "role": "main"})),
            obj(json!({"id": 11, "device": 2, "sheet": 1, "class": "cable", "role": "main", "cable": {"article": {"value": "NYM-J 5x2,5", "origin": "stored"}}})),
            obj(json!({"id": 12, "sheet": 1, "class": "cable", "role": "part", "master": 11})),
        ];
        let (devices, cables, placements) = cables_of_v1(devices, placements).unwrap();
        assert_eq!(devices.iter().map(|d| d.tag.as_str()).collect::<Vec<_>>(), vec!["K1"]);
        assert_eq!(cables.len(), 1);
        assert_eq!((cables[0].id, cables[0].tag.as_str(), cables[0].plant.as_str()), (2, "W1", "L01"));
        assert_eq!(cables[0].article.as_ref().map(|a| a.value.as_str()), Some("NYM-J 5x2,5"));
        assert_eq!((placements[1].device, placements[1].cable), (None, Some(2)));
        assert_eq!((placements[2].device, placements[2].cable), (None, None), "a core finds its cable through its main symbol");
        assert_eq!(placements[0].device, Some(1));
    }
}
