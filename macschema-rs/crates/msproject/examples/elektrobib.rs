//! Schreibt die eigene Elektro-Bibliothek «Firma Elektro» in einen Firmenordner.
//! `cargo run -p msproject --example elektrobib -- <Firmenordner>`
fn main() {
    let dir = std::env::args().nth(1).expect("Firmenordner");
    let root = msproject::elektrosymbols::create_electro_library(std::path::Path::new(&dir)).unwrap();
    println!("{}", root.display());
}
