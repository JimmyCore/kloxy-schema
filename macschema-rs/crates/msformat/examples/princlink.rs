//! Probe: how a principle symbol is linked to its electrical device (sub symbol of the master).
//! `cargo run -p msformat --example princlink -- <project.ewf (a copy!)> <page> [max]`
//! Prints for every `Symb` on the page: the Sym record, the master record and the page objects of the symbol.

use msformat::session::Session;

fn lines(r: &msformat::raw::Record) -> Vec<String> {
    r.lines.iter().map(|l| String::from_utf8_lossy(&l.text).trim_end().to_string()).collect()
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let page: i64 = a[2].parse().unwrap();
    let max: usize = a.get(3).and_then(|m| m.parse().ok()).unwrap_or(6);
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    s.ensure_loaded(page).unwrap();
    let doc = s.doc(page).unwrap().clone();
    let p = s.project().unwrap();
    let mut shown = 0;
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        let Some(sym) = o.raw_int("sym") else { continue };
        let Some(r) = p.sym(sym) else { continue };
        let master = msformat::session::xref::master_of(r);
        if master.is_none() {
            continue;
        }
        shown += 1;
        if shown > max {
            break;
        }
        println!("==== Symb sym {sym}: {:?}", lines(&o.rec));
        println!("Sym {sym}: {:?}", lines(r));
        if let Some(m) = master.and_then(|m| p.sym(m)) {
            println!("Master {:?}: {:?}", master, lines(m));
            let mp = m.get_str("pge").and_then(|g| g.trim().parse::<i64>().ok()).and_then(|g| p.page_by_index(g)).map(|x| x.num);
            if let Some(mp) = mp {
                if let Ok(md) = msformat::project::Project::open(std::path::Path::new(&a[1])).unwrap().load_page(mp) {
                    for x in md.objects.iter().filter(|x| x.raw_int("sym") == master) {
                        println!("  [{mp}] {}: {:?} = {:?}", x.raw_kind(), lines(&x.rec), x.text());
                    }
                }
            }
        }
        if let Some(k) = r.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)) {
            println!("Ken: {:?}", lines(k));
        }
        for x in doc.objects.iter().filter(|x| x.raw_kind() != "Symb" && x.raw_int("sym") == Some(sym)) {
            println!("  {}: {:?}", x.raw_kind(), lines(&x.rec));
        }
    }
    // unlinked symbols on the page (no master): count and kinds
    let mut free: std::collections::BTreeMap<String, usize> = Default::default();
    for o in doc.objects.iter().filter(|o| o.raw_kind() == "Symb") {
        if let Some(r) = o.raw_int("sym").and_then(|y| p.sym(y)) {
            if msformat::session::xref::master_of(r).is_none() {
                let n = free.entry(r.get_str("kind").unwrap_or_default().trim().to_string()).or_default();
                *n += 1;
                if *n <= 2 {
                    let y = o.raw_int("sym").unwrap_or(0);
                    println!("frei: Symb {:?}\n  Sym {:?}", lines(&o.rec), lines(r));
                    for x in doc.objects.iter().filter(|x| x.raw_kind() != "Symb" && x.raw_int("sym") == Some(y)) {
                        println!("  {}: {:?} = {:?}", x.raw_kind(), lines(&x.rec), x.text());
                    }
                }
            }
        }
    }
    println!("ohne Master: {free:?}");
}
