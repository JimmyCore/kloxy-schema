//! Lists Feld objects (kind, text) of all pages of a project.
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let p = msformat::project::Project::open(std::path::Path::new(&dir)).unwrap();
    for (k, v) in ["txt", "tx1", "tx2", "logo", "pages"].iter().map(|k| (k, p.header(k))) {
        println!("HEADER {k} = {v:?}");
    }
    for pg in &p.pages {
        let d = p.load_page(pg.num).unwrap();
        let r = p.main.section("PAGES").unwrap().records().find(|r| msformat::project::rec_index(r) == pg.index).unwrap();
        println!("--- Blatt {} Pge: {:?}", pg.num, r.lines.iter().map(|l| l.value_str()).collect::<Vec<_>>());
        for o in &d.objects {
            if o.raw_kind().starts_with("Feld") {
                let k = o.raw_get("kind").unwrap_or_default();
                if k.trim() != "0" {
                    print!("  {}={:?}", k.trim(), o.text().unwrap_or_default());
                }
            }
        }
        println!();
    }
}
