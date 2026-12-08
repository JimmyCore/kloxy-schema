//! plclib <Firmenordner>: schreibt die Bibliothek „Firma SPS“ aus dem mitgelieferten Katalog (zum Ansehen)
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (root, w) = kxsdk::library::plc::ensure_library(std::path::Path::new(&a[1]), kxplc::Catalog::bundled()).unwrap();
    println!("{} {}", root.display(), w);
    for t in ["PCD2.E165", "PCD2.W380", "PCD2.W525", "PCD2.M5560", "PCD2.C2000"] {
        println!("{t} {:?}", kxsdk::library::plc::native_id(std::path::Path::new(&a[1]), t));
    }
}
