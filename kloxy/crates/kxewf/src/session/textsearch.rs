//! Texte in allen Blättern ersetzen und suchen, Datumstext.

use super::*;

impl Session {
    /// Replaces text in all pages. Returns the number of changed texts.
    pub fn replace_all(&mut self, find: &str, repl: &str, whole: bool) -> std::io::Result<usize> {
        if find.is_empty() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut count = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let hits: Vec<(usize, String)> = self.pages[&n]
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| !o.raw_kind().starts_with("Feld"))
                .filter_map(|(i, o)| {
                    let t = o.text()?;
                    let nt = if whole {
                        if t == find {
                            repl.to_string()
                        } else {
                            return None;
                        }
                    } else if t.contains(find) {
                        t.replace(find, repl)
                    } else {
                        return None;
                    };
                    Some((i, nt))
                })
                .collect();
            for (i, t) in hits {
                self.set_object_text_slots(n, i, &t);
                count += 1;
            }
        }
        Ok(count)
    }

    /// Finds texts on all pages: (page, object index, text).
    pub fn find_text(&mut self, find: &str) -> Vec<(i64, usize, String)> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let lf = find.to_lowercase();
        let mut out = Vec::new();
        for n in nums {
            if self.ensure_loaded(n).is_err() {
                continue;
            }
            for (i, o) in self.pages[&n].doc.objects.iter().enumerate() {
                if let Some(t) = o.text() {
                    if t.to_lowercase().contains(&lf) {
                        out.push((n, i, t));
                    }
                }
            }
        }
        out
    }

    /// Date text in the page's date format (`date d.M.yy` in HEADER).
    pub fn date_text(&self, num: i64) -> String {
        let fmt = self.doc(num).and_then(|d| d.raw.section("HEADER").and_then(|h| h.get_str("date"))).unwrap_or_else(|| "d.M.yy".into());
        kxmodel::form::format_date(&today(), fmt.trim())
    }
}
