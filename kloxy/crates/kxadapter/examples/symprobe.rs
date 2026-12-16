//! Listet Bibliothekssymbole mit Namen, Art, Rahmen und Anschlüssen.
//! `cargo run -p kxadapter --example symprobe -- <Symbols.ewl> [Suchwort ...]`
//! Ohne Suchwörter: Zusammenfassung je Sektor/Gruppe. Mit Suchwörtern: Symbole, deren Name eines enthält.
use kxewf::library::SymbolFile;
use kxmodel::library::Library;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let lib = Library::open(std::path::Path::new(&a[1]));
    let words: Vec<String> = a[2..].iter().map(|w| w.to_lowercase()).collect();
    for sec in &lib.sectors {
        for g in &sec.groups {
            if words.is_empty() {
                println!("{}{} {} / {}: {} Symbole", sec.code, g.code, sec.name, g.name, g.items.len());
                continue;
            }
            for item in &g.items {
                let Ok(s) = SymbolFile::load(&lib.path_of(&sec.code, &g.code, item)) else { continue };
                let name = s.name();
                if !words.iter().any(|w| name.to_lowercase().contains(w)) {
                    continue;
                }
                let pins: Vec<String> = s.pins().iter().map(|(n, p)| format!("{n}@{},{}", p[0], p[1])).collect();
                let f = s.frame();
                println!("{}{}{} {:<34} {:<9} frame {:?} pins {}", sec.code, g.code, item, name, s.kind().trim(), f, pins.join(" "));
            }
        }
    }
}
