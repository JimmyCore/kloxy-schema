//! Wie lange dauert der Aufbau des Modells eines Blatts? `modelzeit <Schema.ewf> [Blatt …]`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let pages: Vec<i64> = if a.len() > 2 { a[2..].iter().filter_map(|x| x.parse().ok()).collect() } else { s.page_list().iter().map(|p| p.0).collect() };
    let (mut total, mut objs, mut worst) = (std::time::Duration::ZERO, 0usize, (std::time::Duration::ZERO, 0i64, 0usize));
    for p in &pages {
        if s.ensure_loaded(*p).is_err() {
            continue;
        }
        let doc = s.doc(*p).unwrap();
        let t = std::time::Instant::now();
        let n = 20;
        for _ in 0..n {
            std::hint::black_box(msformat::model::sheet(doc));
        }
        let d = t.elapsed() / n;
        total += d;
        objs += doc.objects.len();
        if d > worst.0 {
            worst = (d, *p, doc.objects.len());
        }
    }
    println!(
        "{} Blätter, {} Objekte: Modell aller Blätter {:?}, im Mittel {:?} je Blatt, am längsten Blatt {} ({} Objekte) {:?}",
        pages.len(),
        objs,
        total,
        total / pages.len().max(1) as u32,
        worst.1,
        worst.2,
        worst.0
    );
}
