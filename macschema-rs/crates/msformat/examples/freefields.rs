//! Free form fields (Feld kind 0) with nearest label.
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let d = msformat::doc::Doc::load(std::path::Path::new(&f)).unwrap();
    let labels: Vec<([f64; 4], String)> = d.objects.iter().filter(|o| o.raw_kind() == "Text_lck").filter_map(|o| Some((o.raw_nums("rect").map(|v| [v[0], v[1], v[2], v[3]])?, o.text()?))).collect();
    for o in &d.objects {
        if !o.raw_kind().starts_with("Feld") {
            continue;
        }
        let k = o.raw_get("kind").unwrap_or_default();
        let r = o.raw_nums("rect").unwrap();
        // label: nearest text left in same row or above
        let best = labels.iter().min_by(|a, b| {
            let da = (a.0[0] + a.0[2] - r[0]).abs() + (a.0[1] - r[1]).abs() * 2.0;
            let db = (b.0[0] + b.0[2] - r[0]).abs() + (b.0[1] - r[1]).abs() * 2.0;
            da.partial_cmp(&db).unwrap()
        });
        println!("{:12} rect {:?} text {:?} label {:?}", k.trim(), r, o.text(), best.map(|b| &b.1));
    }
}
