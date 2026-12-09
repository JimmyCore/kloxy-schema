//! Starting content of a new catalog.

use crate::common::who;
use kxcatalog::model::valid_id;
use kxcatalog::{seed, Catalog, Severity, Status};

#[test]
fn seed_has_the_18_codes_and_checks_without_errors() {
    let types = seed::default_types();
    assert_eq!(types.len(), 18);
    let codes: Vec<&str> = types.iter().map(|t| t.code.as_str()).collect();
    for c in ["PU", "VE", "KL", "RV", "FU", "BK", "TF", "TW", "DD", "DW", "FS", "FI", "VR", "RW", "WZ", "HS", "RS", "LA"] {
        assert!(codes.contains(&c), "{c} fehlt");
    }
    assert!(types.iter().all(|t| t.meta.status == Status::Draft && valid_id(&t.meta.id)));
    let t = kxtest::Temp::new("seed");
    let d = t.path();
    assert_eq!(Catalog::init_with_seed(d, &who()).unwrap(), 18);
    let c = Catalog::open(d);
    assert_eq!(c.types.len(), 18);
    assert!(c.problems.is_empty());
    let errors: Vec<_> = c.check().into_iter().filter(|i| i.severity == Severity::Error).collect();
    assert!(errors.is_empty(), "{errors:?}");
    // a second call does not write again
    assert_eq!(Catalog::init_with_seed(d, &who()).unwrap(), 0);
}
