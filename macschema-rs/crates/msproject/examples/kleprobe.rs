//! Zeigt je Blatt die Klemmen (Symbolart `Kle…`): Bezugspunkt und Abstand zum Nachbarn auf derselben Höhe.
//! `cargo run -p msproject --example kleprobe -- <Schema.ewf>`
use std::collections::BTreeMap;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let mut pitch: BTreeMap<i64, usize> = BTreeMap::new();
    for (n, _) in s.page_list() {
        let _ = s.ensure_loaded(n);
        let Some(doc) = s.doc(n) else { continue };
        let mut rows: BTreeMap<i64, Vec<f64>> = BTreeMap::new();
        for (g0, g1) in doc.groups() {
            let Some(si) = (g0..=g1).find(|i| doc.objects[*i].raw_kind() == "Symb") else { continue };
            let kind = doc.objects[si].raw_get("kind").unwrap_or_default();
            if !kind.contains("Kle") {
                continue;
            }
            let id = (g0..=g1).filter(|&i| doc.objects[i].raw_kind() == "Symb").filter_map(|i| doc.objects[i].raw_int("ext")).next();
            if let Some(p) = doc.objects[si].raw_nums("pt").filter(|v| v.len() >= 2) {
                rows.entry((p[1] * 10.0).round() as i64).or_default().push(p[0]);
            }
            let _ = id;
        }
        for (y, mut xs) in rows {
            xs.sort_by(f64::total_cmp);
            if xs.len() < 2 {
                continue;
            }
            let d: Vec<f64> = xs.windows(2).map(|w| w[1] - w[0]).collect();
            for x in &d {
                *pitch.entry(x.round() as i64).or_default() += 1;
            }
            println!("Blatt {n} y={:.1}: {} Klemmen, Abstände {:?}", y as f64 / 10.0, xs.len(), d.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>());
        }
    }
    println!("Abstände gesamt (pt: Anzahl): {pitch:?}");
}
