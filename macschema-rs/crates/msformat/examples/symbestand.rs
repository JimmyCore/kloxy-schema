//! Symbolbestand eines Projekts: welche Symbole (Kopien in main.ewm, Abschnitt SYMBOLS) ein Projekt enthält,
//! mit Herkunft (Bibliothekskennung) und wie oft sie auf den Blättern stehen.
//! `cargo run -p msformat --example symbestand -- <Projekt.ewf> [roh]`
use msformat::project::{rec_index, Project};
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = Project::open(std::path::Path::new(&a[1])).unwrap();
    let roh = a.get(2).map(|s| s == "roh").unwrap_or(false);
    let mut used: BTreeMap<i64, usize> = BTreeMap::new();
    for pg in &p.pages {
        let doc = p.load_page(pg.num).unwrap();
        for o in &doc.objects {
            if let Some(i) = o.raw_int("sym") {
                *used.entry(i).or_default() += 1;
            }
        }
    }
    for (n, r) in p.symbols().enumerate() {
        let i = rec_index(r);
        if roh && n < 2 {
            for l in r.lines.iter().take(40) {
                println!("    {} = {}", l.key_str(), l.value_str().chars().take(80).collect::<String>());
            }
        }
        let g = |k: &str| r.get_str(k).unwrap_or_default();
        println!("{i:>4}  {:<10} {:<34} {:<12} lage {:<8} auf Blättern {}", g("sign"), g("name"), g("kind"), g("lage"), used.get(&i).copied().unwrap_or(0));
    }
}
