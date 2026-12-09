//! Status of entries: deprecating, the change log, which types are offered.

use crate::common::{pump, who};
use kxcatalog::{Catalog, Severity, Status};

#[test]
fn deprecating_keeps_the_entry_and_the_log_tells_what_changed() {
    let t = kxtest::Temp::new("log");
    let d = t.path();
    let mut c = Catalog::open(d);
    c.save_type(pump(), None, &who(), "neu").unwrap();
    let mut n = pump();
    n.meta.id = "aggr.pu2".into();
    c.save_type(n, None, &who(), "Nachfolger").unwrap();
    c.set_type_status("aggr.pu", Status::Released, None, &who()).unwrap();
    c.set_type_status("aggr.pu", Status::Deprecated, Some("aggr.pu2".into()), &who()).unwrap();
    let t = c.aggregate_type("aggr.pu").unwrap();
    assert_eq!((t.meta.version, t.meta.status, t.meta.successor.as_deref()), (3, Status::Deprecated, Some("aggr.pu2")));
    assert!(d.join("aggregattypen").join("aggr.pu.json").exists(), "never deleted");
    // what a project that last saw version 1 has to be told
    let ch = c.changes("aggr.pu", 1);
    assert_eq!(ch.iter().map(|x| (x.from, x.to)).collect::<Vec<_>>(), vec![(1, 2), (2, 3)]);
    assert_eq!(ch[1].note, "Status: abgekündigt");
    assert!(c.changes("aggr.pu", 3).is_empty());
    assert!(c.changes("aggr.pu2", 0).len() == 1);
    // the check accepts the successor
    assert!(!c.check().iter().any(|i| i.id == "aggr.pu" && i.severity == Severity::Error));
}

#[test]
fn offered_types_and_type_for_code() {
    let t = kxtest::Temp::new("offered");
    let mut c = Catalog::open(t.path());
    c.save_type(pump(), None, &who(), "").unwrap();
    let mut b = pump();
    b.meta.id = "aggr.pu-neu".into();
    c.save_type(b, None, &who(), "").unwrap();
    // nothing released: the drafts are offered
    assert_eq!(c.offered_types().len(), 2);
    c.set_type_status("aggr.pu-neu", Status::Released, None, &who()).unwrap();
    // released wins, for the offer and for the code lookup
    assert_eq!(c.offered_types().iter().map(|t| t.meta.id.as_str()).collect::<Vec<_>>(), vec!["aggr.pu-neu"]);
    assert_eq!(c.type_for_code("PU").unwrap().meta.id, "aggr.pu-neu");
    c.set_type_status("aggr.pu-neu", Status::Deprecated, None, &who()).unwrap();
    assert_eq!(c.type_for_code("PU").unwrap().meta.id, "aggr.pu", "draft before deprecated");
    assert!(c.type_for_code("ZZ").is_none());
}
