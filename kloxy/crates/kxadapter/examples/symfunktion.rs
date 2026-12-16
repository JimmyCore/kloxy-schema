//! Funktionale Angaben von Bibliothekssymbolen (ohne Zeichnung): Art, Rahmen, Anschlüsse, Textfelder, übrige Objekte.
//! Grundlage, um eigene Zeichnungen mit gleicher Anschlusslage zu bauen.
//! `cargo run -p kxadapter --example symfunktion -- <Bibliothek.ewl> <Id> [<Id> ...]`
use kxewf::library::SymbolFile;
use kxewf::symwrite::spec_from_file;
use kxmodel::library::Library;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lib = Library::open(std::path::Path::new(&a[1]));
    for id in &a[2..] {
        let Some(p) = lib.find(id) else {
            println!("{id}: fehlt");
            continue;
        };
        let s = spec_from_file(&SymbolFile::load(&p).unwrap());
        println!("== {} «{}» kind {:?} typ {:?} frame {:?}", s.id, s.name, s.kind, s.typ, s.frame);
        for f in &s.fields {
            println!("   feld {} rect {:?} size {} just {} muster {:?}", f.kind, f.rect, f.size, f.just, f.sample);
        }
        for p in &s.pins {
            println!("   pin {:?} pt {:?} rect {:?} size {} just {}", p.name, p.pt, p.rect, p.size, p.just);
        }
        for x in &s.extra {
            println!("   extra {} :: {}", x.head_value(), x.lines.iter().take(8).map(|l| format!("{}={}", l.key_str(), l.value_str())).collect::<Vec<_>>().join(" | "));
        }
        let d: Vec<String> = s.raw_stream.iter().map(|l| format!("{} {}", l.key_str(), l.value_str())).collect();
        println!("   zeichnung {} Zeilen: {}", d.len(), d.iter().take(60).cloned().collect::<Vec<_>>().join(" ; "));
    }
}
