//! Schema structure ("Schema-Aufbau"): pages grouped by plant (`=Anlage`)
//! and location (`+Ort`) as stored in `PAGES anl/ort`, and the functions /
//! aggregates of a page = the column titles at the top of its columns
//! (e.g. "Steuersicherung", "Vorwärts", "PU001 Pumpe").
//!
//! Column titles in EWF sheets are plain `Obj Text` in the band
//! below the column numbers (sample: `rect 80 1082 160 12`, `tjust 1`,
//! frame top 1148, columns of 200 pt from `zero`).

use super::{PageSettings, Session};
use crate::doc::Doc;
use crate::style::Attr;
use std::path::Path;

/// Height of the band below the frame top that holds column titles.
const TITLE_BAND: f64 = 90.0;

/// A function / aggregate of a page (column title).
#[derive(Clone, Debug, PartialEq)]
pub struct PageFunction {
    pub title: String,
    /// column (1-based) and the title text
    pub column: i64,
    pub obj: kxmodel::ElementId,
    /// centre of the title (page coordinates)
    pub at: [f64; 2],
}

/// Pages of one plant / location.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageGroup {
    pub anl: String,
    pub ort: String,
    pub pages: Vec<(i64, String)>,
}

impl Session {
    /// Column geometry of a page: (x of column 1, column width, number of columns).
    pub fn columns(&self, num: i64) -> Option<(f64, f64, i64)> {
        let h = self.doc(num)?.header();
        let dx = if h.paths[2] > 0.0 { h.paths[2] } else { 200.0 };
        let x0 = h.zero[0];
        let right = h.frame[0] + h.frame[2];
        let n = (((right - x0) / dx).round() as i64).max(1);
        Some((x0, dx, n))
    }

    /// Functions (column titles) of a page, left to right.
    pub fn page_functions(&self, num: i64) -> Vec<PageFunction> {
        if self.columns(num).is_none() {
            return vec![];
        }
        self.page_facts(num).map(|f| f.functions.clone()).unwrap_or_default()
    }

    /// Pages grouped by plant and location, in page order.
    pub fn page_groups(&self) -> Vec<PageGroup> {
        let mut out: Vec<PageGroup> = Vec::new();
        for (n, t) in self.page_list() {
            let ps = self.page_settings(n).unwrap_or_default();
            let (anl, ort) = (clean(&ps.anl), clean(&ps.ort));
            match out.iter_mut().find(|g| g.anl == anl && g.ort == ort) {
                Some(g) => g.pages.push((n, t)),
                None => out.push(PageGroup { anl, ort, pages: vec![(n, t)] }),
            }
        }
        out
    }

    /// Creates the pages of a new plant: `titles` from `first` on, each
    /// from `form`, with `anl`/`ort` set. Returns the page numbers.
    pub fn create_plant(&mut self, anl: &str, ort: &str, first: i64, titles: &[String], form: &Path) -> std::io::Result<Vec<i64>> {
        let used: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut nums = Vec::new();
        let mut n = first;
        for t in titles {
            while used.contains(&n) || nums.contains(&n) {
                n += 1;
            }
            nums.push(n);
            n += 1;
            let _ = t;
        }
        for (num, title) in nums.iter().zip(titles) {
            self.add_page(*num, form, title)?;
            let mut ps = self.page_settings(*num).unwrap_or_default();
            ps.anl = anl.trim().to_string();
            ps.ort = ort.trim().to_string();
            ps.title = title.clone();
            self.set_page_settings(*num, &ps);
        }
        Ok(nums)
    }

    /// Sets the plant / location of pages.
    pub fn set_pages_plant(&mut self, pages: &[i64], anl: &str, ort: Option<&str>) {
        for &n in pages {
            let Some(mut ps) = self.page_settings(n) else { continue };
            ps.anl = anl.trim().to_string();
            if let Some(o) = ort {
                ps.ort = o.trim().to_string();
            }
            let _: &PageSettings = &ps;
            self.set_page_settings(n, &ps);
        }
    }

    /// Writes a function / aggregate title at the top of `column` (like the
    /// column titles in EWF sheets). Returns the text object.
    pub fn add_function_title(&mut self, num: i64, column: i64, title: &str) -> Option<kxmodel::ElementId> {
        let (x0, dx, _) = self.columns(num)?;
        let h = self.doc(num)?.header();
        let top = h.frame[1] + h.frame[3];
        let x = x0 + (column - 1) as f64 * dx + 20.0;
        let i = self.add_text(num, [x, top - 66.0], title, 12.0)?;
        self.set_obj_style(num, i, Attr::Tface, "2");
        self.set_obj_style(num, i, Attr::Tjust, "1");
        let doc = self.doc_mut(num)?;
        let k = doc.slot_of(i.as_u32())?;
        doc.objects[k].raw_set_nums("rect", &[x, top - 66.0, dx - 40.0, 12.0]);
        Some(i)
    }
}

fn clean(s: &str) -> String {
    let t = s.trim();
    if t == "-" {
        String::new()
    } else {
        t.to_string()
    }
}

/// Functions (column titles) of a sheet, left to right (part of the sheet facts).
pub fn functions_of(doc: &Doc) -> Vec<PageFunction> {
    let h = doc.header();
    let top = h.frame[1] + h.frame[3];
    let ids = doc.ids();
    let mut v: Vec<PageFunction> = doc
        .objects
        .iter()
        .zip(ids.into_iter().map(kxmodel::ElementId::from_u32))
        .map(|(o, i)| (i, o))
        .filter(|(_, o)| o.raw_kind() == "Text")
        .filter_map(|(i, o)| {
            let r = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
            if r[1] + r[3] < top - TITLE_BAND || r[1] > top {
                return None;
            }
            let title = o.text()?.replace('\n', " ").trim().to_string();
            if title.is_empty() {
                return None;
            }
            let cx = r[0] + r[2] / 2.0;
            Some(PageFunction { title, column: h.path_at(cx), obj: i, at: [cx, r[1] + r[3] / 2.0] })
        })
        .collect();
    v.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
    v
}
