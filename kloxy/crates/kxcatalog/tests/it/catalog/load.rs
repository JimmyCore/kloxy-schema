//! Opening a catalog folder: damaged, misnamed and old files.

use crate::common::{pump, who};
use kxcatalog::{Catalog, Severity, Status};

#[test]
fn broken_and_misnamed_files_are_reported_not_fatal() {
    let t = kxtest::Temp::new("broken");
    let d = t.path();
    let mut c = Catalog::open(d);
    c.save_type(pump(), None, &who(), "").unwrap();
    let dir = d.join("aggregattypen");
    std::fs::write(dir.join("kaputt.json"), "{ kein json").unwrap();
    std::fs::copy(dir.join("aggr.pu.json"), dir.join("andere.json")).unwrap();
    let c = Catalog::open(d);
    assert_eq!(c.types.len(), 1);
    assert_eq!(c.problems.len(), 2, "{:?}", c.problems);
    assert!(c.check().iter().filter(|i| i.severity == Severity::Error && i.id.is_empty()).count() == 2);
}

#[test]
fn old_files_without_optional_fields_still_load() {
    let t = kxtest::Temp::new("old");
    let dir = t.join("aggregattypen");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("aggr.xx.json"), r#"{"id":"aggr.xx","code":"XX","name":"Test"}"#).unwrap();
    let c = Catalog::open(t.path());
    let t = c.aggregate_type("aggr.xx").unwrap();
    assert_eq!((t.meta.version, t.meta.status), (1, Status::Draft));
    assert!(t.datapoints.is_empty() && t.params.is_empty() && t.symbol.is_none());
}
