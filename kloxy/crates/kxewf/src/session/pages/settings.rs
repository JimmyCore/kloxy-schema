//! Page data (`PAGES` records) and the form fields that show it.

use crate::project::rec_index;
use crate::raw::{Entry, Line, Record};
use crate::session::Session;
use std::collections::HashMap;

/// Editable page data (Schemablatt-Einstellungen).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSettings {
    pub title: String,
    pub anl: String,
    pub ort: String,
    pub idx: String,
}

impl Session {
    fn pge_record(&self, num: i64) -> Option<Record> {
        let p = self.project()?;
        let idx = p.page_by_num(num)?.index;
        p.main.section("PAGES")?.records().find(|r| rec_index(r) == idx).cloned()
    }

    pub fn page_settings(&self, num: i64) -> Option<PageSettings> {
        let r = self.pge_record(num)?;
        Some(PageSettings {
            title: r.get_str("txt").unwrap_or_default(),
            anl: r.get_str("anl").unwrap_or_default(),
            ort: r.get_str("ort").unwrap_or_default(),
            idx: r.get_str("idx").unwrap_or_default(),
        })
    }

    pub fn set_page_settings(&mut self, num: i64, s: &PageSettings) {
        let Some(old) = self.page_settings(num) else { return };
        if old == *s {
            return;
        }
        let idx = self.project().and_then(|p| p.page_by_num(num)).map(|i| i.index).unwrap_or(0);
        let p = self.project_mut().unwrap();
        for (k, ov, nv) in [("txt", &old.title, &s.title), ("anl", &old.anl, &s.anl), ("ort", &old.ort, &s.ort), ("idx", &old.idx, &s.idx)] {
            if ov != nv {
                if nv.is_empty() && k != "idx" {
                    if let Some(sec) = p.main_mut().section_mut("PAGES") {
                        for r in sec.records_mut() {
                            if rec_index(r) == idx {
                                r.remove(k);
                            }
                        }
                    }
                    p.mark_modified();
                    p.reload_pages();
                } else {
                    p.set_page_field(idx, k, if nv.is_empty() { "-" } else { nv });
                }
            }
        }
        let _ = self.update_fields();
    }

    /// Sets the creation date of page `num` (`iso` = yyyy-mm-dd) and updates the form fields. `false` if unchanged or no project.
    pub fn set_page_created(&mut self, num: i64, iso: &str) -> bool {
        let Some(r) = self.pge_record(num) else { return false };
        if r.get_str("cre").unwrap_or_default() == iso {
            return false;
        }
        let idx = self.project().and_then(|p| p.page_by_num(num)).map(|i| i.index).unwrap_or(0);
        let Some(p) = self.project_mut() else { return false };
        p.set_page_field(idx, "cre", iso);
        let _ = self.update_fields();
        true
    }

