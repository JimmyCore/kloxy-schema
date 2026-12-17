//! Builds the box library from an old library: `kastenbuild <old library> <target folder>`.

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let old = kxmodel::library::Library::open(std::path::Path::new(&a[1]));
    let rep = kxsdk::api::library::boxes::build(std::path::Path::new(&a[2]), &old, kxadapter::ewf::read_library_symbol, kxadapter::ewf::write_library).unwrap();
    println!("{} pairs, {} new, {} terminals, root {}", rep.pairs.len(), rep.new_devices, rep.terminals, rep.root.display());
    for s in &rep.skipped {
        println!("skipped {}: {}", s.0, s.1);
    }
    for p in &rep.pairs {
        print!("{}→{} ", p.from, p.to);
    }
    println!();
}
