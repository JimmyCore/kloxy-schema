//! A list as PDF: the sheets of its table on the form, laid out as the table sheets of the project are.

use kxewf::doc::Doc;
use kxewf::draw::Item;
use kxewf::pdf::{to_pdf, PdfPage};
use kxmodel::form::layout::Form;
use kxmodel::table::{layout, prims, TableSpec};

/// The sheets of `spec` on the form `form` (the bytes of an EWF form), as the pages of a PDF: the frame and title block of
/// the form with the rows in its first list area.
pub fn table_pdf(spec: &TableSpec, form: &[u8]) -> Result<Vec<u8>, String> {
    let doc = Doc::parse(form).map_err(|e| format!("Das Formular ist nicht lesbar: {e}"))?;
    let area = *Form::of("", &kxewf::model::sheet(&doc)).list_areas.first().ok_or("Das Formular hat keine Fläche für Listen.")?;
    let paper = doc.header().paper;
    let frame: Vec<Item> = kxewf::formdef::form_prims(form, &[], &()).map_err(|e| format!("Das Formular ist nicht lesbar: {e}"))?.into_iter().flatten().map(|prim| Item { prim, obj: None }).collect();
    let pages: Vec<PdfPage> = layout(spec, &area)
        .iter()
        .map(|page| {
            let mut items = frame.clone();
            items.extend(prims(page));
            PdfPage { width: paper[2], height: paper[3], items }
        })
        .collect();
    Ok(to_pdf(&pages))
}
