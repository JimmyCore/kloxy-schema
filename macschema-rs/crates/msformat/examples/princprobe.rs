//! Probe: what does placing a principle symbol (HLK-Technik, `Symb` without kind) write?
//! `cargo run -p msformat --example princprobe -- <project.ewf (a copy!)> <HLK-Technik.ewl> <id>`

use msformat::library::{Library, SymbolFile};
use msformat::session::Session;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lib = Library::open(std::path::Path::new(&a[2]));
    let sym = SymbolFile::load(&lib.find(&a[3]).expect("symbol")).unwrap();
    println!("kind '{}' is_device {} pins {:?}", sym.kind(), sym.is_device(), sym.pins());
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    let first = s.page_list().iter().map(|p| p.0).find(|n| *n > 1).unwrap();
    s.ensure_loaded(first).unwrap();
    let mut doc = s.doc(first).unwrap().clone();
    doc.objects.retain(|o| o.raw_kind().ends_with("_lck"));
    s.add_page_doc(52, doc, "Prinzip").unwrap();
    let syms_before = s.project().unwrap().symbols().count();
    let kens_before = s.project().unwrap().main.section("KENNZEICHEN").map(|x| x.records().count()).unwrap_or(0);
    let r = s.place_symbol(52, &sym, [300.0, 600.0], None).unwrap();
    let doc = s.doc(52).unwrap();
    let kinds: Vec<String> = r.clone().map(|i| doc.objects[i].raw_kind()).collect();
    println!("objects written: {kinds:?}");
    let syms_after = s.project().unwrap().symbols().count();
    let kens_after = s.project().unwrap().main.section("KENNZEICHEN").map(|x| x.records().count()).unwrap_or(0);
    println!("SYMBOLS {syms_before} -> {syms_after}, KENNZEICHEN {kens_before} -> {kens_after}");
    for i in r {
        let o = &doc.objects[i];
        if o.raw_kind() == "Symb" || o.raw_kind() == "Pict" {
            println!("{:?}", o.rec.lines.iter().map(|l| String::from_utf8_lossy(&l.text).to_string()).collect::<Vec<_>>());
        }
    }
}
