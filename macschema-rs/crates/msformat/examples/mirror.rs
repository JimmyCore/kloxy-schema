//! Shows contact mirror texts that differ from the rule.
use msformat::project::rec_index;
use msformat::session::xref::que_slots;
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let p = msformat::project::Project::open(std::path::Path::new(&dir)).unwrap();
    for pg in &p.pages {
        let d = p.load_page(pg.num).unwrap();
        for (s, e) in d.groups() {
            let Some(id) = d.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")) else { continue };
            let Some(r) = p.sym(id) else { continue };
            let slots = que_slots(r);
            let ques: Vec<_> = d.objects[s..=e].iter().filter(|o| o.raw_kind() == "sQue").collect();
            for (q, (k, c)) in ques.iter().zip(slots.iter()) {
                let want = c.and_then(|c| p.sym(c)).and_then(|x| x.get_str("lage")).map(|l| format!("/{}", l.trim())).unwrap_or_default();
                let have = q.text().unwrap_or_default();
                if want != have {
                    println!("Blatt {} Sym {} slot {k} contact {:?}: page {:?} rule {:?} (kind on page {:?})", pg.num, rec_index(r), c, have, want, q.raw_get("kind"));
                }
            }
        }
    }
}
