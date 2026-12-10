//! Checks on the model of a project that need the typed attributes of the objects.

pub mod attributes;

#[cfg(test)]
mod attributes_tests;

use attributes::{AttrReport, SheetView};
use kxewf::session::Session;

/// Runs the attribute checks over all sheets of an open project. Loads the sheets that are not loaded yet.
pub fn check_attributes(s: &mut Session) -> std::io::Result<AttrReport> {
    let mut models = Vec::new();
    for page in s.page_nums() {
        s.ensure_loaded(page)?;
        if let (Some(id), Some(sheet)) = (s.sheet_id(page), s.model(page)) {
            models.push((id, page, sheet));
        }
    }
    let views: Vec<SheetView> = models.iter().map(|(id, page, sheet)| SheetView { id: *id, page: *page, sheet }).collect();
    Ok(attributes::check(&views, &s.devices()))
}
