//! Overview of the sheet layout of a schematic: at which heights lie which kinds of devices?
//! `cargo run -p kxadapter --example layoutprobe -- <Schema.ewf> [Blatt]`
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let only: Option<i64> = a.get(2).and_then(|x| x.parse().ok());
    let pages: Vec<(i64, String)> = s.page_list();
    // kind → height (rounded to 10, relative to the bottom frame edge) → count
    let mut hist: BTreeMap<String, BTreeMap<i64, usize>> = BTreeMap::new();
    let mut frames: BTreeMap<String, usize> = BTreeMap::new();
    for (n, title) in pages {
        if only.is_some_and(|o| o != n) || s.ensure_loaded(n).is_err() {
            continue;
        }
        let Some(doc) = s.doc(n) else { continue };
        let h = doc.header();
        *frames.entry(format!("Papier {:?} Rahmen {:?} Null {:?} Pfadbreite {:.1} erster Pfad {}", h.paper, h.frame, h.zero, h.path_width(), h.first_path())).or_default() += 1;
        let mut kinds: BTreeMap<String, Vec<(f64, f64)>> = BTreeMap::new();
        for (g0, g1) in doc.groups() {
            let Some(o) = (g0..=g1).map(|i| &doc.objects[i]).find(|o| o.raw_kind() == "Symb") else { continue };
            let kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
            let Some(p) = o.raw_nums("pt").filter(|v| v.len() >= 2) else { continue };
            kinds.entry(kind.clone()).or_default().push((p[0], p[1]));
            *hist.entry(kind).or_default().entry(((p[1] - h.frame[1]) / 10.0).round() as i64 * 10).or_default() += 1;
        }
        if only.is_some() {
            println!("Blatt {n} „{title}“");
            for (k, v) in &kinds {
                let mut ys: Vec<f64> = v.iter().map(|p| p.1).collect();
                ys.sort_by(f64::total_cmp);
                ys.dedup();
                println!("  {k:<10} n={:<3} y={:?}", v.len(), ys);
            }
            println!("  Schienen: {:?}", kxsdk::api::wiring::kits::rails_of(&kxewf::model::sheet(doc)).iter().map(|r| (r.name.clone(), r.y, r.x0, r.x1)).collect::<Vec<_>>());
            println!("  Klemmenreihen: {:?}", kxewf::model::sheet(doc).terminal_rows().iter().map(|r| (r.0, r.1.len())).collect::<Vec<_>>());
            println!("  Aufbau: {:?}", s.model(n).as_deref().and_then(kxsdk::api::wiring::feeder::layout_of));
        }
    }
    // the learned layout as the agents get it
    let near = only.unwrap_or(1);
    let t = std::time::Instant::now();
    let a = kxsdk::api::standard::sheet_layout::learn(&mut s, near);
    println!("Aufbau um Blatt {near} ({:?}): {a:?}", t.elapsed());
    if let Some(doc) = s.doc(near) {
        println!("{}", a.for_page(&kxewf::model::sheet(doc)).brief(&doc.header()));
        println!("Stand Blatt {near}: {}", kxsdk::api::standard::sheet_layout::page_state(&kxewf::model::sheet(doc)));
        for (h, m) in kxsdk::api::standard::sheet_layout::check(&a, &kxewf::model::sheet(doc), kxmodel::ElementId::from_u32(0)).into_iter().take(8) {
            println!("  Befund {h}: {m}");
        }
    }
    for (f, n) in &frames {
        println!("{n:>4} × {f}");
    }
    if only.is_none() {
        for (k, m) in &hist {
            let total: usize = m.values().sum();
            if total < 8 {
                continue;
            }
            let mut top: Vec<(&i64, &usize)> = m.iter().collect();
            top.sort_by(|a, b| b.1.cmp(a.1));
            println!("{k:<10} n={total:<5} {}", top.iter().take(8).map(|(y, c)| format!("{y}:{c}")).collect::<Vec<_>>().join("  "));
        }
    }
}
