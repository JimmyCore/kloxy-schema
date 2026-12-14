//! Output: PDF (all pages or one, with clickable references), DXF and printing through the PDF program. Drawing and
//! writing are in `kxrender::output`; here the pages are loaded, their draw lists taken from the cache and the path
//! checked.

use crate::workspace::{Document, Workspace};
use kxmodel::pipeline::Trigger;
use kxrender::output as ro;
use std::path::{Path, PathBuf};

impl Workspace {
    /// Writes one page (`page`) or all pages as PDF. Returns the number of pages. A red check gate stops it.
    pub fn export_pdf(&mut self, path: &Path, page: Option<i64>) -> Result<usize, String> {
        self.export_pdf_with(path, page, None)
    }

    /// [`Workspace::export_pdf`] with the reason a red check gate is passed.
    pub fn export_pdf_with(&mut self, path: &Path, page: Option<i64>, reason: Option<&str>) -> Result<usize, String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        self.doc.check_gate(Trigger::Pdf, reason)?;
        let nums = match page {
            Some(p) => vec![p],
            None => self.doc.all_page_nums(),
        };
        let bytes = self.doc.pdf_bytes(&nums)?;
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(nums.len())
    }

    /// The page as DXF (R12, millimetres) for other CAD programs.
    pub fn export_dxf(&mut self, path: &Path, page: i64) -> Result<(), String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        let paper = self.doc.header(page).ok_or("Blatt nicht gefunden.")?.paper;
        let items = self.doc.page_items(page);
        let bytes = kxewf::dxf::to_dxf(paper[2], paper[3], &items);
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
    }
}

impl Document {
    pub(crate) fn all_page_nums(&self) -> Vec<i64> {
        self.page_nums()
    }

    /// Name of the open schematic: the EWF project folder or file, the kloxy file.
    pub(crate) fn title(&self) -> String {
        match &self.session {
            Some(s) => s.title(),
            None => self.path.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Schema".into()),
        }
    }

    /// The name of the open schematic, empty without one.
    pub(crate) fn open_title(&self) -> String {
        if self.is_open() {
            self.title()
        } else {
            String::new()
        }
    }

    /// Suggested file name: schematic name, for a single page with the page number.
    pub fn default_output_name(&self, page: Option<i64>, ext: &str) -> String {
        ro::output_name(&self.title(), page, ext)
    }

    /// PDF bytes of pages `nums`. References (contact mirrors, continuations) are clickable, web addresses open the browser.
    pub fn pdf_bytes(&mut self, nums: &[i64]) -> Result<Vec<u8>, String> {
        let mut pages = Vec::new();
        for n in nums {
            if let Some(s) = self.session.as_mut() {
                if s.ensure_loaded(*n).is_err() {
                    continue;
                }
            }
            pages.push((*n, self.page_items(*n)));
        }
        if self.session.is_none() {
            return self.pdf_plain(&pages);
        }
        let loaded: Vec<i64> = pages.iter().filter(|(n, _)| self.session.as_ref().is_some_and(|s| s.doc(*n).is_some())).map(|(n, _)| *n).collect();
        // references principle ↔ electrical: to the symbol on the other side
        let symbols = if loaded.is_empty() { Default::default() } else { self.xref_pdf_links(&loaded) };
        let s = self.session.as_mut().ok_or("Keine Blätter zum Ausgeben.")?;
        ro::pdf(s, &pages, &symbols)
    }

    /// PDF of drawn pages without links (a kloxy schematic has no references to click yet).
    fn pdf_plain(&self, pages: &[(i64, std::sync::Arc<Vec<kxewf::draw::Item>>)]) -> Result<Vec<u8>, String> {
        let sheets: Vec<kxewf::pdf::PdfPage> = pages
            .iter()
            .filter_map(|(n, items)| {
                let paper = self.header(*n)?.paper;
                Some(kxewf::pdf::PdfPage { width: paper[2], height: paper[3], items: items.as_ref().clone() })
            })
            .collect();
        if sheets.is_empty() {
            return Err("Keine Blätter zum Ausgeben.".into());
        }
        Ok(kxewf::pdf::to_pdf(&sheets))
    }

    /// Printing: opens a temporary PDF file in the default program (print there). A red check gate stops it.
    pub fn print_pdf(&mut self, page: Option<i64>, reason: Option<&str>) -> Result<PathBuf, String> {
        let path = self.print_file(page, reason)?;
        ro::open_with_system(&path).map_err(|e| format!("PDF konnte nicht geöffnet werden: {e}"))?;
        Ok(path)
    }

    /// The temporary PDF file for printing, passed the check gate; it is not opened.
    pub fn print_file(&mut self, page: Option<i64>, reason: Option<&str>) -> Result<PathBuf, String> {
        self.check_gate(Trigger::Print, reason)?;
        let nums = match page {
            Some(p) => vec![p],
            None => self.all_page_nums(),
        };
        let bytes = self.pdf_bytes(&nums)?;
        let path = std::env::temp_dir().join(format!("kloxy-druck-{}", self.default_output_name(page, "pdf")));
        std::fs::write(&path, bytes).map_err(|e| format!("Druckdatei: {e}"))?;
        Ok(path)
    }
}
