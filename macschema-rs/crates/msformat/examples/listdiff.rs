//! Shows list rows that refresh_lists would change.
fn rows(d: &msformat::doc::Doc) -> Vec<(String, Vec<String>)> {
    d.objects.iter().filter(|o| o.raw_kind() == "List").map(|o| (o.raw_get("kind").unwrap_or_default(), o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str()).collect())).collect()
}
fn main() {
    let dir = std::env::args().nth(1).unwrap();
    let mut s = msformat::session::Session::open(std::path::Path::new(&dir)).unwrap();
    let nums: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    let before: Vec<_> = nums
        .iter()
        .map(|n| {
            s.ensure_loaded(*n).unwrap();
            rows(s.doc(*n).unwrap())
        })
        .collect();
    s.refresh_lists().unwrap();
    for (i, n) in nums.iter().enumerate() {
        let after = rows(s.doc(*n).unwrap());
        for (a, b) in before[i].iter().zip(after.iter()) {
            if a != b {
                println!("Blatt {n} {}:\n  vorher  {:?}\n  nachher {:?}", a.0, a.1, b.1);
            }
        }
    }
}