    /// Sorts PAGES by number, renumbers `Pge 1..n` and remaps `Sym pge`.
    pub fn normalize_pages(&mut self) {
        let Some(p) = self.project_mut() else { return };
        let Some(sec) = p.main_mut().section_mut("PAGES") else { return };
        let before: Vec<i64> = sec.records().map(rec_index).collect();
        let mut recs: Vec<Record> = sec.records().cloned().collect();
        let num_of = |r: &Record| r.get_str("num").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
        recs.sort_by_key(num_of);
        // unchanged if already sorted and numbered 1..n
        if recs.iter().map(rec_index).eq(1..=before.len() as i64) && before.iter().copied().eq(1..=before.len() as i64) {
            return;
        }
        let mut map: HashMap<i64, i64> = HashMap::new();
        for (i, r) in recs.iter_mut().enumerate() {
            let old = rec_index(r);
            let new = i as i64 + 1;
            map.insert(old, new);
            if old != new {
                r.head = Line::new(format!("Pge {new}"));
            }
        }
        let extra: Vec<Entry> = sec.entries.iter().filter(|e| matches!(e, Entry::Line(_))).cloned().collect();
        sec.entries = recs.into_iter().map(Entry::Record).collect();
        sec.entries.extend(extra);
        if let Some(sy) = p.main_mut().section_mut("SYMBOLS") {
            for r in sy.records_mut() {
                if let Some(v) = r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) {
                    if let Some(n) = map.get(&v) {
                        if *n != v {
                            r.set("pge", &n.to_string());
                        }
                    }
                }
            }
        }
        p.mark_modified();
        p.reload_pages();
    }

    /// Value of a form field kind for a page (None = unknown kind, untouched).
    fn field_value(&self, num: i64, kind: &str) -> Option<String> {
        let p = self.project()?;
        let r = self.pge_record(num)?;
        let nums: Vec<i64> = p.pages.iter().map(|x| x.num).collect();
        let pos = nums.iter().position(|n| *n == num)?;
        let g = |k: &str| r.get_str(k).unwrap_or_default();
        Some(match kind {
            "Pge_num" => num.to_string(),
            "Pge_lst" => nums.last().copied().unwrap_or(num).to_string(),
            "Pge_nxt" => nums.get(pos + 1).map(|n| n.to_string()).unwrap_or_default(),
            "Pge_prv" => pos.checked_sub(1).and_then(|i| nums.get(i)).map(|n| n.to_string()).unwrap_or_default(),
            "Pge_tit_0" => g("txt"),
            "Pge_anl" => {
                let a = g("anl");
                if a.is_empty() {
                    String::new()
                } else {
                    format!("={a}")
                }
            }
            "Pge_ort" => {
                let o = g("ort");
                if o.is_empty() {
                    String::new()
                } else {
                    format!("+{o}")
                }
            }
            "Pge_idx" => g("idx"),
            "Pro_0" => p.header("txt").unwrap_or_default(),
            "Pro_1" => p.header("tx1").unwrap_or_default(),
            "Pro_2" => p.header("tx2").unwrap_or_default(),
            k if k.starts_with("Pge_cre_") => crate::session::format_date(&g("cre"), &k["Pge_cre_".len()..]),
            _ => return None,
        })
    }

    /// Updates all form fields on all pages (only where the text differs).
    pub fn update_fields(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let updates: Vec<(usize, String)> = self.pages[&n]
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.raw_kind().starts_with("Feld"))
                .filter_map(|(i, o)| {
                    let k = o.raw_get("kind")?;
                    // path number above the path: "sheet.path" from the middle of the field (follows sheet number and division)
                    let v = if k.trim() == "Pge_path" {
                        let r = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
                        format!("{n}.{}", self.pages[&n].doc.header().path_at(r[0] + r[2] / 2.0))
                    } else {
                        self.field_value(n, k.trim())?
                    };
                    (o.text().unwrap_or_default() != v).then_some((i, v))
                })
                .collect();
            if !updates.is_empty() {
                let doc = self.doc_mut(n).unwrap();
                let enc = doc.enc;
                for (i, v) in updates {
                    doc.objects[i].set_text(&v, enc);
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Cross reference texts of interruption points (`sLge` = "/" + partner lage).
    pub fn refresh_cross_refs(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let p = self.project().unwrap();
        let lages: HashMap<kxmodel::PlacementId, String> = p.symbols().filter_map(|r| Some((crate::devices::placement_id(rec_index(r)), r.get_str("lage")?.trim().to_string()))).collect();
        let mut updates = Vec::new();
        for n in nums {
            let Some(facts) = self.page_facts(n) else { continue };
            // locked groups too: the channel rows of PLC cards are in the schematic that way
            for g in &facts.all_groups {
                // (points without counterpart keep their text, as EWF does;
                // `fit_breaks` empties it for points set in by the user)
                let Some(lage) = g.link.and_then(|r| lages.get(&r)) else { continue };
                let want = format!("/{lage}");
                updates.extend(g.lge.iter().filter(|(_, t)| *t != want).map(|(i, _)| (n, *i, want.clone())));
            }
        }
        let changed = updates.len();
        for (n, i, t) in updates {
            self.set_object_text(n, i, &t);
        }
        Ok(changed)
    }
}
