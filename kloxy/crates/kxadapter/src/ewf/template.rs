//! Sheet templates and EWF: a page of an EWF project, or a template page file (`.ewd`), read as a kloxy sheet template.

use super::{capture, form_rec, macro_register};
use kxewf::session::Session;
use kxkxp::template::SheetTemplate;
use kxmodel::{ElementId, FormKind};
use std::path::Path;

/// Page `page` of `s` as a sheet template: its form, everything drawn on it, its title and the kind the person chose.
/// A page file of its own (a template page, no project) has no register: its devices are read off the sheet.
pub fn template_of(s: &mut Session, page: i64) -> Result<SheetTemplate, String> {
    s.ensure_loaded(page).map_err(|e| e.to_string())?;
    let m = s.model(page).ok_or_else(|| format!("Das Blatt {page} gibt es nicht."))?;
    let ids: Vec<ElementId> = m.order.iter().copied().filter(|id| !m.form.contains(id)).collect();
    let mut drawing = capture(s, page, &ids).ok_or_else(|| format!("Das Blatt {page} lässt sich nicht lesen."))?;
    if s.project().is_none() {
        let (devices, placements) = macro_register(&m, &drawing);
        drawing.devices = devices;
        drawing.placements = placements;
    }
    let form = s.doc(page).and_then(|doc| form_rec(&m, doc, &m.header.format));
    let from_field = || m.form_items.iter().find_map(|f| matches!(&f.kind, FormKind::Field(k) if kxewf::model::is_title_field(k)).then(|| f.text.clone()).flatten());
    let title = s.page_settings(page).map(|p| p.title).filter(|t| !t.trim().is_empty()).or_else(from_field).unwrap_or_default();
    let kind = s.sheet_kind_override.get(&page).map(|k| kxkxp::map::sheet_kind_rec(*k));
    Ok(SheetTemplate { title: title.trim().to_string(), kind, form, drawing, ..Default::default() })
}

/// A template page file (`.ewd`) as a sheet template.
pub fn template_from_ewd(path: &Path) -> Result<SheetTemplate, String> {
    let mut s = Session::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let page = *s.page_nums().first().ok_or("Die Vorlage hat kein Blatt.")?;
    template_of(&mut s, page)
}
