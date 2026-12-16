//! Tests of the reconciliation between plant model and schematic.

use super::*;
use crate::plant::aggregates::PlantCatalog;
use kxcatalog::Author;
use std::collections::BTreeMap;

fn catalog(name: &str) -> (std::path::PathBuf, Catalog) {
    let d = std::env::temp_dir().join(format!("kxsdk-reconcile-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Catalog::init_with_seed(&d, &Author("Test".into())).unwrap();
    let c = Catalog::open(&d);
    (d, c)
}

fn w(anl: &str, tag: &str, code: &str, channel: Channel) -> WiredPoint {
    WiredPoint { anl: anl.into(), tag: tag.into(), code: code.into(), function: code.chars().next().unwrap(), channel }
}

fn pump_model(c: &Catalog, anl: &str) -> (PlantModel, u32) {
    let mut m = PlantModel::default();
    let t = c.type_for_code("PU").unwrap().clone();
    let id = m.add(anl, &t, "Pumpe", BTreeMap::new(), &[]);
    (m, id)
}

fn points_of(m: &PlantModel, id: u32, c: &Catalog, wired: &[WiredPoint]) -> Vec<Finding> {
    let refs: Vec<&WiredPoint> = wired.iter().collect();
    let mut out = Vec::new();
    compare_points(m.get(id).unwrap(), c, &refs, &mut out);
    out
}

fn missing_codes(f: &[Finding]) -> Vec<&str> {
    f.iter().filter_map(|x| if let Kind::PointMissing { code, .. } = &x.kind { Some(code.as_str()) } else { None }).collect()
}

#[test]
fn a_fully_wired_pump_has_nothing_to_report_except_the_optional_point() {
    let (d, c) = catalog("full");
    let (m, id) = pump_model(&c, "H12");
    let wired = [w("H12", "PU001", "S01", Channel::Do), w("H12", "PU001", "B01", Channel::Di), w("H12", "PU001", "A01", Channel::Di)];
    let f = points_of(&m, id, &c, &wired);
    assert_eq!(f.len(), 1, "{f:?}");
    assert!(matches!(&f[0].kind, Kind::PointMissing { code, required: false, .. } if code == "B02"));
    assert_eq!(f[0].severity, Severity::Info);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_missing_required_point_is_a_warning_and_names_the_point() {
    let (d, c) = catalog("missing");
    let (m, id) = pump_model(&c, "H12");
    // no alarm wired: one DI is missing; the target has B01 (operation), A01 (alarm), B02 (optional)
    let wired = [w("H12", "PU001", "S01", Channel::Do), w("H12", "PU001", "B01", Channel::Di)];
    let f = points_of(&m, id, &c, &wired);
    // the exact pairing (function + channel) takes B01, the rest by channel alone: nothing left for A01 / B02
    assert_eq!(missing_codes(&f), ["A01", "B02"], "{f:?}");
    let a01 = f.iter().find(|x| matches!(&x.kind, Kind::PointMissing { code, .. } if code == "A01")).unwrap();
    assert_eq!(a01.severity, Severity::Warning);
    assert!(a01.text.contains("PU001") && a01.text.contains("Störung") && a01.text.contains("DI"), "{}", a01.text);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn a_wired_function_that_differs_is_only_a_hint_and_extras_are_listed() {
    let (d, c) = catalog("wrongfn");
    let (m, id) = pump_model(&c, "H12");
    // the contactor feedback was guessed as R instead of B; an analog input has no template
    let wired = [w("H12", "PU001", "S01", Channel::Do), w("H12", "PU001", "R01", Channel::Di), w("H12", "PU001", "A01", Channel::Di), w("H12", "PU001", "X01", Channel::Ai)];
    let f = points_of(&m, id, &c, &wired);
    assert!(f.iter().any(|x| matches!(&x.kind, Kind::PointWrongFunction { expected: 'B', wired: 'R', .. })), "{f:?}");
    assert!(f.iter().any(|x| matches!(&x.kind, Kind::PointExtra { code, channel: Channel::Ai, .. } if code == "X01")), "{f:?}");
    assert!(f.iter().all(|x| x.severity == Severity::Info), "nothing here is more than a hint: {f:?}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn bus_points_are_marked_as_not_checkable() {
    let (d, mut c) = catalog("bus");
    let mut t = c.type_for_code("PU").unwrap().clone();
    let v = t.meta.version;
    t.datapoints.push(kxcatalog::DatapointTemplate {
        function: kxcatalog::Function::X,
        channel: Channel::Bus,
        text: "Leistung (Modbus)".into(),
        required: false,
        when: None,
        key: String::new(),
        signal: String::new(),
    });
    c.save_type(t.clone(), Some(v), &Author("Test".into()), "Bus").unwrap();
    let mut m = PlantModel::default();
    let id = m.add("H12", &t, "Pumpe", BTreeMap::new(), &[]);
    let wired = [w("H12", "PU001", "S01", Channel::Do), w("H12", "PU001", "B01", Channel::Di), w("H12", "PU001", "A01", Channel::Di)];
    let f = points_of(&m, id, &c, &wired);
    assert!(f.iter().any(|x| matches!(x.kind, Kind::PointsNotCheckable { count: 1 })), "{f:?}");
    assert!(!f.iter().any(|x| matches!(&x.kind, Kind::PointMissing { channel: Channel::Bus, .. })));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn wired_rows_are_attributed_by_column_title_only() {
    use kxmodel::datapoints::DataPoint;
    use kxmodel::IoClass as C;
    let row = |agg: &str| DataPoint {
        anl: "=H12".into(),
        ort: String::new(),
        aggregate: agg.into(),
        code: "A01".into(),
        function: "Alarm",
        device: String::new(),
        device_name: String::new(),
        page: 1,
        channel: C::Di,
        controller: String::new(),
        terminals: vec![],
    };
    let v = wired_from(&[row("PU001 Pumpe"), row("Steuersicherung"), row("Technikraum Nord")]);
    assert_eq!(v, vec![WiredPoint { anl: "H12".into(), tag: "PU001".into(), code: "A01".into(), function: 'A', channel: Channel::Di }]);
}
