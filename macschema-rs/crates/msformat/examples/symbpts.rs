//! Prints the devices of a page: kind, insertion point. `symbpts <file.ewd>`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let d = msformat::doc::Doc::load(std::path::Path::new(&a[1])).unwrap();
    for (s, e) in d.groups() {
        if let Some(o) = d.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb") {
            let bmk = d.objects[s..=e].iter().find(|o| o.raw_kind() == "sKen").and_then(|o| o.text()).unwrap_or_default();
            println!("{s}-{e} {} {:?} {bmk}", o.raw_get("kind").unwrap_or_default().trim(), o.raw_nums("pt"));
        }
    }
}
