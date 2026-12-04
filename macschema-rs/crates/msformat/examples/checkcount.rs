//! checkcount <project.ewf>: Befunde der Verbindungsprüfung nach Art gezählt
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let t = std::time::Instant::now();
    let f = s.check_connections().unwrap();
    let mut m: std::collections::BTreeMap<String, usize> = Default::default();
    for x in &f {
        let k: String = x.text.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
        let k = k.split(" von ").next().unwrap_or("").chars().take(70).collect::<String>();
        *m.entry(format!("{:?} {k}", x.severity)).or_default() += 1;
    }
    let mut v: Vec<_> = m.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1));
    for (k, n) in v.iter().take(25) {
        println!("{n:5}  {k}");
    }
    println!("{} Befunde, {:?}", f.len(), t.elapsed());
    if let (Some("alle"), Some(t)) = (a.get(2).map(|s| s.as_str()), a.get(3)) {
        for x in f.iter().filter(|x| x.text.contains(t.as_str())).take(40) {
            println!("  {} {:?} {:?}", x.page, x.at, x.objs);
        }
    }
    if let Some(pg) = a.get(2).and_then(|v| v.parse::<i64>().ok()) {
        for x in f.iter().filter(|x| x.page == pg) {
            println!("  {:?} {:?} {:?} {}", x.severity, x.at, x.objs, x.text);
        }
    }
}
