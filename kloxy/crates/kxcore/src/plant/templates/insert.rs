//! A new sheet from a sheet template, on either store.

use super::load;
use crate::pages::PageOut;
use crate::workspace::Workspace;
use kxkxp::file::SheetKind as FileKind;
use kxplant::structure as st;
use kxsdk::wiring::template::add_from_template;
use std::path::Path;

impl Workspace {
    /// Adds sheet `num` from the template file `path` (`.kxt`, or an old `.ewd` page), titled `title` (the template's
    /// title when empty). One undo step. The template's devices get tags of their own where theirs are taken.
    pub fn page_from_template(&mut self, num: i64, path: &Path, title: &str) -> Result<PageOut, String> {
        self.doc.guard_project()?;
        let template = load(path)?;
        let fallback = match template.form {
            Some(_) => None,
            None => self.doc.default_form().and_then(|f| st::read_form(&f).ok()),
        };
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let wanted = template.kind.filter(|k| *k != FileKind::List);
        let placed = if self.doc.session.is_none() {
            self.doc.edit_kloxy(num, false, |k| {
                let (sheet, placed) = add_from_template(k, &template, num, title, fallback.as_ref())?;
                if let Some(kind) = wanted {
                    k.set_sheet_kind(sheet, Some(kxkxp::map::sheet_kind(kind)))?;
                }
                Ok(placed)
            })
        } else {
            self.doc.edit(num, |s| add_from_template(s, &template, num, title, fallback.as_ref()).map(|(_, placed)| placed))
        };
        let placed = placed.map_err(|e| format!("Blatt konnte nicht angelegt werden: {e}"))?.value;
        // on EWF the kind is kept in the plant model beside the project
        if let (Some(kind), true) = (wanted, self.doc.session.is_some()) {
            let word = if kind == FileKind::Principle { "prinzip" } else { "elektro" };
            self.sheet_kind_set(num, word)?;
        }
        self.view.clear_selection();
        self.doc.touch_all();
        let mut message = format!("Blatt {num} aus der Vorlage „{name}“ angelegt");
        if placed.renewed > 0 {
            message.push_str(&format!(", {} Gerät(e) mit neuem Kennzeichen", placed.renewed));
        }
        if !placed.left_out.is_empty() {
            message.push_str(&format!(", {} Teil(e) nicht gesetzt", placed.left_out.len()));
        }
        message.push('.');
        Ok(PageOut { message, info: self.info() })
    }
}
