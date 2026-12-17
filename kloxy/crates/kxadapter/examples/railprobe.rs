//! Prints where new rails would go on each page and the rails found per page.
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = kxewf::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let pages: Vec<i64> = s.page_list().iter().map(|p| p.0).collect();
    for n in pages {
        let _ = s.ensure_loaded(n);
        let rails = s.model(n).map(|m| kxsdk::api::wiring::kits::rails_of(&m)).unwrap_or_default();
        let h = s.doc(n).map(|d| d.header().frame);
        let g = kxsdk::api::wiring::kits::rail_geometry(&mut s, n);
        println!("page {n}: frame {h:?} geometry {g:?}");
        for r in rails {
            println!("    {} y={} x0={} x1={}", r.name, r.y, r.x0, r.x1);
        }
    }
}
