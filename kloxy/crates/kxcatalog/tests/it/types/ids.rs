//! Ids for new types.

use crate::common::seeded;
use kxcatalog::model::valid_id;

#[test]
fn new_type_ids_are_free_and_readable() {
    let (_t, c) = seeded("suggest");
    assert_eq!(c.suggest_type_id("XY", "Neu"), "aggr.xy");
    assert_eq!(c.suggest_type_id("PU", "Pumpe mit FU"), "aggr.pu-pumpe-mit-fu");
    assert_eq!(c.suggest_type_id("PU", ""), "aggr.pu-2");
    assert!(valid_id(&c.suggest_type_id("PU", "Umwälzpumpe")));
}
