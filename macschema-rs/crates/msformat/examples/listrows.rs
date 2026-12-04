//! Row values and columns of List objects.
fn main() {
    let f = std::env::args().nth(1).unwrap();
    let d = msformat::doc::Doc::load(std::path::Path::new(&f)).unwrap();
    for o in d.objects.iter().filter(|o| o.kind() == "List") {
        let rows: Vec<String> = o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str()).collect();
        let cols: Vec<String> = o.rec.lines.iter().filter(|l| l.key() == b"column").map(|l| l.value_str()).collect();
        println!("{} first {:?} rows({}) {:?}\n  cols {:?}", o.get("kind").unwrap_or_default(), o.get("first"), rows.len(), rows.iter().take(40).collect::<Vec<_>>(), cols);
    }
}
