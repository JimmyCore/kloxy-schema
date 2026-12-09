//! Probe: Anlage kopieren (`H12` → `H13`) in einem Schema und zeigen, was entsteht. Schreibt nichts.
//! `cargo run -p kxcore --example anlagekopie -- <Schema.ewf> H12 H13`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = kxcore::Workspace::open(std::path::Path::new(&a[1]));
    let (from, to) = (a[2].clone(), a[3].clone());
    println!("Anlagen: {:?}", w.doc.plants_by_title());
    let src: Vec<i64> = w.doc.plant_page_list(&from);
    let gate = |w: &mut kxcore::Workspace| kxsdk::tools::gate_snapshot(w.doc.session.as_mut().unwrap(), None, &[]).0;
    let before = gate(&mut w);
    println!("vorher 131/132: {:?}", before.iter().filter(|f| f.contains("Blatt 131") || f.contains("Blatt 132")).collect::<Vec<_>>());
    let t = std::time::Instant::now();
    let (out, map) = w.pages_copy(&src, None, &[(from.clone(), to.clone())]).unwrap();
    println!("{} ({:?}) {:?}", out.message, t.elapsed(), map);
    let s = w.doc.session.as_mut().unwrap();
    for (_, n) in &map {
        s.ensure_loaded(*n).unwrap();
        let doc = s.doc(*n).unwrap();
        let title = s.page_list().into_iter().find(|p| p.0 == *n).unwrap().1;
        let tags: Vec<String> = doc.objects.iter().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).collect();
        let left: Vec<String> = doc.objects.iter().filter_map(|o| o.text()).filter(|t| t.contains(&from)).collect();
        println!("Blatt {n} „{title}“: Kennzeichen {tags:?}; noch {from}: {left:?}");
    }
    let after = gate(&mut w);
    let new: Vec<&String> = after.difference(&before).collect();
    println!("Befunde vorher {}, nachher {}, neu {}: {:?}", before.len(), after.len(), new.len(), new.iter().take(25).collect::<Vec<_>>());
}
