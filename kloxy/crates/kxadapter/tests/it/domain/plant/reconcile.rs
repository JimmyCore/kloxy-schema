//! The reconciliation between plant model and the column titles of the sample project.

use super::super::open_sample;
use super::catalog;
use kxcatalog::Author;
use kxsdk::api::plant::aggregates::{plant_key, PlantCatalog, PlantModel};
use kxsdk::api::plant::reconcile::{reconcile, Finding, Kind, Severity};
use std::collections::BTreeMap;

#[test]
fn schema_findings_view_missing_name_and_unknown_titles() {
    let (_b, mut s) = open_sample("reconcile_schema");
    let (_d, c) = catalog("schema");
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
}

#[test]
fn catalog_changes_deprecation_and_invalid_parameters_are_reported() {
    let (_b, mut s) = open_sample("reconcile_catalog");
    let (_d, mut c) = catalog("link");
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
}
