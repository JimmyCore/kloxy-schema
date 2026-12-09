//! Saving entries: versions, conflicts between editors, safe ids.

use crate::common::{pump, who};
use kxcatalog::{Author, Catalog, SaveError};

#[test]
fn save_raises_the_version_and_roundtrips() {
    let t = kxtest::Temp::new("roundtrip");
    let d = t.path();
    let mut c = Catalog::open(d);
    assert!(c.types.is_empty(), "missing folder = empty catalog");
    let v1 = c.save_type(pump(), None, &who(), "neu").unwrap();
    assert_eq!(v1, 1);
    let mut t = c.aggregate_type("aggr.pu").unwrap().clone();
    assert_eq!(t.meta.changed_by, "A. Muster");
    assert!(t.meta.changed_at.ends_with('Z') && t.meta.changed_at.len() == 20);
    t.name = "Umwälzpumpe".into();
    assert_eq!(c.save_type(t, Some(1), &who(), "umbenannt").unwrap(), 2);
    let again = Catalog::open(d);
    assert_eq!(again.aggregate_type("aggr.pu").unwrap().name, "Umwälzpumpe");
    assert_eq!(again.aggregate_type("aggr.pu").unwrap().meta.version, 2);
    assert_eq!(again.aggregate_type("aggr.pu"), c.aggregate_type("aggr.pu"));
    assert!(!d.join("aggregattypen").join("aggr.pu.json.tmp~").exists());
}

#[test]
fn a_second_editor_with_an_old_version_is_refused() {
    let t = kxtest::Temp::new("conflict");
    let d = t.path();
    let mut a = Catalog::open(d);
    a.save_type(pump(), None, &who(), "neu").unwrap();
    let mut b = Catalog::open(d);
    // a saves version 2, b still works on version 1
    let mut ta = a.aggregate_type("aggr.pu").unwrap().clone();
    ta.note = "von a".into();
    a.save_type(ta, Some(1), &who(), "a").unwrap();
    let mut tb = b.aggregate_type("aggr.pu").unwrap().clone();
    tb.note = "von b".into();
    assert_eq!(b.save_type(tb, Some(1), &Author("B".into()), "b"), Err(SaveError::Conflict { on_disk: 2, expected: Some(1) }));
    // nothing was overwritten
    assert_eq!(Catalog::open(d).aggregate_type("aggr.pu").unwrap().note, "von a");
    // a "new" entry with an existing id is a conflict too
    assert_eq!(b.save_type(pump(), None, &who(), "doppelt"), Err(SaveError::Conflict { on_disk: 2, expected: None }));
}

#[test]
fn ids_cannot_leave_the_folder() {
    let outer = kxtest::Temp::new("ids");
    let d = outer.join("Katalog");
    let mut c = Catalog::open(&d);
    for bad in ["", "../x", "a/b", "A", ".versteckt", "mit leerzeichen"] {
        let mut t = pump();
        t.meta.id = bad.into();
        assert_eq!(c.save_type(t, None, &who(), ""), Err(SaveError::BadId(bad.into())), "{bad:?}");
    }
    // nothing was written, neither inside nor next to the catalog
    assert!(!d.exists());
    assert_eq!(std::fs::read_dir(outer.path()).unwrap().count(), 0);
}
