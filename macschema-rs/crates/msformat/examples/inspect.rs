//! Project inspection: consistency of pages vs main.ewm and which
//! page objects carry `sym`.
use msformat::project::Project;
use std::collections::BTreeMap;

fn main() {
    let dir = std::env::args().nth(1).expect("path to .ewf");
    let p = Project::open(std::path::Path::new(&dir)).unwrap();
    println!("pages: {:?}", p.pages.iter().map(|x| (x.index, x.num)).collect::<Vec<_>>());
    let ids: Vec<i64> = p.symbols().map(msformat::project::rec_index).collect();
    let max = ids.iter().max().copied().unwrap_or(0);
    println!("Sym count {} max {} contiguous {}", ids.len(), max, ids.len() as i64 == max);
    let findings = p.check();
    println!("check: {} findings", findings.len());
    for f in findings.iter().take(20) {
        println!("  {f}");
    }
    // Sym ids referenced on pages vs main
    let mut on_pages = std::collections::BTreeSet::new();
    let mut kinds_with_sym: BTreeMap<String, usize> = BTreeMap::new();
    let mut in_group_without_sym: BTreeMap<String, usize> = BTreeMap::new();
    for pg in &p.pages {
        let doc = p.load_page(pg.num).unwrap();
        for (s, e) in doc.groups() {
            for o in &doc.objects[s..=e] {
                if o.raw_int("sym").is_some() {
                    *kinds_with_sym.entry(o.raw_kind()).or_default() += 1;
                } else {
                    *in_group_without_sym.entry(o.raw_kind()).or_default() += 1;
                }
            }
        }
        for o in &doc.objects {
            if o.raw_kind() == "Symb" {
                if let Some(i) = o.raw_int("sym") {
                    on_pages.insert(i);
                }
            }
        }
    }
    let missing: Vec<_> = ids.iter().filter(|i| !on_pages.contains(i)).collect();
    println!("Sym in main but not placed as Symb on a page: {:?}", missing);
    println!("in groups with sym: {kinds_with_sym:?}");
    println!("in groups without sym: {in_group_without_sym:?}");
}
