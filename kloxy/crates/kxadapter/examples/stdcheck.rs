//! Prüft ein Schema gegen einen Firmenstandard und gibt die Befunde aus.
//! `cargo run -p kxadapter --example stdcheck -- <Schema.ewf> [Firmenordner] [--learn]`
//! Ohne Firmenordner gilt der Standard mit den Vorgabewerten; `--learn` übernimmt zuerst die
//! häufigsten Werte aus dem Schema selbst (dann sollten fast keine Textbefunde bleiben).
use kxewf::session::Session;
use kxmodel::Sheet;
use kxsdk::api::standard::drawing::{check_pages, learn_models, PageInput, Standard, StdFinding};

/// The standard taken from the loaded sheets.
fn learn(base: &Standard, s: &Session) -> Standard {
    let sheets: Vec<(std::sync::Arc<Sheet>, bool)> = s.page_list().into_iter().filter_map(|(n, _)| Some((s.doc(n).and(s.model(n))?, s.is_principle_sheet(n)))).collect();
    learn_models(base, &sheets)
}

/// The findings over the loaded sheets and the tagging (without symbol style).
fn check(std: &Standard, s: &Session) -> Vec<StdFinding> {
    let sheets: Vec<(i64, std::sync::Arc<Sheet>)> = s.page_list().into_iter().filter_map(|(n, _)| s.doc(n).and(s.model(n)).map(|m| (n, m))).collect();
    let pages: Vec<PageInput> =
        sheets.iter().map(|(n, m)| PageInput { page: *n, sheet: m, outline: Box::new(|id| s.doc(*n).and_then(|d| d.obj(id)).and_then(|o| o.bbox())), principle: s.is_principle_sheet(*n) }).collect();
    let issues = if std.check_tags && s.project().is_some() { s.check_designations(std.profile()) } else { vec![] };
    check_pages(std, &pages, &s.devices(), &issues, &|_| vec![])
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    for (n, _) in s.page_list() {
        let _ = s.ensure_loaded(n);
    }
    let base = a.get(2).filter(|x| !x.starts_with("--")).and_then(|d| kxsdk::api::standard::drawing::Standard::load(std::path::Path::new(d))).unwrap_or_default();
    let std = if a.iter().any(|x| x == "--learn") { learn(&base, &s) } else { base };
    if a.iter().any(|x| x == "--learn") {
        for t in &std.texts {
            println!("gelernt {}: {:?} {:?} {:?}", t.kind, t.size, t.font, t.bold);
        }
        println!("gelernt Leitung: {} pt", std.wire_width);
    }
    let f = check(&std, &s);
    for x in &f {
        println!("{:>4} {:<13} {}", x.page, x.rule.name(), x.text);
    }
    println!("{} Befunde", f.len());
}
