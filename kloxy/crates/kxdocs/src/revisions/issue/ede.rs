//! Reconcile issued BACnet rows by project point, including explicitly unresolved addresses.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    id: u32,
    key: String,
    device: u32,
    instance: u32,
    kind: u8,
    text: String,
}

pub fn source(p: &kxproject::Project) -> Result<Vec<Point>, String> {
    let t = p.objects();
    let mut rows = Vec::new();
    for (id, d) in t.data_points.iter() {
        let Some(kind) = ["AI", "AO", "AV", "BI", "BO", "BV", "MI", "MO", "MV"].iter().position(|&s| s == d.bacnet.code()) else { continue };
        let plant = t.plants.get(d.plant).ok_or("Anlage fehlt.")?;
        let device = plant.station.and_then(|s| t.stations.get(s)).map_or(0, |s| s.bacnet_device);
        rows.push(Point { id: id.as_u32(), key: d.key(&plant.code), device, instance: d.bacnet_instance, kind: [0, 1, 2, 3, 4, 5, 13, 14, 19][kind], text: d.text.clone() });
    }
    Ok(rows)
}

pub fn reconcile(rows: &[Point], ede: &str, gaps: &str) -> Result<(), String> {
    use kxcatalog::pricelist::csv_field;
    let mut keys = BTreeSet::new();
    let mut ids = BTreeSet::new();
    let mut addresses = BTreeSet::new();
    let mut assigned = ede.split_terminator("\r\n");
    let mut missing = gaps.split_terminator("\r\n");
    if assigned.next() != Some("#keyname;device obj.-instance;object-name;object-type;object-instance;description") || missing.next() != Some("Datenpunkt;Grund") {
        return Err("EDE-Spalten stimmen nicht.".into());
    }
    for p in rows {
        if p.id == 0 || p.key.trim().is_empty() || !keys.insert(&p.key) || !ids.insert(p.id) || !matches!(p.kind, 0..=5 | 13 | 14 | 19) {
            return Err("EDE-Quelle fehlt oder ist mehrdeutig.".into());
        }
        let key = csv_field(&p.key);
        let (line, expected) = if p.device == 0 || p.instance == 0 {
            (missing.next(), format!("{key};Geräte- oder Objektinstanz fehlt"))
        } else {
            if !addresses.insert((p.device, p.kind, p.instance)) {
                return Err(format!("Doppelte EDE-Adresse bei {}.", p.key));
            }
            (assigned.next(), format!("{key};{};{key};{};{};{}", p.device, p.kind, p.instance, csv_field(&p.text)))
        };
        if line != Some(expected.as_str()) {
            return Err(format!("EDE-Zeile für {} stimmt nicht.", p.key));
        }
    }
    if assigned.next().is_some() || missing.next().is_some() {
        return Err("EDE-Zeile ohne Datenpunkt.".into());
    }
    Ok(())
}

#[test]
fn assigned_and_open_rows_keep_separate_sources() {
    let row = |id, instance| Point { id, key: format!("K{id}"), device: 21, instance, kind: 2, text: "A;B".into() };
    let ede = "#keyname;device obj.-instance;object-name;object-type;object-instance;description\r\nK1;21;K1;2;5;\"A;B\"\r\n";
    let gaps = "Datenpunkt;Grund\r\nK2;Geräte- oder Objektinstanz fehlt\r\n";
    let source = [row(1, 5), row(2, 0)];
    reconcile(&source, ede, gaps).unwrap();
    assert!(reconcile(&source, &ede.replace(";5;", ";6;"), gaps).is_err());
    assert!(reconcile(&source, ede, &gaps.replace("K2", "K1")).is_err());
    assert!(reconcile(&[row(1, 5), row(2, 5)], ede, gaps).is_err());
    assert!(reconcile(&source[..1], ede, gaps).is_err());
}
