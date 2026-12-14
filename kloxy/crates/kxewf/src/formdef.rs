//! The form of a sheet as a definition of its own: the form objects of a sheet (frame, title block, fields, logo) with
//! empty fields under the head of the sheet without number and dates, so every sheet with the same form gives the same
//! bytes; and the picture of a form with the field texts of one sheet.

use crate::doc::Doc;
use crate::draw::{object_prims, LogoResolver, Prim};
use crate::raw::{Item, ParseError};
use crate::session::{show_logo, Logo};
use kxmodel::form::{self, BookFacts, SheetFacts};
use kxmodel::ElementId;

/// The objects `ids` of `doc` in sheet order, fields emptied, in a document with only the head of `doc` (without
/// number and dates) and these objects.
pub fn form_definition(doc: &Doc, ids: &[ElementId]) -> Vec<u8> {
    // a picture logo goes back to the logo object: the form keeps no pictures, the project keeps the logo
    let mut source = doc.clone();
    crate::session::logo_objects_back(&mut source);
    let mut form = doc.clone();
    let enc = form.enc;
    form.objects = source
        .objs(ids)
        .into_iter()
        .cloned()
        .map(|mut o| {
            if o.raw_kind().starts_with("Feld") {
                o.set_text("", enc);
            }
            o
        })
        .collect();
    form.exts.clear();
    form.raw.items.retain(|i| matches!(i, Item::Section(s) if matches!(s.name(), "HEADER" | "OBJECTS")));
    form.raw.clear_tail();
    if !form.raw.header.is_empty() {
        form.raw.header = head();
    }
    for key in ["number", "create", "modify"] {
        form.set_header(key, "");
    }
    form.to_bytes()
}

/// The binary head of a form: fixed, so who wrote a sheet with which program does not tell its form apart.
fn head() -> Vec<u8> {
    let mut h = vec![0u8, 0, 1, 0];
    h.extend_from_slice(b"xDocv100STRP\n01.01.2000 00:00:00\n0000-P01\nkloxy.ai\nkloxy.ai Formular\nkloxy.ai\n-\nkloxy.ai\n");
    h.resize(255, 0);
    h.push(b'\n');
    h
}

/// The texts the data fields of `doc` show on sheet `number` of `book`, as position and text, only where the field shows
/// something else now. Without `sheet` only the path fields are filled.
pub fn field_updates(doc: &Doc, number: i64, sheet: Option<&SheetFacts>, book: &BookFacts) -> Vec<(usize, String)> {
    doc.objects
        .iter()
        .enumerate()
        .filter(|(_, o)| o.raw_kind().starts_with("Feld"))
        .filter_map(|(i, o)| {
            let k = o.raw_get("kind")?;
            // path number above the path: "sheet.path" from the middle of the field (follows sheet number and division)
            let v = if k.trim() == "Pge_path" {
                let r = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
                form::path_text(number, &doc.header(), r[0] + r[2] / 2.0)
            } else {
                form::field_text(k.trim(), sheet?, book)?
            };
            (o.text().unwrap_or_default() != v).then_some((i, v))
        })
        .collect()
}

/// The primitives of every object of the form `body`, in its order; the field at position `k` shows `texts[k]` where
/// given. Logos come from `logos`.
pub fn form_prims(body: &[u8], texts: &[(usize, String)], logos: &dyn LogoResolver) -> Result<Vec<Vec<Prim>>, ParseError> {
    prims_of(Doc::parse(body)?, texts, logos)
}

/// As [`form_prims`] with the logo of the project: the logo places of the form show `logo`.
pub fn form_prims_with_logo(body: &[u8], texts: &[(usize, String)], logo: Option<&Logo>) -> Result<Vec<Vec<Prim>>, ParseError> {
    let mut doc = Doc::parse(body)?;
    let shown = logo.and_then(|l| show_logo(&mut doc, l));
    prims_of(doc, texts, shown.as_ref().map(|l| l as &dyn LogoResolver).unwrap_or(&()))
}

fn prims_of(mut doc: Doc, texts: &[(usize, String)], logos: &dyn LogoResolver) -> Result<Vec<Vec<Prim>>, ParseError> {
    let enc = doc.enc;
    for (k, t) in texts {
        if let Some(o) = doc.objects.get_mut(*k) {
            o.set_text(t, enc);
        }
    }
    Ok(doc
        .objects
        .iter()
        .map(|o| {
            let mut out = Vec::new();
            object_prims(&doc, o, logos, &mut out);
            out
        })
        .collect())
}
