//! Pfadregel an einem echten Projekt prüfen: `cargo run -p msformat --release --example pathprobe -- <Kopie.ewf> [muster]`.
//! Druckt, was die Regel umbenennen würde (bei einem Projekt, das schon nach Pfad gekennzeichnet ist: nichts), und die
//! Laufzeit. Schreibt nichts.
use msformat::session::Session;
use std::collections::HashSet;

fn main() {
    let dir = std::env::args().nth(1).expect("Pfad zur .ewf-Kopie");
    let pat = msformat::session::pathtags::PathTagOptions::with_pattern(&std::env::args().nth(2).unwrap_or_default());
    let t = std::time::Instant::now();
    let mut s = Session::open(std::path::Path::new(&dir)).unwrap();
    println!("geöffnet in {:?}, bmk = {:?}", t.elapsed(), s.project().and_then(|p| p.header("bmk")));
    let t = std::time::Instant::now();
    let rep = s.apply_path_tags(&HashSet::new(), &pat).unwrap();
    println!("Regel in {:?}: {} umbenannt, {} Klemmen neu nummeriert", t.elapsed(), rep.renamed.len(), rep.terminals);
    for (a, b) in rep.renamed.iter().take(60) {
        println!("  {a} -> {b}");
    }
    let t = std::time::Instant::now();
    let rep2 = s.apply_path_tags(&HashSet::new(), &pat).unwrap();
    println!("zweiter Lauf in {:?}: {} umbenannt", t.elapsed(), rep2.renamed.len());
}
