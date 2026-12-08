//! Writes the starting catalog (18 AKS codes as drafts) into a folder:
//! `cargo run -p kxcatalog --example initseed -- <folder>`
//! Does nothing when the folder already has aggregate types.
use kxcatalog::{Author, Catalog};

fn main() {
    let dir = std::env::args().nth(1).expect("folder for the catalog (e.g. <company folder>/Katalog)");
    match Catalog::init_with_seed(std::path::Path::new(&dir), &Author("initseed".into())) {
        Ok(0) => println!("{dir}: already has aggregate types, nothing written"),
        Ok(n) => println!("{dir}: {n} aggregate types written (drafts)"),
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
