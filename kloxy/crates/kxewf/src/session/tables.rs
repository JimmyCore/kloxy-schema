//! What goes on a table sheet (the model's table), and the translation of fixed texts with EWF's `Texte_xx.txt` tables.

use super::Session;
use std::collections::HashMap;
use std::path::Path;

pub use kxmodel::table::{clip, TableSpec};

// ------------------------------------------------------------------ translation

/// A translation table (`Texte_xx.txt`: language name, then `*German` / `>Translation` pairs).
#[derive(Clone, Debug, Default)]
pub struct Translation {
    pub language: String,
    pub pairs: HashMap<String, String>,
}

impl Translation {
    pub fn parse(data: &[u8]) -> Translation {
        let text = if data.starts_with(&[0xff, 0xfe]) || data.starts_with(&[0xfe, 0xff]) {
            let be = data[0] == 0xfe;
            let u: Vec<u16> = data[2..].chunks_exact(2).map(|c| if be { u16::from_be_bytes([c[0], c[1]]) } else { u16::from_le_bytes([c[0], c[1]]) }).collect();
            String::from_utf16_lossy(&u)
        } else {
            crate::text::decode(data)
        };
        let mut t = Translation::default();
        let mut key: Option<String> = None;
        for (i, l) in text.replace('\r', "").split('\n').enumerate() {
            if i == 0 && !l.starts_with('*') && !l.starts_with('>') {
                t.language = l.trim().trim_start_matches('\u{feff}').to_string();
            } else if let Some(k) = l.strip_prefix('*') {
                key = Some(k.trim().to_string());
            } else if let Some(v) = l.strip_prefix('>') {
                if let Some(k) = key.take() {
                    if !v.trim().is_empty() {
                        t.pairs.insert(k, v.trim().to_string());
                    }
                }
            }
        }
        t
    }

    pub fn load(path: &Path) -> std::io::Result<Translation> {
        Ok(Translation::parse(&crate::raw::read_limited(path)?))
    }

    /// Translation of a whole text, if the table knows it.
    pub fn get(&self, text: &str) -> Option<&str> {
        self.pairs.get(text.trim()).map(|s| s.as_str())
    }

    /// The same table in the other direction (first entry wins on duplicates).
    pub fn reversed(&self) -> Translation {
        let mut r = Translation { language: format!("{} (zurück)", self.language), pairs: HashMap::new() };
        let mut v: Vec<(&String, &String)> = self.pairs.iter().collect();
        v.sort();
        for (k, val) in v {
            r.pairs.entry(val.clone()).or_insert_with(|| k.clone());
        }
        r
    }
}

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
