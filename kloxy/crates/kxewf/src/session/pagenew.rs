//! Creating and naming sheets (from a template or a finished document).

use super::*;

/// A form made into sheet `num` on `day`: its device groups dropped, number and dates in the header.
pub fn form_sheet(doc: &mut Doc, num: i64, day: &str) {
    for (s, e) in doc.groups().into_iter().rev() {
        doc.objects.drain(s..=e);
    }
    doc.set_header("number", &num.to_string());
    doc.set_header("create", day);
    doc.set_header("modify", day);
    doc.touch();
}

impl Session {
    // ------------------------------------------------------------ pages

    /// New page from a form/template document (`.ewp`/`.ewd`).
    pub fn add_page(&mut self, num: i64, template: &Path, title: &str) -> std::io::Result<()> {
        let doc = Doc::load(template)?;
        self.add_page_doc(num, doc, title)
    }

    /// New page from a document. Device groups of the document are dropped
    /// (use `insert_page_from` to take them over with registration).
    pub fn add_page_doc(&mut self, num: i64, mut doc: Doc, title: &str) -> std::io::Result<()> {
        // the file of a sheet removed in this session lies there until saving: the number is free anyway
        let removed = self.delete_files.contains(&num);
        let p = self.project_mut().ok_or_else(|| std::io::Error::other("kein Projekt geöffnet"))?;
        if p.page_by_num(num).is_some() || (p.page_path(num).exists() && !removed) {
            return Err(std::io::Error::other(format!("Blatt {num} existiert bereits")));
        }
        if !(1..=9999).contains(&num) {
            return Err(std::io::Error::other("Blattnummer 1…9999"));
        }
        let today = today();
        form_sheet(&mut doc, num, &today);
        // Anlage/Ort like the page before the new one (or the first page)
        let prev = p.pages.iter().rfind(|x| x.num < num).or(p.pages.first()).map(|x| x.index);
        let (anl, ort) = p
            .main
            .section("PAGES")
            .and_then(|s| s.records().find(|r| Some(rec_index(r)) == prev))
            .map(|r| (r.get_str("anl").unwrap_or_default(), r.get_str("ort").unwrap_or_default()))
            .unwrap_or_default();
        let fmt = doc.header().format;
        p.add_page(num, &fmt, title, &anl, &ort, &today);
        let id = self.new_sheet_id();
        doc.set_sheet_id(id);
        self.pages.insert(num, PageState { doc: std::sync::Arc::new(doc), dirty: true });
        self.delete_files.remove(&num);
        self.normalize_pages();
        self.update_fields()?;
        Ok(())
    }

    pub fn set_page_title(&mut self, num: i64, title: &str) {
        let Some((idx, _, _)) = self.pge_of(num) else { return };
        if let Some(p) = self.project_mut() {
            p.set_page_field(idx, "txt", title);
        }
        if let Some(doc) = self.doc_mut(num) {
            let enc = doc.enc;
            for o in doc.objects.iter_mut() {
                if o.raw_kind().starts_with("Feld") && o.raw_get("kind").map(|k| k.trim() == "Pge_tit_0").unwrap_or(false) {
                    o.set_text(title, enc);
                }
            }
        }
    }
}
