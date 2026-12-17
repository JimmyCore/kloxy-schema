//! Prinzipschema: Aggregate, Datenpunkte, Rohre, Kette zum Stromlaufplan.

mod befehle;
mod follow;
mod kette;
mod kloxy;

use kxcore::Workspace;
use kxmodel::edit::SheetEdit;
use kxmodel::{ElementId, PlacementId};

/// Adds the empty sheet `num` titled `title` on the form of sheet `like`; with `principle` it is a principle sheet.
pub(super) fn add_sheet(w: &mut Workspace, num: i64, title: &str, like: i64, principle: bool) {
    let sheet = w.doc.sheet_id(like).expect("the sheet to take the form from");
    let form = w.doc.edit(like, |s| Ok(s.form_definition(sheet))).expect("form read").value.expect("a form");
    w.doc.edit(like, |s| s.apply_sheet(&SheetEdit::Add { number: num, title: title.to_string(), form }).map(|_| ())).expect("sheet added");
    if principle {
        let r = kxcore::exec_arg(w, "sheet.kind", Some(&format!("blatt={num};art=prinzip")));
        assert!(r.ok, "{}", r.message);
    }
}

/// Places the symbol `file` on page `page` at `at`: its placement and all its parts.
pub(super) fn place_symbol(w: &mut Workspace, page: i64, file: &kxmodel::symbol::SymbolDefinition, at: [f64; 2]) -> (PlacementId, Vec<ElementId>) {
    let ids = w.doc.edit(page, |s| kxsdk::api::ops::place(s, page, file, at, None)).expect("symbol placed").value;
    let m = w.doc.model(page).unwrap();
    let sym = ids.iter().find_map(|id| m.device_of(*id).and_then(|d| d.placement)).expect("the symbol is a device");
    (sym, ids)
}

/// The text of field `field` of a placement as the sheet shows it.
pub(super) fn field(w: &Workspace, page: i64, sym: PlacementId, field: &kxmodel::Field) -> Option<String> {
    w.doc.model(page)?.dev_texts().find(|t| t.placement == Some(sym) && &t.field == field).map(|t| t.text.clone())
}
