//! Where is the article type stored? sTyp text vs Symb typ vs Sym typ.
use std::collections::BTreeMap;
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let p = msformat::project::Project::open(std::path::Path::new(&dir)).unwrap();
    let mut stats: BTreeMap<String, usize> = BTreeMap::new();
    for pg in &p.pages {
        let d = p.load_page(pg.num).unwrap();
        for (s, e) in d.groups() {
            let g = &d.objects[s..=e];
            let symb = g.iter().find(|o| o.raw_kind() == "Symb");
            let styp = g.iter().find(|o| o.raw_kind() == "sTyp").and_then(|o| o.text());
            let btyp = symb.and_then(|o| o.raw_get("typ"));
            let id = symb.and_then(|o| o.raw_int("sym")).unwrap_or(0);
            let mtyp = p.sym(id).and_then(|r| r.get_str("typ"));
            let has_styp_obj = g.iter().any(|o| o.raw_kind() == "sTyp");
            let key =
                format!("sTypObj={} sTypText={} SymbTyp={} SymTyp={} equal(symb,sym)={} equal(stext,sym)={}", has_styp_obj, styp.is_some(), btyp.is_some(), mtyp.is_some(), btyp == mtyp, styp == mtyp);
            *stats.entry(key).or_default() += 1;
        }
    }
    for (k, v) in stats {
        println!("{v:4}  {k}");
    }
}
