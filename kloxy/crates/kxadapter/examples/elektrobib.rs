//! Writes the own electrical library "Firma Elektro" into a company folder.
//! `cargo run -p kxadapter --example elektrobib -- <company folder>`
fn main() {
    let dir = std::env::args().nth(1).expect("company folder");
    let root = kxsdk::api::library::electrical::create_electro_library(std::path::Path::new(&dir), kxadapter::ewf::write_library).unwrap();
    println!("{}", root.display());
}
