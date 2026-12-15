//! What goes on a table sheet (the model's table), and the translation of fixed texts with EWF's `Texte_xx.txt` tables.

use super::Session;

pub use kxmodel::table::{clip, TableSpec};

// ------------------------------------------------------------------ translation

pub use kxmodel::translation::Translation;

impl Session {
    /// Texts of the sheets the table does not know (to complete the table).
    pub fn untranslated_texts(&mut self, tr: &Translation) -> std::io::Result<Vec<String>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut unknown: Vec<String> = Vec::new();
        for pg in nums {
            self.ensure_loaded(pg)?;
            let Some(doc) = self.doc(pg) else { continue };
            for o in doc.objects.iter().filter(|o| matches!(o.raw_kind().as_str(), "Text" | "Text_lck")) {
                let t = o.text().unwrap_or_default().replace('\n', " ");
                let t = t.trim().to_string();
                if !t.is_empty() && t.chars().any(|c| c.is_alphabetic()) && tr.get(&t).is_none() && !unknown.contains(&t) {
                    unknown.push(t);
                }
            }
        }
        unknown.sort();
        Ok(unknown)
    }

    /// Replaces fixed texts (`Text`, `Text_lck`) by their translation. Texts
    /// the table does not know are returned (to complete the table).
    /// Returns (replaced, unknown texts).
    pub fn translate_texts(&mut self, tr: &Translation) -> std::io::Result<(usize, Vec<String>)> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut n = 0;
        let mut unknown: Vec<String> = Vec::new();
        for pg in nums {
            self.ensure_loaded(pg)?;
            let Some(doc) = self.doc(pg) else { continue };
            let mut todo: Vec<(usize, String)> = Vec::new();
            for (i, o) in doc.objects.iter().enumerate() {
                if !matches!(o.raw_kind().as_str(), "Text" | "Text_lck") {
                    continue;
                }
                let Some(t) = o.text() else { continue };
                let t = t.replace('\n', " ");
                match tr.get(&t) {
                    Some(v) => todo.push((i, v.to_string())),
                    None => {
                        if !t.trim().is_empty() && !unknown.contains(&t.trim().to_string()) && t.chars().any(|c| c.is_alphabetic()) {
                            unknown.push(t.trim().to_string());
                        }
                    }
                }
            }
            if todo.is_empty() {
                continue;
            }
            let doc = self.doc_mut(pg).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
            let enc = doc.enc;
            for (i, v) in todo {
                let o = &mut doc.objects[i];
                o.set_text(&v, enc);
                super::fit_rect(o, &v);
                n += 1;
            }
        }
        Ok((n, unknown))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tables() {
        let mut v: Vec<u8> = vec![0xff, 0xfe];
        for u in "Englisch\n\n*Datum\n>Date\n\n*Blatt\n>Page\n\n*Leer\n>\n".encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        let t = Translation::parse(&v);
        assert_eq!(t.language, "Englisch");
        assert_eq!(t.get("Datum"), Some("Date"));
        assert_eq!(t.get(" Blatt "), Some("Page"));
        assert_eq!(t.get("Leer"), None, "empty translations are ignored");
        assert_eq!(t.reversed().get("Date"), Some("Datum"));
    }
}
