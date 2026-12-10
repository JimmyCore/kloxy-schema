//! `insert.date`: the sheet date as text.

use crate::commands::CommandOut;
use crate::draw::tools::Tool;
use crate::out::{no, ok};
use crate::workspace::Workspace;
use kxmodel::edit::Edit;

/// Date in the format of the sheet (`date` in the header, else `d.M.yy`).
pub fn date_text(w: &Workspace, page: i64) -> String {
    w.doc.session.as_ref().map(|s| s.date_text(page)).unwrap_or_default()
}

/// `insert.date`: date as text. Without argument: switches the text tool on; the UI fills the text field with
/// `date_text` (the message names the date). With argument `x,y`: inserts the date there at once (one undo step).
pub fn insert_date(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let page = w.view.sel_page();
    let d = date_text(w, page);
    if d.trim().is_empty() {
        return no(w, "Das Datum ist nicht verfügbar.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if a.is_empty() {
        w.set_tool(Tool::Text);
        return ok(w, format!("DATUM {d}: auf die Stelle für das Datum klicken"), vec![]);
    }
    let Some((x, y)) = a.split_once(',').and_then(|(x, y)| Some((crate::base::num::parse_f64(x)?, crate::base::num::parse_f64(y)?))) else {
        return no(w, "Stelle für das Datum erwartet als „x,y“.");
    };
    let (g, _) = w.doc.grid_of(page);
    let g = g.max(1.0);
    let at = [(x / g).round() * g, (y / g).round() * g];
    w.doc.checkpoint();
    let Some(i) = w.doc.session.as_mut().and_then(|s| kxsdk::ops::apply(s, page, |sheet| Edit::AddText { sheet, at, text: d.clone(), size: 12.0 }).ok()).and_then(|a| a.new.first().copied()) else {
        w.doc.drop_checkpoint();
        return no(w, "Datum einfügen nicht möglich.");
    };
    w.select_ids(page, [i]);
    w.doc.touch(page);
    ok(w, format!("Datum {d} eingefügt."), vec![page])
}
