//! Table sheets (list sheets) made of plain text and lines: device list,
//! I/O list, parts list. They are ordinary pages, so EWF shows and
//! prints them like any other sheet. They are regenerated on request: the
//! old content of the sheet(s) is replaced.
//!
//! Also here: translation of fixed texts with EWF's `Texte_xx.txt`
//! tables and the parts list of a cabinet.

use super::Session;
use crate::draw::text_width;
use crate::style::Attr;
use std::collections::HashMap;
use std::path::Path;

/// What goes on the sheet(s).
#[derive(Clone, Debug, Default)]
pub struct TableSpec {
    pub title: String,
    pub headers: Vec<String>,
    /// relative column widths
    pub widths: Vec<f64>,
    pub rows: Vec<Vec<String>>,
}

pub(super) fn clip(text: &str, size: f64, width: f64) -> String {
    if text_width(text, size) <= width {
        return text.to_string();
    }
    let mut s = String::new();
    for c in text.chars() {
        let t = format!("{s}{c}…");
        if text_width(&t, size) > width {
            break;
        }
        s.push(c);
    }
    format!("{s}…")
}

impl Session {
    /// Writes the table onto pages. `existing`: pages written before (they are
    /// reused in order, surplus ones are removed); `first`: first number for new pages.
    /// Returns the pages used.
    pub fn write_table_pages(&mut self, first: i64, existing: &[i64], spec: &TableSpec, form: &Path) -> std::io::Result<Vec<i64>> {
        // geometry from the form
        let probe_num = existing.iter().copied().find(|n| self.project().and_then(|p| p.page_by_num(*n)).is_some());
        let doc = match probe_num {
            Some(n) => {
                self.ensure_loaded(n)?;
                self.doc(n).map(|d| d.header())
            }
            None => crate::doc::Doc::load(form).ok().map(|d| d.header()),
        };
        let h = doc.ok_or_else(|| std::io::Error::other("Formular nicht lesbar"))?;
        let (x0, x1) = (h.frame[0] + 30.0, h.frame[0] + h.frame[2] - 30.0);
        let top = h.frame[1] + h.frame[3];
        let y_min = h.frame[1] + 140.0;
        let size = 9.0;
        let line_h = 12.5;
        let first_y = top - 70.0;
        let per_page = (((first_y - 24.0 - y_min) / line_h).floor() as usize).max(5);
        let pages_needed = spec.rows.len().div_ceil(per_page).max(1);
        // page numbers: reuse, then new ones after `first`
        // only overwrite a page that still is the table page (title starts the same): pages may have been removed or re-created since
        let mut nums: Vec<i64> =
            existing.iter().copied().filter(|n| self.project().and_then(|p| p.page_by_num(*n)).map(|pg| pg.txt.starts_with(spec.title.as_str())).unwrap_or(false)).take(pages_needed).collect();
        let used: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut cand = first;
        while nums.len() < pages_needed {
            while used.contains(&cand) || nums.contains(&cand) {
                cand += 1;
            }
            nums.push(cand);
            cand += 1;
        }
        let total: f64 = spec.widths.iter().sum::<f64>().max(1.0);
        let avail = x1 - x0;
        let mut xs = vec![x0];
        for w in &spec.widths {
            xs.push(xs.last().copied().unwrap_or(x0) + avail * w / total);
        }
        for (pi, num) in nums.iter().enumerate() {
            let title = if pages_needed > 1 { format!("{} ({}/{})", spec.title, pi + 1, pages_needed) } else { spec.title.clone() };
            if self.project().and_then(|p| p.page_by_num(*num)).is_none() {
                self.add_page(*num, form, &title)?;
            }
            self.ensure_loaded(*num)?;
            let doc = self.doc(*num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
            let stale: Vec<usize> = doc.objects.iter().enumerate().filter(|(_, o)| !o.is_locked()).map(|(i, _)| i).collect();
            self.delete_objects_slots(*num, &stale);
            let mut y = first_y;
            for (c, hd) in spec.headers.iter().enumerate() {
                if let Some(i) = self.add_text(*num, [xs[c], y], &clip(hd, 10.0, xs[c + 1] - xs[c] - 6.0), 10.0) {
                    self.set_obj_style(*num, i, Attr::Tface, "2");
                }
            }
            self.add_line(*num, [x0, y - 5.0], [x1, y - 5.0], &super::default_line_style());
            y -= 20.0;
            for row in spec.rows.iter().skip(pi * per_page).take(per_page) {
                for (c, cell) in row.iter().enumerate().take(spec.headers.len()) {
                    if cell.is_empty() {
                        continue;
                    }
                    let t = clip(&cell.replace('\n', " "), size, xs[c + 1] - xs[c] - 6.0);
                    self.add_text(*num, [xs[c], y], &t, size);
                }
                y -= line_h;
            }
            self.set_page_title(*num, &title);
        }
        // surplus pages of an earlier, longer table
        let surplus: Vec<i64> = existing.iter().copied().filter(|n| !nums.contains(n) && self.project().and_then(|p| p.page_by_num(*n)).is_some()).collect();
        for n in surplus.into_iter().rev() {
            self.remove_page(n)?;
        }
        Ok(nums)
    }
}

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
