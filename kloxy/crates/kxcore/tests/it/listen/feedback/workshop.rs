//! Cross-check the project schedule, physical card assignments and rendered sheets.
use super::Workspace;
use serde_json::{json, Value};
use std::{fs, path::Path};

pub(super) fn channels(w: &Workspace) -> Value {
    let mut result = json!({});
    for station in kxcore::plc::overview(w).stations.into_iter().filter(|s| matches!(s.id, 1 | 2)) {
        let module = station.slots.into_iter().find(|s| s.slot == 0).unwrap().module.unwrap();
        let channel = module.channels.into_iter().find(|c| c.name == "E1").unwrap();
        let key = format!("A{}.station.DI1", station.id);
        assert!(result.get(&key).is_none());
        result[key] = json!({"module":module.tag,"kind":channel.kind,"channel":channel.name,"terminals":channel.terminals.iter().map(|t|&t.id).collect::<Vec<_>>(),"points":channel.uses.iter().map(|u|&u.dp).collect::<Vec<_>>()});
    }
    result
}
pub(super) fn assigned(row: &Value, station: u32, used: bool) -> bool {
    row == &json!({"module":format!("-{}D1",989+station),"kind":"DI","channel":"E1","terminals":["1"],"points":if used{json!(["H01.PU001.R01"])}else{json!([])}})
}

pub(super) fn expected_ends() -> Value {
    json!([["W101", "A1", "X1.1"], ["W102", "A1", "X1.1"], ["W102", "A2", "X1.1"], ["W103", "A2", "X1.1"], ["W103", "A2", "station.DI1"]])
}
pub(super) fn export(w: &mut Workspace, parent: &Path) -> Value {
    let dir = w.doc.engineering_bundle(parent).unwrap();
    let get = |name: &str| fs::read(dir.join(name)).unwrap();
    let schedule: Value = serde_json::from_slice(&get("Feldanschlüsse.json")).unwrap();
    let cabinets = schedule["cabinets"].as_array().unwrap();
    let cables = schedule["cables"].as_array().unwrap();
    let mut ends = vec![];
    for row in cables {
        for side in ["from", "to"] {
            let end = &row[side];
            if let Some(c) = cabinets.iter().find(|c| c["id"] == end["object"]) {
                ends.push(json!([row["number"], c["name"], end["terminal"]]));
            }
        }
    }
    assert_eq!(json!(ends), expected_ends());
    let lists = |name: &str| String::from_utf8(get(name)).unwrap();
    let parts = lists("stueck.csv");
    assert!(parts.lines().any(|s| s.starts_with("PCD2.E110;2;") && s.contains("-990D1") && s.contains("-991D1")));
    let io = lists("datenpunkte.csv");
    let points = io.lines().filter(|s| s.starts_with("H01;;PU001;R01;")).collect::<Vec<_>>();
    assert_eq!(points.len(), 1);
    assert!(points[0].contains(";Field correction;") && points[0].contains("-991D1 E1"));
    let pdf = w.doc.pdf_bytes(&[990, 991]).unwrap();
    assert!(pdf.starts_with(b"%PDF-") && pdf.windows(5).any(|v| v == b"%%EOF"));
    let registers = lists("Buswerte.csv");
    let rows = registers
        .lines()
        .skip(1)
        .map(|line| {
            let cols = line.split(';').collect::<Vec<_>>();
            assert_eq!(&cols[..3], ["A2 Modbus", "A2 PU002", "7"]);
            [cols[3], cols[5]]
        })
        .collect::<Vec<_>>();
    let digest = kxdocs::versions::digest;
    json!({"pdf":digest(&pdf),"materials":digest(parts.as_bytes()),"io":digest(io.as_bytes()),"schedule":digest(&get("Feldanschlüsse.json")),"terminals":ends,"registers":rows})
}
