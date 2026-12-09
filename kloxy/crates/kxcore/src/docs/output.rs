//! Output: PDF (all pages or one, with clickable references), DXF and printing through the PDF program. Drawing and
//! writing are in `kxrender::output`; here the pages are loaded, their draw lists taken from the cache and the path
//! checked.

use crate::workspace::{Document, Workspace};
use kxrender::output as ro;
use std::path::{Path, PathBuf};

impl Workspace {
    /// PDF bytes of pages `nums`. References (contact mirrors, continuations) are clickable, web addresses open the browser.
    pub fn pdf_bytes(&mut self, nums: &[i64]) -> Result<Vec<u8>, String> {
        let mut pages = Vec::new();
        for n in nums {
            if let Some(s) = self.doc.session.as_mut() {
                if s.ensure_loaded(*n).is_err() {
                    continue;
                }
            }
            pages.push((*n, self.doc.page_items(*n)));
        }
        let loaded: Vec<i64> = pages.iter().filter(|(n, _)| self.doc.session.as_ref().is_some_and(|s| s.doc(*n).is_some())).map(|(n, _)| *n).collect();
        // references principle ↔ electrical: to the symbol on the other side
        let symbols = if loaded.is_empty() { Default::default() } else { self.xref_pdf_links(&loaded) };
        let s = self.doc.session.as_mut().ok_or("Keine Blätter zum Ausgeben.")?;
        ro::pdf(s, &pages, &symbols)
    }

    /// Writes one page (`page`) or all pages as PDF. Returns the number of pages.
    pub fn export_pdf(&mut self, path: &Path, page: Option<i64>) -> Result<usize, String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        let nums = match page {
            Some(p) => vec![p],
            None => self.doc.all_page_nums(),
        };
        let bytes = self.pdf_bytes(&nums)?;
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(nums.len())
    }

    /// The page as DXF (R12, millimetres) for other CAD programs.
    pub fn export_dxf(&mut self, path: &Path, page: i64) -> Result<(), String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        let items = self.doc.page_items(page);
        let s = self.doc.session.as_ref().ok_or("Blatt nicht gefunden.")?;
        let bytes = ro::dxf(s, page, &items)?;
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Printing: opens a temporary PDF file in the default program (print there).
    pub fn print_pdf(&mut self, page: Option<i64>) -> Result<PathBuf, String> {
        let nums = match page {
            Some(p) => vec![p],
            None => self.doc.all_page_nums(),
        };
        let bytes = self.pdf_bytes(&nums)?;
        let path = std::env::temp_dir().join(format!("schemagpt-druck-{}", self.doc.default_output_name(page, "pdf")));
        std::fs::write(&path, bytes).map_err(|e| format!("Druckdatei: {e}"))?;
        ro::open_with_system(&path).map_err(|e| format!("PDF konnte nicht geöffnet werden: {e}"))?;
        Ok(path)
    }
}

impl Document {
    pub(crate) fn all_page_nums(&self) -> Vec<i64> {
        self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default()
    }

    /// Suggested file name: schematic name, for a single page with the page number.
    pub fn default_output_name(&self, page: Option<i64>, ext: &str) -> String {
        let t = self.session.as_ref().map(|s| s.title()).unwrap_or_else(|| "Schema".into());
        ro::output_name(&t, page, ext)
    }
}
