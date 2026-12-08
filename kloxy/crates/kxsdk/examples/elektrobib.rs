//! Schreibt die eigene Elektro-Bibliothek «Firma Elektro» in einen Firmenordner.
//! `cargo run -p kxsdk --example elektrobib -- <Firmenordner>`
fn main() {
    let dir = std::env::args().nth(1).expect("Firmenordner");
    let root = kxsdk::library::electrical::create_electro_library(std::path::Path::new(&dir)).unwrap();
    println!("{}", root.display());
}
