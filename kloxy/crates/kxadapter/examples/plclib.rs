//! plclib <company folder>: writes the library "Firma SPS" from the bundled catalogue, to look at.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (root, w) = kxsdk::api::library::plc::ensure_library(std::path::Path::new(&a[1]), kxplc::Catalog::bundled(), kxadapter::ewf::write_library).unwrap();
    println!("{} {}", root.display(), w);
    for t in ["PCD2.E165", "PCD2.W380", "PCD2.W525", "PCD2.M5560", "PCD2.C2000"] {
        println!("{t} {:?}", kxsdk::api::library::plc::native_id(std::path::Path::new(&a[1]), t));
    }
}
