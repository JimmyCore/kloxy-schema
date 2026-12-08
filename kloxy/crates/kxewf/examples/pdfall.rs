//! All pages of a project as one PDF: pdfall <project.ewf> <out.pdf> [Artikeldaten]
use kxewf::draw::doc_items_with;
use kxewf::lists::ProjectLists;
use kxewf::pdf::{to_pdf, PdfPage};
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let p = kxewf::project::Project::open(std::path::Path::new(&a[1])).unwrap();
    let arts = a.get(3).map(|d| kxewf::library::load_articles(std::path::Path::new(d))).unwrap_or_default();
    let lists = ProjectLists::new(&p, &arts);
    let logos: Vec<kxewf::raw::Record> = p.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
    let pages: Vec<PdfPage> = p
        .pages
        .iter()
        .map(|pg| {
            let d = p.load_page(pg.num).unwrap();
            let h = d.header();
            PdfPage { width: h.paper[2], height: h.paper[3], items: doc_items_with(&d, &logos, &lists) }
        })
        .collect();
    std::fs::write(&a[2], to_pdf(&pages)).unwrap();
    println!("{} Seiten", pages.len());
}
