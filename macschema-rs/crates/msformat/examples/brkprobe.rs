//! Lists interruption points of a project: page, kind, ref, sLge text.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    for (n, _) in s.page_list() {
        s.ensure_loaded(n).unwrap();
        let d = s.doc(n).unwrap();
        for (a, b) in d.groups() {
            let objs = &d.objects[a..=b];
            let Some(sy) = objs.iter().find(|o| o.raw_kind() == "Symb" && o.raw_get("kind").map(|k| k.contains("Abb")).unwrap_or(false)) else { continue };
            let lge: Vec<String> = objs.iter().filter(|o| o.raw_kind() == "sLge").map(|o| o.text().unwrap_or_default()).collect();
            let ans: Vec<String> = objs.iter().filter(|o| o.raw_kind() == "sAns").map(|o| o.text().unwrap_or_default()).collect();
            println!("{n} {} ref={:?} ans={ans:?} lge={lge:?}", sy.raw_get("kind").unwrap_or_default().trim(), sy.raw_int("ref"));
        }
    }
}
