//! Loop 5: keeps the `row` entries of list objects up to date.
//!
//! Rules (reproduce the sample project exactly, see tests/loop5.rs):
//! * `Pge_*` (table of contents): rows are page numbers `first..` – fixed,
//!   never rewritten.
//! * `Stk_*` (bill of materials): `Typ` indices with a count > 0, in TYPES
//!   order, starting at entry `first`; unused rows are `0`.
//! * `Kle_*` (terminal plan): `Kle` indices in KLEMMEN order.
//! * `Kab_*` (cable list): one row per cable tag (Ken), its lowest Sym id
//!   among `MKab_*` symbols, ascending (further cores share the Ken).
//!
//! The number of rows of a list never changes (it is the printed size).

use super::Session;
use crate::project::rec_index;
use crate::raw::Line;

impl Session {
    fn list_entries(&self, family: &str) -> Option<Vec<i64>> {
        let p = self.project()?;
        Some(match family {
            "Stk" => p
                .main
                .section("TYPES")
                .map(|s| {
                    s.records()
                        .enumerate()
                        .filter(|(_, r)| r.get_str("cnt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) > 0)
                        .map(|(i, _)| i as i64 + 1)
                        .collect()
                })
                .unwrap_or_default(),
            "Kle" => p.main.section("KLEMMEN").map(|s| s.records().map(rec_index).collect()).unwrap_or_default(),
            "Kab" => {
                // one row per cable (tag): the lowest Sym id of each Ken
                let mut first: std::collections::BTreeMap<String, i64> = std::collections::BTreeMap::new();
                for r in p.symbols().filter(|r| r.get_str("kind").map(|k| k.trim().starts_with("MKab")).unwrap_or(false)) {
                    let key = r.get_str("ken").unwrap_or_else(|| format!("sym{}", rec_index(r)));
                    let e = first.entry(key).or_insert(rec_index(r));
                    *e = (*e).min(rec_index(r));
                }
                let mut v: Vec<i64> = first.into_values().collect();
                v.sort();
                v
            }
            _ => return None,
        })
    }

    /// Rewrites list rows where the project changed. Returns changed lists.
    pub fn refresh_lists(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let mut upd: Vec<(usize, Vec<i64>)> = Vec::new();
            for (i, o) in self.pages[&n].doc.objects.iter().enumerate() {
                if o.kind() != "List" {
                    continue;
                }
                let kind = o.get("kind").unwrap_or_default();
                let family = kind.trim().split('_').next().unwrap_or("").to_string();
                let Some(entries) = self.list_entries(&family) else { continue };
                let rows: Vec<i64> = o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str().trim().parse().unwrap_or(0)).collect();
                let first = o.int("first").unwrap_or(1).max(1) as usize;
                let want: Vec<i64> = (0..rows.len()).map(|k| entries.get(first - 1 + k).copied().unwrap_or(0)).collect();
                if want != rows {
                    upd.push((i, want));
                }
            }
            if upd.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).unwrap();
            for (i, want) in upd {
                let mut it = want.into_iter();
                for l in doc.objects[i].rec.lines.iter_mut() {
                    if l.key() == b"row" {
                        if let Some(v) = it.next() {
                            *l = Line::new(format!("row {v}"));
                        }
                    }
                }
                changed += 1;
            }
        }
        Ok(changed)
    }
}
