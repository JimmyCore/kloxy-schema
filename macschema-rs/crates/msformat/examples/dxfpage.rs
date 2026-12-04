//! One page as DXF: dxfpage <project.ewf> <page num> <out.dxf>
use msformat::draw::doc_items_with;
use msformat::lists::ProjectLists;
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = msformat::project::Project::open(std::path::Path::new(&a[1])).unwrap();
    let d = p.load_page(a[2].parse().unwrap()).unwrap();
    let logos: Vec<msformat::raw::Record> = p.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
    let items = doc_items_with(&d, &logos, &ProjectLists::new(&p, &[]));
    let h = d.header();
    std::fs::write(&a[3], msformat::dxf::to_dxf(h.paper[2], h.paper[3], &items)).unwrap();
}
