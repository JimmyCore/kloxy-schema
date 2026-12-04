//! Probe: Linien eines Blatts in einem x-Bereich (nur lesen).
//! `cargo run -p msformat --example lineprobe -- <project.ewf (a copy!)> <page> [x_min x_max]`
use msformat::session::Session;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let page: i64 = a[2].parse().unwrap();
    let xmin: f64 = a.get(3).and_then(|v| v.parse().ok()).unwrap_or(f64::MIN);
    let xmax: f64 = a.get(4).and_then(|v| v.parse().ok()).unwrap_or(f64::MAX);
    let mut s = Session::open(std::path::Path::new(&a[1])).unwrap();
    s.ensure_loaded(page).unwrap();
    let doc = s.doc(page).unwrap().clone();
    for o in &doc.objects {
        let k = o.raw_kind();
        if !(k == "Line" || k == "Poly" || k == "Point") {
            continue;
        }
        let v = o.raw_nums("line").or_else(|| o.raw_nums("pt")).or_else(|| o.raw_nums("rect")).unwrap_or_default();
        if v.is_empty() {
            continue;
        }
        let xs: Vec<f64> = v.iter().step_by(2).copied().collect();
        if xs.iter().all(|x| *x < xmin || *x > xmax) {
            continue;
        }
        println!(
            "{k} {:?} {}",
            v,
            o.rec.lines.iter().map(|l| format!("{} {}", l.key_str(), l.value_str().trim())).filter(|l| !l.starts_with("line") && !l.starts_with("kind")).collect::<Vec<_>>().join(" | ")
        );
    }
}
