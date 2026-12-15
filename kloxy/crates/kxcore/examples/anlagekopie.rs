//! Probe: Anlage kopieren (`H12` → `H13`) in einem Schema und zeigen, was entsteht. Schreibt nichts.
//! `cargo run -p kxcore --example anlagekopie -- <Schema.ewf oder .kxs> H12 H13`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut w = kxcore::Workspace::open(std::path::Path::new(&a[1]));
    let (from, to) = (a[2].clone(), a[3].clone());
    println!("Anlagen: {:?}", w.doc.plants_by_title());
    let src: Vec<i64> = w.doc.plant_page_list(&from);
    let gate = |w: &mut kxcore::Workspace| w.doc.problems().iter().map(|p| format!("{p:?}")).collect::<std::collections::HashSet<String>>();
    let before = gate(&mut w);
    println!("vorher 131/132: {:?}", before.iter().filter(|f| f.contains("Blatt 131") || f.contains("Blatt 132")).collect::<Vec<_>>());
    let t = std::time::Instant::now();
    let (out, map) = w.pages_copy(&src, None, &[(from.clone(), to.clone())]).unwrap();
    println!("{} ({:?}) {:?}", out.message, t.elapsed(), map);
    for (_, n) in &map {
        let title = w.doc.page_props(*n).map(|p| p.title).unwrap_or_default();
        let m = w.doc.model(*n).unwrap();
        let tags: Vec<String> = m.devices.iter().map(|d| d.tag()).collect();
        let texts = m.dev_texts().map(|t| t.text.clone()).chain(m.texts.iter().map(|t| t.text.clone())).chain(m.loose_texts.iter().map(|t| t.text.clone()));
        let left: Vec<String> = texts.filter(|t| t.contains(&from)).collect();
        println!("Blatt {n} „{title}“: Kennzeichen {tags:?}; noch {from}: {left:?}");
    }
    let after = gate(&mut w);
    let new: Vec<&String> = after.difference(&before).collect();
    println!("Befunde vorher {}, nachher {}, neu {}: {:?}", before.len(), after.len(), new.len(), new.iter().take(25).collect::<Vec<_>>());
}
