//! Listet die Geräte einer Seite (Art, Kennzeichen, Einfügepunkt, Symbol-Id) von oben nach unten.
//! `cargo run -p msproject --example pageprobe -- <Schema.ewf> <Blatt>`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let n: i64 = a[2].parse().unwrap();
    s.ensure_loaded(n).unwrap();
    let doc = s.doc(n).unwrap();
    let h = doc.header();
    println!("Blatt {n}: Papier {:?} Rahmen {:?} Nullpunkt {:?}", h.paper, h.frame, h.zero);
    let mut rows = Vec::new();
    for (g0, g1) in doc.groups() {
        let Some(si) = (g0..=g1).find(|i| doc.objects[*i].raw_kind() == "Symb") else { continue };
        let o = &doc.objects[si];
        let kind = o.raw_get("kind").unwrap_or_default().trim().to_string();
        let tag = (g0..=g1).map(|i| &doc.objects[i]).find(|x| x.raw_kind() == "sKen").and_then(|x| x.text()).unwrap_or_default().trim().to_string();
        let pt = o.raw_nums("pt").unwrap_or_default();
        let id = msproject::symstyle::placed_id(doc, si).unwrap_or_default();
        let b = doc.objects[g0].raw_nums("bound").unwrap_or_default();
        rows.push((pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0), kind, tag, id, b));
    }
    rows.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    for (y, x, kind, tag, id, b) in rows {
        println!("y={y:>6.1} x={x:>6.1} {kind:<9} {tag:<8} {id:<8} bound {b:?}");
    }
}
