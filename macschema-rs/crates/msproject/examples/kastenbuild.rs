//! Baut die Kasten-Bibliothek aus einer alten Bibliothek: `kastenbuild <alte Bibliothek> <Zielordner>`.

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let old = msformat::library::Library::open(std::path::Path::new(&a[1]));
    let rep = msproject::kastenlib::build(std::path::Path::new(&a[2]), &old).unwrap();
    println!("{} Paare, {} neu, {} Klemmen, Wurzel {}", rep.pairs.len(), rep.new_devices, rep.terminals, rep.root.display());
    for s in &rep.skipped {
        println!("übersprungen {}: {}", s.0, s.1);
    }
    for p in &rep.pairs {
        print!("{}→{} ", p.from, p.to);
    }
    println!();
}
