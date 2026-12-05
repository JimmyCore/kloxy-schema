//! Checks every reference text of a project: does the link lead to the page it shows?
//! `linkprobe <project.ewf>`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).collect();
    for n in &pages {
        s.ensure_loaded(*n).unwrap();
    }
    let (mut ok, mut bad) = (0, 0);
    for n in &pages {
        let d = s.doc(*n).unwrap().clone();
        for (i, o) in d.objects.iter().enumerate() {
            let k = o.raw_kind();
            if k != "sQue" && k != "sLge" {
                continue;
            }
            let t = o.text().unwrap_or_default();
            let t = t.trim();
            let Some(want) = t.strip_prefix('/').and_then(|r| r.split('.').next()).and_then(|p| p.parse::<i64>().ok()) else { continue };
            let tg = s.link_targets_slots(*n, i);
            if tg.iter().any(|x| x.page == want) {
                ok += 1;
            } else {
                bad += 1;
                let sym = s.sym_of_object_slots(*n, i);
                let kind = sym.and_then(|y| s.project().unwrap().sym(y)).and_then(|r| r.get_str("kind")).unwrap_or_default();
                println!("Blatt {n} obj {i} {k} '{t}' sym {sym:?} {} -> {:?}", kind.trim(), tg.iter().map(|x| (x.page, x.label.clone())).collect::<Vec<_>>());
            }
        }
    }
    println!("ok {ok}, falsch/leer {bad}");
}
