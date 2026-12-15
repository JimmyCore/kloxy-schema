//! A new sheet from a sheet template, on either store.

use super::load;
use crate::pages::PageOut;
use crate::workspace::Workspace;
use kxkxp::file::SheetKind as FileKind;
use kxkxp::template::SheetTemplate;
use kxplant::structure as st;
use kxsdk::wiring::drawing::DrawingPlaced;
use kxsdk::wiring::template::add_from_template;
use std::path::Path;

impl Workspace {
    /// Adds sheet `num` from the template file `path` (`.kxt`, or an old `.ewd` page), titled `title` (the template's
    /// title when empty). One undo step. The template's devices get tags of their own where theirs are taken.
    pub fn page_from_template(&mut self, num: i64, path: &Path, title: &str) -> Result<PageOut, String> {
        self.doc.guard_project()?;
        let template = load(path)?;
        let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        let placed = self.place_template(num, &template, title)?;
        let mut message = format!("Blatt {num} aus der Blattvorlage „{name}“ angelegt");
        if placed.renewed > 0 {
            message.push_str(&format!(", {} Gerät(e) mit neuem Kennzeichen", placed.renewed));
        }
        if !placed.left_out.is_empty() {
            message.push_str(&format!(", {} Teil(e) nicht gesetzt", placed.left_out.len()));
        }
        message.push('.');
        Ok(PageOut { message, info: self.info() })
    }

    /// Adds sheet `num` of another schematic (an EWF project folder, or a page file) to a kloxy project, with its devices;
    /// the sheet is read through the EWF adapter and put in as a template is.
    pub(crate) fn page_from_ewf(&mut self, num: i64, src: &Path, src_num: i64, title: &str) -> Result<PageOut, String> {
        self.doc.guard_project()?;
        let template = kxadapter::ewf::template_from_sheet(src, Some(src_num))?;
        self.place_template(num, &template, title)?;
        Ok(PageOut { message: format!("Blatt {src_num} als Blatt {num} eingesetzt."), info: self.info() })
    }

    /// Puts `template` into the open schematic as sheet `num` in one undo step, on either store.
    fn place_template(&mut self, num: i64, template: &SheetTemplate, title: &str) -> Result<DrawingPlaced, String> {
        let fallback = match template.form {
            Some(_) => None,
            None => self.doc.form_for(kxmodel::form::SheetType::Circuit).and_then(|f| st::read_form(&f).ok()),
        };
        let wanted = template.kind.filter(|k| *k != FileKind::List);
        let placed = if self.doc.session.is_none() {
            self.doc.edit_kloxy(num, false, |k| {
                let (sheet, placed) = add_from_template(k, template, num, title, fallback.as_ref())?;
                if let Some(kind) = wanted {
                    k.set_sheet_kind(sheet, Some(kxkxp::map::sheet_kind(kind)))?;
                }
                Ok(placed)
            })
        } else {
            self.doc.edit(num, |s| add_from_template(s, template, num, title, fallback.as_ref()).map(|(_, placed)| placed))
        };
        let placed = placed.map_err(|e| format!("Blatt konnte nicht angelegt werden: {e}"))?.value;
        // on EWF the kind is kept in the plant model beside the project
        if let (Some(kind), true) = (wanted, self.doc.session.is_some()) {
            let word = if kind == FileKind::Principle { "prinzip" } else { "elektro" };
            self.sheet_kind_set(num, word)?;
        }
        self.view.clear_selection();
        self.doc.touch_all();
        Ok(placed)
    }
}
