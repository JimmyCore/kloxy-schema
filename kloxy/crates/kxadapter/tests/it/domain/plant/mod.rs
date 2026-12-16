//! The plant model against the sample project: aggregates in the column titles, renaming, reconciling, articles,
//! the device navigator and letter profiles.

mod aggregates;
mod articles;
mod designation;
mod navigator;
mod reconcile;
mod rename;

use kxcatalog::{Author, Catalog};

/// A seeded catalog in a folder of its own; the folder goes with the `Temp`.
fn catalog(tag: &str) -> (kxtest::Temp, Catalog) {
    let d = kxtest::Temp::new(&format!("domain-catalog-{tag}"));
    Catalog::init_with_seed(d.path(), &Author("Test".into())).unwrap();
    let c = Catalog::open(d.path());
    (d, c)
}
