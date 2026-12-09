//! A detected difference and the comparison of the open schema with an older state.

use super::diff::diff_docs;
use crate::doc::Doc;
use crate::project::Project;
use crate::raw::Record;
use crate::session::Session;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ChangeKind {
    New,
    Changed,
    Moved,
    Removed,
    PageNew,
    PageRemoved,
}

impl ChangeKind {
    pub fn label(self) -> &'static str {
        match self {
            ChangeKind::New => "neu",
            ChangeKind::Changed => "geändert",
            ChangeKind::Moved => "verschoben",
            ChangeKind::Removed => "entfallen",
            ChangeKind::PageNew => "Blatt neu",
            ChangeKind::PageRemoved => "Blatt entfallen",
        }
    }
}

/// One detected difference.
#[derive(Clone, Debug, PartialEq)]
pub struct Change {
    pub page: i64,
    pub kind: ChangeKind,
    pub what: String,
    /// stable id for overrides (page, kind, device or place)
    pub key: String,
    /// area in the new state / in the old state (x0, y0, x1, y1)
    pub new_box: Option<[f64; 4]>,
    pub old_box: Option<[f64; 4]>,
    /// objects (ids in the new / old page) that make up the change,
    /// for colouring the real lines and symbols
    pub new_objs: Vec<kxmodel::ElementId>,
    pub old_objs: Vec<kxmodel::ElementId>,
}

impl Session {
    /// Differences between the open schema (in memory) and an older state
    /// (`old`). Pages in `skip` (e.g. the change sheet) are left out.
    pub fn diff_against(&mut self, old: &Project, skip: &[i64]) -> std::io::Result<Vec<Change>> {
        self.diff_against_cached(old, skip, &mut HashMap::new())
    }

    /// Like [`Session::diff_against`], with a cache for the pages of the old state.
    pub fn diff_against_cached(&mut self, old: &Project, skip: &[i64], cache: &mut HashMap<i64, Doc>) -> std::io::Result<Vec<Change>> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let new_logos = self.logos();
        let old_logos: Vec<Record> = old.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
        let mut out = Vec::new();
        for n in &nums {
            if skip.contains(n) {
                continue;
            }
            let title = self.page_list().into_iter().find(|p| p.0 == *n).map(|p| p.1).unwrap_or_default();
            match old.page_by_num(*n) {
                None => out.push(Change {
                    page: *n,
                    kind: ChangeKind::PageNew,
                    what: format!("Blatt {n} „{title}“ neu"),
                    key: format!("{n}|page|new"),
                    new_box: None,
                    old_box: None,
                    new_objs: vec![],
                    old_objs: vec![],
                }),
                Some(info) => {
                    if info.txt.trim() != title.trim() {
                        out.push(Change {
                            page: *n,
                            kind: ChangeKind::Changed,
                            what: format!("Blatttitel „{}“ → „{}“", info.txt.trim(), title.trim()),
                            key: format!("{n}|page|title"),
                            new_box: None,
                            old_box: None,
                            new_objs: vec![],
                            old_objs: vec![],
                        });
                    }
                    if !cache.contains_key(n) {
                        let Ok(d) = old.load_page(*n) else { continue };
                        cache.insert(*n, d);
                    }
                    let nd = &self.pages[n].doc;
                    out.extend(diff_docs(&cache[n], &old_logos, nd, &new_logos, *n));
                }
            }
        }
        for info in &old.pages {
            if !nums.contains(&info.num) && !skip.contains(&info.num) {
                out.push(Change {
                    page: info.num,
                    kind: ChangeKind::PageRemoved,
                    what: format!("Blatt {} „{}“ entfallen", info.num, info.txt.trim()),
                    key: format!("{}|page|del", info.num),
                    new_box: None,
                    old_box: None,
                    new_objs: vec![],
                    old_objs: vec![],
                });
            }
        }
        Ok(out)
    }
}
