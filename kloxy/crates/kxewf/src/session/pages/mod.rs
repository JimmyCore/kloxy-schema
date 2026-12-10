//! Page management: remove, move, insert, template, fields.
//!
//! Invariants kept (as found in EWF projects):
//! * `PAGES` records are sorted by page number and numbered `Pge 1..n`;
//!   `Sym pge` refers to that index.
//! * `lage` of a symbol is "<page num>.<column>".
//! * Form fields (`Feld_lck kind Pge_*`, `Pro_*`) show the page/project data.

mod copy;
mod plants;
mod settings;

pub(super) use copy::clip_from;
pub use copy::{copy_targets, swap_page_prefix, swap_words};
pub use plants::{compact_pages, is_plant_code, plant_pages_of, plants_of};
pub use settings::PageSettings;

use super::Session;
use crate::project::rec_index;
use crate::raw::Entry;
use std::collections::BTreeSet;

impl Session {
    /// Removes a page; references to its symbols are cleared everywhere.
    pub fn remove_page(&mut self, num: i64) -> std::io::Result<()> {
        if self.project().and_then(|p| p.page_by_num(num)).is_none() {
            return Err(std::io::Error::other(format!("Blatt {num} gibt es nicht")));
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let idx = self.project().unwrap().page_by_num(num).unwrap().index;
        let mut ids: BTreeSet<i64> = self.pages[&num].doc.objects.iter().filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).filter(|s| *s > 0).collect();
        ids.extend(self.project().unwrap().symbols().filter(|r| r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) == Some(idx)).map(rec_index));
        // partners on other pages: clear ref and cross reference text
        for n in nums.iter().filter(|n| **n != num) {
            let doc = &self.pages[n].doc;
            let mut hits = Vec::new();
            for (s, e) in doc.groups() {
                if let Some(si) = (s..=e).find(|i| doc.objects[*i].raw_kind() == "Symb" && doc.objects[*i].raw_int("ref").map(|r| ids.contains(&r)).unwrap_or(false)) {
                    hits.push(si);
                    hits.extend((s..=e).filter(|i| doc.objects[*i].raw_kind() == "sLge"));
                }
            }
            if !hits.is_empty() {
                let doc = self.doc_mut(*n).unwrap();
                for i in hits {
                    let o = &mut doc.objects[i];
                    if o.raw_kind() == "Symb" {
                        o.rec.set("ref", "0");
                    } else {
                        o.rec.remove("text");
                    }
                }
            }
        }
        let ids: Vec<i64> = ids.into_iter().collect();
        let p = self.project_mut().unwrap();
        p.remove_syms(&ids);
        if let Some(sec) = p.main_mut().section_mut("PAGES") {
            sec.entries.retain(|e| !matches!(e, Entry::Record(r) if rec_index(r) == idx));
            let c = sec.records().count();
            sec.set_count(c);
        }
        p.mark_modified();
        p.reload_pages();
        self.removed_syms.extend(ids);
        self.pages.remove(&num);
        self.delete_files.insert(num);
        self.normalize_pages();
        self.update_fields()?;
        Ok(())
    }

    /// Gives a page a new number (file, header, lage, cross references, fields).
    pub fn move_page(&mut self, old: i64, new: i64) -> std::io::Result<()> {
        if old == new {
            return Ok(());
        }
        let p = self.project().ok_or_else(|| std::io::Error::other("kein Projekt"))?;
        if p.page_by_num(new).is_some() {
            return Err(std::io::Error::other(format!("Blatt {new} existiert bereits")));
        }
        let idx = p.page_by_num(old).ok_or_else(|| std::io::Error::other(format!("Blatt {old} gibt es nicht")))?.index;
        if !(1..=9999).contains(&new) {
            return Err(std::io::Error::other("Blattnummer 1…9999"));
        }
        self.ensure_loaded(old)?;
        let mut st = self.pages.remove(&old).unwrap();
        crate::doc::edit_doc(&mut st.doc).set_header("number", &new.to_string());
        st.dirty = true;
        self.pages.insert(new, st);
        self.delete_files.insert(old);
        self.delete_files.remove(&new);
        let p = self.project_mut().unwrap();
        p.set_page_field(idx, "num", &new.to_string());
        // lage "old.col" -> "new.col"
        if let Some(sec) = p.main_mut().section_mut("SYMBOLS") {
            for r in sec.records_mut() {
                if r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) == Some(idx) {
                    if let Some(l) = r.get_str("lage") {
                        if let Some((_, col)) = l.trim().split_once('.') {
                            r.set("lage", &format!("{new}.{col}"));
                        }
                    }
                }
            }
        }
        p.mark_modified();
        self.normalize_pages();
        self.refresh_cross_refs()?;
        self.update_fields()?;
        Ok(())
    }
}
