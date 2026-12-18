//! A list as PDF: the sheets of its table on an EWF form, laid out as the table sheets of the project are.

use kxewf::doc::Doc;
use kxewf::formdef::{field_updates, form_prims_with_logo};
use kxmodel::draw::Item;
use kxmodel::form::layout::{Form, ListArea};
use kxmodel::form::{BookFacts, SheetFacts};
use kxmodel::table::{layout, prims, TableSpec};
use kxprint::pdf::{to_pdf, PdfPage};

/// What the title block of the sheets shows besides their title: where the sheets would stand in the book.
#[derive(Clone, Debug, Default)]
pub struct PdfSheets {
    /// number of the first sheet; the others follow
    pub first: i64,
    /// the numbers of the sheets the book has already
    pub book: Vec<i64>,
    pub plant: String,
    pub place: String,
    pub project: [String; 3],
    /// the day, `yyyy-mm-dd`
    pub day: String,
    /// the logo the sheets show
    pub logo: Option<kxkxp::file::LogoRec>,
}

/// The sheets of `spec` on the form `form` (the bytes of an EWF form), as the pages of a PDF: the frame and title block of
/// the form with the rows in its first list area. The title block shows what the same sheets in the book would.
pub fn table_pdf(spec: &TableSpec, form: &[u8], at: &PdfSheets) -> Result<Vec<u8>, String> {
    Ok(to_pdf(&table_pages(spec, form, at, None)?))
}

/// The pages of [`table_pdf`]; the rows in `area`, else in the first list area of the form.
pub fn table_pages(spec: &TableSpec, form: &[u8], at: &PdfSheets, area: Option<ListArea>) -> Result<Vec<PdfPage>, String> {
    let unreadable = |e: &dyn std::fmt::Display| format!("Das Formular ist nicht lesbar: {e}");
    let doc = Doc::parse(form).map_err(|e| unreadable(&e))?;
    let area = match area {
        Some(a) => a,
        None => *Form::of("", &kxewf::model::sheet(&doc)).list_areas.first().ok_or("Das Formular hat keine Fläche für Listen.")?,
    };
    let pages = layout(spec, &area).iter().map(|page| (page.title.clone(), prims(page))).collect();
    framed_pages(&doc, form, at, "-", pages)
}

/// Lay out flowing report text inside the same frame and title block as project lists.
pub fn report_pdf(form: &[u8], at: &PdfSheets, area: Option<ListArea>, revision: &str, layout: impl FnOnce(kxmodel::Rect) -> Vec<Vec<Item>>) -> Result<Vec<u8>, String> {
    let doc = Doc::parse(form).map_err(|e| format!("Das Formular ist nicht lesbar: {e}"))?;
    let definition = Form::of("", &kxewf::model::sheet(&doc));
    let rect = area.or_else(|| definition.list_areas.first().copied()).map_or(definition.drawing_area, |a| a.rect);
    if rect[2] - rect[0] < 120. || rect[3] - rect[1] < 90. {
        return Err("Formularfläche für die Funktionsbeschreibung zu klein.".into());
    }
    let pages = layout(rect).into_iter().map(|items| ("Funktionsbeschreibung".to_string(), items)).collect();
    Ok(to_pdf(&framed_pages(&doc, form, at, revision, pages)?))
}

fn framed_pages(doc: &Doc, form: &[u8], at: &PdfSheets, revision: &str, pages: Vec<(String, Vec<Item>)>) -> Result<Vec<PdfPage>, String> {
    let paper = doc.header().paper;
    let logo = at.logo.as_ref().and_then(super::logo_of);
    let mut numbers = at.book.clone();
    numbers.extend((0..pages.len() as i64).map(|k| at.first + k));
    numbers.sort_unstable();
    numbers.dedup();
    let book = BookFacts { numbers, project: at.project.clone(), data: None };
    let mut out = Vec::new();
    for (k, (title, content)) in pages.into_iter().enumerate() {
        let number = at.first + k as i64;
        let facts = SheetFacts { number, title, plant: at.plant.clone(), place: at.place.clone(), index: revision.into(), created: at.day.clone() };
        let texts = field_updates(doc, number, Some(&facts), &book);
        let mut items: Vec<Item> = form_prims_with_logo(form, &texts, logo.as_ref()).map_err(|e| format!("Formular: {e}"))?.into_iter().flatten().map(|prim| Item { prim, obj: None }).collect();
        items.extend(content);
        out.push(PdfPage { width: paper[2], height: paper[3], items });
    }
    Ok(out)
}
