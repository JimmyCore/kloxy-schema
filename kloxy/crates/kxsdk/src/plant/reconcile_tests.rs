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

#[test]
fn schema_findings_view_missing_name_and_unknown_titles() {
    let (_b, mut s) = crate::testutil::open_sample("reconcile_schema");
    let (d, c) = catalog("schema");
    let page = s.page_list().iter().map(|p| p.0).find(|n| s.columns(*n).is_some()).expect("sample has a page with columns");
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let mut m = PlantModel::default();
    let t = c.type_for_code("PU").unwrap().clone();
    let known = m.add(&anl, &t, "Pumpe", BTreeMap::new(), &[]); // PU001
    let gone = m.add(&anl, &t, "Ladepumpe", BTreeMap::new(), &[]); // PU002: not in the schema
    s.add_function_title(page, 1, "PU001 Umwälzpumpe Nord"); // renamed in EWF
    s.add_function_title(page, 2, "TF007 Vorlauf"); // not in the model
    let f = reconcile(&s, &m, Some(&c), None);
    let of = |tag: &str| f.iter().filter(|x| x.anl == anl && x.tag == tag).collect::<Vec<_>>();
    assert!(of("PU001").iter().any(|x| matches!(&x.kind, Kind::NameDiffers { model, schema, pages } if model == "Pumpe" && schema == "Umwälzpumpe Nord" && pages == &[page])), "{f:?}");
    assert!(of("PU001").iter().all(|x| !matches!(x.kind, Kind::ViewMissing)));
    assert!(of("PU002").iter().any(|x| x.kind == Kind::ViewMissing && x.aggregate == Some(gone)));
    assert!(of("TF007").iter().any(|x| matches!(x.kind, Kind::UnknownTitle { .. }) && x.aggregate.is_none()));
    assert_eq!(m.get(known).unwrap().name, "Pumpe", "reconcile changes nothing");
    // warnings first
    let first_info = f.iter().position(|x| x.severity == Severity::Info).unwrap_or(f.len());
    assert!(f[first_info..].iter().all(|x| x.severity == Severity::Info));
    // no controller: no data point findings, whatever the catalog expects
    assert!(!f.iter().any(|x| matches!(x.kind, Kind::PointMissing { .. })));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn catalog_changes_deprecation_and_invalid_parameters_are_reported() {
    let (_b, mut s) = crate::testutil::open_sample("reconcile_catalog");
    let (d, mut c) = catalog("link");
    let page = s.page_list().iter().map(|p| p.0).find(|n| s.columns(*n).is_some()).expect("sample has a page with columns");
    let anl = plant_key(&s.page_settings(page).unwrap().anl);
    let t = c.type_for_code("PU").unwrap().clone();
    let mut m = PlantModel::default();
    let id = m.add(&anl, &t, "Pumpe", BTreeMap::new(), &[]);
    m.get_mut(id).unwrap().params.insert("drive".into(), "fu".into());
    s.add_function_title(page, 1, "PU001 Pumpe");
    let mine = |f: &[Finding]| f.iter().filter(|x| x.aggregate == Some(id)).cloned().collect::<Vec<_>>();
    assert!(mine(&reconcile(&s, &m, Some(&c), None)).is_empty(), "consistent project: no findings");

    // the catalog manager changes the type: the project sees it, with the log text
    let mut t2 = c.aggregate_type(&t.meta.id).unwrap().clone();
    t2.name = "Umwälzpumpe".into();
    t2.params.iter_mut().find(|p| p.key == "drive").unwrap().choices = vec!["direkt".into()];
    c.save_type(t2, Some(t.meta.version), &Author("Katalogverwalter".into()), "Frequenzumrichter vorerst gestrichen").unwrap();
    let f = mine(&reconcile(&s, &m, Some(&c), None));
    let newer = f.iter().find(|x| matches!(x.kind, Kind::CatalogNewer { .. })).expect("newer");
    match &newer.kind {
        Kind::CatalogNewer { seen, now, changes } => {
            assert_eq!((*seen, *now), (t.meta.version, t.meta.version + 1));
            assert!(changes.iter().any(|l| l.contains("Katalogverwalter") && l.contains("Frequenzumrichter")), "{changes:?}");
        }
        _ => unreachable!(),
    }
    assert!(f.iter().any(|x| matches!(&x.kind, Kind::ParamInvalid { key, value } if key == "drive" && value == "fu")), "{f:?}");

    // looked at: no longer "newer"
    m.mark_seen(id, &c);
    assert!(!mine(&reconcile(&s, &m, Some(&c), None)).iter().any(|x| matches!(x.kind, Kind::CatalogNewer { .. })));

    // deprecated with a successor
    c.set_type_status(&t.meta.id, kxcatalog::Status::Deprecated, Some("aggr.ve".into()), &Author("Katalogverwalter".into())).unwrap();
    m.mark_seen(id, &c);
    let f = mine(&reconcile(&s, &m, Some(&c), None));
    assert!(f.iter().any(|x| matches!(&x.kind, Kind::CatalogDeprecated { successor: Some(s) } if s == "aggr.ve")), "{f:?}");

    // no catalog at hand: catalog findings are left out
    assert!(!mine(&reconcile(&s, &m, None, None)).iter().any(|x| matches!(x.kind, Kind::CatalogDeprecated { .. } | Kind::CatalogNewer { .. })));
    let _ = std::fs::remove_dir_all(&d);
}
