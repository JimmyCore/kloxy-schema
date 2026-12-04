//! Ausgabe: PDF (alle Blätter oder eines, mit klickbaren Querverweisen), DXF und Drucken über das PDF-Programm.

use crate::workspace::Workspace;
use msformat::pdf::{to_pdf_linked, PdfLink, PdfPage};
use std::path::{Path, PathBuf};

impl Workspace {
    pub(crate) fn all_page_nums(&self) -> Vec<i64> {
        self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default()
    }

    /// Vorschlag für den Dateinamen: Schemaname, bei einem Blatt mit Blattnummer.
    pub fn default_output_name(&self, page: Option<i64>, ext: &str) -> String {
        let t = self.session.as_ref().map(|s| s.title()).unwrap_or_else(|| "Schema".into());
        let t = t.trim_end_matches(".ewf").trim_end_matches(".ewd").to_string();
        match page {
            Some(p) => format!("{t}_Blatt_{p}.{ext}"),
            None => format!("{t}.{ext}"),
        }
    }

    /// PDF-Bytes der Blätter `nums`. Querverweise (Schützspiegel, Fortsetzungen) sind klickbar, Web-Adressen öffnen den Browser.
    pub fn pdf_bytes(&mut self, nums: &[i64]) -> Result<Vec<u8>, String> {
        let mut pages = Vec::new();
        let mut done = Vec::new();
        for n in nums {
            if let Some(s) = self.session.as_mut() {
                if s.ensure_loaded(*n).is_err() {
                    continue;
                }
            }
            let items = self.page_items(*n);
            let Some(h) = self.session.as_ref().and_then(|s| s.doc(*n)).map(|d| d.header()) else { continue };
            pages.push(PdfPage { width: h.paper[2], height: h.paper[3], items: items.as_ref().clone() });
            done.push(*n);
        }
        if pages.is_empty() {
            return Err("Keine Blätter zum Ausgeben.".into());
        }
        let xref = self.xref_pdf_links(&done);
        let s = self.session.as_mut().ok_or("Kein Schema geöffnet.")?;
        let links: Vec<Vec<PdfLink>> = done
            .iter()
            .map(|n| {
                let mut v: Vec<PdfLink> = s.page_links(*n).into_iter().filter_map(|l| Some(PdfLink { rect: l.rect, page: done.iter().position(|m| *m == l.page)?, at: l.at, uri: None })).collect();
                v.extend(s.url_links(*n).into_iter().map(|(rect, u)| PdfLink { rect, uri: Some(u), ..Default::default() }));
                // Verweise Prinzip ↔ Elektro: zum Symbol der Gegenseite
                for (rect, pg, sym) in xref.get(n).cloned().unwrap_or_default() {
                    let Some(at) = s
                        .locate_sym(sym)
                        .and_then(|(p, objs)| s.doc(p).and_then(|d| objs.iter().find_map(|i| d.objects.get(*i).filter(|o| o.kind() == "Symb").and_then(|o| o.nums("pt")).map(|v| [v[0], v[1]]))))
                    else {
                        continue;
                    };
                    if let Some(page) = done.iter().position(|m| *m == pg) {
                        v.push(PdfLink { rect, page, at, uri: None });
                    }
                }
                v
            })
            .collect();
        Ok(to_pdf_linked(&pages, &links))
    }

    /// Schreibt ein Blatt (`page`) oder alle Blätter als PDF. Liefert die Zahl der Blätter.
    pub fn export_pdf(&mut self, path: &Path, page: Option<i64>) -> Result<usize, String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        let nums = match page {
            Some(p) => vec![p],
            None => self.all_page_nums(),
        };
        let bytes = self.pdf_bytes(&nums)?;
        std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(nums.len())
    }

    /// Das Blatt als DXF (R12, Millimeter) für andere CAD-Programme.
    pub fn export_dxf(&mut self, path: &Path, page: i64) -> Result<(), String> {
        crate::docs::projdata::path_guard(self, &path.to_string_lossy())?;
        let items = self.page_items(page);
        let h = self.session.as_ref().and_then(|s| s.doc(page)).map(|d| d.header()).ok_or("Blatt nicht gefunden.")?;
        std::fs::write(path, msformat::dxf::to_dxf(h.paper[2], h.paper[3], &items)).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Drucken: temporäre PDF-Datei im Standardprogramm öffnen (dort drucken).
    pub fn print_pdf(&mut self, page: Option<i64>) -> Result<PathBuf, String> {
        let nums = match page {
            Some(p) => vec![p],
            None => self.all_page_nums(),
        };
        let bytes = self.pdf_bytes(&nums)?;
        let path = std::env::temp_dir().join(format!("schemagpt-druck-{}", self.default_output_name(page, "pdf")));
        std::fs::write(&path, bytes).map_err(|e| format!("Druckdatei: {e}"))?;
        open_with_system(&path).map_err(|e| format!("PDF konnte nicht geöffnet werden: {e}"))?;
        Ok(path)
    }
}

fn open_with_system(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("cmd").args(["/C", "start", ""]).arg(path).spawn().map(|_| ())
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(path).spawn().map(|_| ())
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        std::process::Command::new("xdg-open").arg(path).spawn().map(|_| ())
    }
}
