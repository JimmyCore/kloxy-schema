//! Output of pages: PDF with clickable references and web links, DXF for other CAD programs, SVG, file names and opening
//! a file with the system's program.

use kxewf::draw::Item;
use kxewf::library::Article;
use kxewf::pdf::{to_pdf_linked, PdfLink, PdfPage};
use kxewf::session::Session;
use kxmodel::PlacementId;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

/// References from a page to a symbol elsewhere: per page the rectangle, the target page and the symbol.
pub type SymbolLinks = HashMap<i64, Vec<([f64; 4], i64, PlacementId)>>;

/// File name for the output: schematic name, for a single page with the page number.
pub fn output_name(title: &str, page: Option<i64>, ext: &str) -> String {
    let t = title.trim_end_matches(".ewf").trim_end_matches(".ewd");
    match page {
        Some(p) => format!("{t}_Blatt_{p}.{ext}"),
        None => format!("{t}.{ext}"),
    }
}

/// PDF of the given pages with their draw lists. References (contact mirrors, continuations) and `symbols` (principle
/// ↔ electrical) jump within the document, web addresses open the browser. Pages that are not loaded are skipped.
pub fn pdf(s: &mut Session, pages: &[(i64, Arc<Vec<Item>>)], symbols: &SymbolLinks) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let mut done = Vec::new();
    for (n, items) in pages {
        let Some(h) = s.doc(*n).map(|d| d.header()) else { continue };
        out.push(PdfPage { width: h.paper[2], height: h.paper[3], items: items.as_ref().clone() });
        done.push(*n);
    }
    if out.is_empty() {
        return Err("Keine Blätter zum Ausgeben.".into());
    }
    let links: Vec<Vec<PdfLink>> = done
        .iter()
        .map(|n| {
            let mut v: Vec<PdfLink> = s.page_links(*n).into_iter().filter_map(|l| Some(PdfLink { rect: l.rect, page: done.iter().position(|m| *m == l.page)?, at: l.at, uri: None })).collect();
            v.extend(s.url_links(*n).into_iter().map(|(rect, u)| PdfLink { rect, uri: Some(u), ..Default::default() }));
            for (rect, pg, sym) in symbols.get(n).cloned().unwrap_or_default() {
                let Some(at) = s.locate(sym).and_then(|(p, _)| s.model(p)).and_then(|m| m.placement(sym).map(|d| d.at)) else {
                    continue;
                };
                if let Some(page) = done.iter().position(|m| *m == pg) {
                    v.push(PdfLink { rect, page, at, uri: None });
                }
            }
            v
        })
        .collect();
    Ok(to_pdf_linked(&out, &links))
}

/// Page `page` as DXF (R12, millimetres).
pub fn dxf(s: &Session, page: i64, items: &[Item]) -> Result<Vec<u8>, String> {
    let h = s.doc(page).map(|d| d.header()).ok_or("Blatt nicht gefunden.")?;
    Ok(kxewf::dxf::to_dxf(h.paper[2], h.paper[3], items))
}

/// Page `page` as SVG; list pages with their content (article data from `articles`, only called for them), cabinet
/// and terminal views included.
pub fn svg(s: &Session, page: i64, articles: impl FnOnce() -> Arc<Vec<Article>>) -> Result<String, String> {
    let doc = s.doc(page).ok_or("Blatt nicht gefunden.")?;
    let lists = s.model(page).is_some_and(|m| !m.tables.is_empty());
    Ok(match s.project() {
        Some(p) if lists => {
            let arts = articles();
            let lookup = |id: &str| s.symbol_lookup.as_ref().and_then(|f| f(id));
            kxewf::svg::to_svg_with(doc, &s.logos(), &kxewf::lists::ProjectLists::new(p, &arts).with_symbols(&lookup))
        }
        _ => kxewf::svg::to_svg(doc, &s.logos()),
    })
}

/// Opens a file with the system's program for it.
pub fn open_with_system(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}
