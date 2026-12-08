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
                let sym = d.ids().get(i).and_then(|id| s.placement_of_object(*n, kxmodel::ElementId::from_u32(*id)));
                let kind = sym.and_then(|y| s.devices().placement(y).map(|p| format!("{:?}/{:?}", p.class, p.role))).unwrap_or_default();
                println!("Blatt {n} obj {i} {k} '{t}' sym {sym:?} {kind} -> {:?}", tg.iter().map(|x| (x.page, x.label.clone())).collect::<Vec<_>>());
            }
        }
    }
    println!("ok {ok}, falsch/leer {bad}");
}
