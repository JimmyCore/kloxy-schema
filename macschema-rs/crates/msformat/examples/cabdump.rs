//! Items of the CABINET box with kind, tag, type and article size: cabdump <.ewf> <Artikeldaten>
use msformat::project::{rec_index, Project};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = Project::open(std::path::Path::new(&a[1])).unwrap();
    let arts = msformat::library::load_articles(std::path::Path::new(&a[2]));
    let cab = p.main.section("CABINET").expect("CABINET");
    let mut n = 0;
    for r in cab.records() {
        println!("Box {:?}", r.get_str("Box").or(r.get_str("ort")));
        for l in &r.lines {
            if l.key() != b"sym" {
                continue;
            }
            n += 1;
            let v = l.value_str();
            let Ok(id) = v.trim().parse::<i64>() else {
                println!("{n:3} {v}");
                continue;
            };
            let Some(s) = p.sym(id) else {
                println!("{n:3} {id} ?");
                continue;
            };
            let ken = s.get_str("ken").and_then(|k| k.trim().parse().ok()).and_then(|k| p.ken(k));
            let tag = ken.and_then(|k| k.get_str("txt")).unwrap_or_default();
            let typ = s.get_str("typ").unwrap_or_default();
            let art = arts.iter().find(|x| x.typ.trim() == typ.trim());
            let f = |c: &str| art.and_then(|x| x.fields.iter().find(|(k, _)| k == c).map(|(_, v)| v.clone())).unwrap_or_default();
            println!(
                "{n:3} {id:4} kind {:8} tag {:6} typ {:12} B {:>5} H {:>5} T {:>5} sym {:?} rec {}",
                s.get_str("kind").unwrap_or_default(),
                tag,
                typ,
                f("B [mm]"),
                f("H [mm]"),
                f("T [mm]"),
                s.get_str("sym"),
                rec_index(s)
            );
        }
    }
}
