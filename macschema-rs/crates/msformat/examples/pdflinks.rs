//! Writes a project as PDF with clickable cross references: `pdflinks <project.ewf> <out.pdf>`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let mut s = msformat::session::Session::open(std::path::Path::new(&a[1])).unwrap();
    let pages: Vec<i64> = s.page_list().into_iter().map(|p| p.0).collect();
    let mut pp = Vec::new();
    let mut links = Vec::new();
    for n in &pages {
        s.ensure_loaded(*n).unwrap();
        let ls = s.page_links(*n);
        let d = s.doc(*n).unwrap();
        let h = d.header();
        pp.push(msformat::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items: msformat::draw::doc_items(d, &s.logos()) });
        links.push(ls.into_iter().filter_map(|l| Some(msformat::pdf::PdfLink { rect: l.rect, page: pages.iter().position(|p| *p == l.page)?, at: l.at, uri: None })).collect::<Vec<_>>());
    }
    std::fs::write(&a[2], msformat::pdf::to_pdf_linked(&pp, &links)).unwrap();
    println!("{} pages, {} links", pp.len(), links.iter().map(|v| v.len()).sum::<usize>());
}
