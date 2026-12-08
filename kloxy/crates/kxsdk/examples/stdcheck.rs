//! Prüft ein Schema gegen einen Firmenstandard und gibt die Befunde aus.
//! `cargo run -p kxsdk --example stdcheck -- <Schema.ewf> [Firmenordner] [--learn]`
//! Ohne Firmenordner gilt der Standard mit den Vorgabewerten; `--learn` übernimmt zuerst die
//! häufigsten Werte aus dem Schema selbst (dann sollten fast keine Textbefunde bleiben).
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    for (n, _) in s.page_list() {
        let _ = s.ensure_loaded(n);
    }
    let base = a.get(2).filter(|x| !x.starts_with("--")).and_then(|d| kxsdk::standard::drawing::Standard::load(std::path::Path::new(d))).unwrap_or_default();
    let std = if a.iter().any(|x| x == "--learn") { kxsdk::standard::drawing::learn(&base, &s) } else { base };
    if a.iter().any(|x| x == "--learn") {
        for t in &std.texts {
            println!("gelernt {}: {:?} {:?} {:?}", t.kind, t.size, t.font, t.bold);
        }
        println!("gelernt Leitung: {} pt", std.wire_width);
    }
    let f = kxsdk::standard::drawing::check(&std, &s);
    for x in &f {
        println!("{:>4} {:<13} {}", x.page, x.rule.name(), x.text);
    }
    println!("{} Befunde", f.len());
}
