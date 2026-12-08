//! Loop 5: keeps the `row` entries of list objects up to date.
//!
//! Rules (reproduce the sample project exactly, see tests/it/listen/zeilen.rs):
//! * `Pge_*` (table of contents): rows are page numbers `first..` – fixed,
//!   never rewritten.
//! * `Stk_*` (bill of materials): `Typ` indices with a count > 0, in TYPES
//!   order, starting at entry `first`; unused rows are `0`.
//! * `Kle_*` (terminal plan): `Kle` indices in KLEMMEN order, or (`TerminalOrder::Strip`) by terminal strip and then
//!   by terminal number, naturally (`X1:2` before `X1:10`).
//! * `Kab_*` (cable list): one row per cable tag (Ken), its lowest Sym id
//!   among `MKab_*` symbols, ascending (further cores share the Ken).
//!
//! The number of rows of a list never changes (it is the printed size).

use super::Session;
use crate::project::{rec_index, Project};
use crate::raw::Line;

/// Reihenfolge der Klemmen im Klemmenplan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TerminalOrder {
    /// wie eingefügt (Reihenfolge der KLEMMEN, wie EWF selbst)
    #[default]
    Ewf,
    /// nach Leiste, dann nach Klemmennummer
    Strip,
}

/// Sortierschlüssel „natürlich“: Zahlen als Zahlen (`2` vor `10`), Buchstaben ohne Gross/Klein.
pub fn natural_key(s: &str) -> Vec<(u8, String, u64)> {
    let mut out = Vec::new();
    let mut chars = s.trim().chars().peekable();
    while let Some(&c) = chars.peek() {
        if c.is_ascii_digit() {
            let mut d = String::new();
            while let Some(&c) = chars.peek().filter(|c| c.is_ascii_digit()) {
                d.push(c);
                chars.next();
            }
            out.push((1, String::new(), d.parse().unwrap_or(u64::MAX)));
        } else {
            let mut t = String::new();
            while let Some(&c) = chars.peek().filter(|c| !c.is_ascii_digit()) {
                t.extend(c.to_lowercase());
                chars.next();
            }
            out.push((0, t, 0));
        }
    }
    out
}

/// Leiste (Kennzeichen ohne `-`) und Klemmennummer eines KLEMMEN-Eintrags.
pub fn terminal_of(p: &Project, kle: &crate::raw::Record) -> Option<(String, String)> {
    let v = crate::num::parse_nums(kle.get("kle")?.value());
    let s = p.sym(*v.first()? as i64)?;
    let c = v.get(1).copied().unwrap_or(0.0).max(0.0) as usize;
    let strip = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).and_then(|k| k.get_str("txt")).unwrap_or_default();
    let num = s.get_all("ans").nth(c).map(|l| l.value_str()).unwrap_or_default();
    Some((strip.trim().to_string(), num.trim().to_string()))
}

/// Die Klemme (ihre Darstellung, `kle`) eines `Kle`-Eintrags; `None` ohne Eintrag oder Klemme.
pub fn terminal_placement(p: &Project, entry: i64) -> Option<kxmodel::PlacementId> {
    let rec = p.main.section("KLEMMEN")?.records().find(|r| rec_index(r) == entry)?;
    let kle = rec.get("kle").and_then(|l| crate::num::parse_nums(l.value()).first().copied())? as i64;
    (kle > 0).then(|| crate::devices::placement_id(kle))
}

/// `Kle`-Indizes des Projekts in der gewünschten Reihenfolge.
pub fn terminal_entries(p: &Project, order: TerminalOrder) -> Vec<i64> {
    let Some(sec) = p.main.section("KLEMMEN") else { return vec![] };
    let mut v: Vec<(i64, Option<(String, String)>)> = sec.records().map(|r| (rec_index(r), terminal_of(p, r))).collect();
    if order == TerminalOrder::Strip {
        // Folgeklemmen ohne eigenes Kennzeichen (EWF trägt es nur an der ersten Klemme einer Reihe) gehören zur Leiste
        // des Eintrags davor
        let mut last = String::new();
        for (_, t) in v.iter_mut() {
            if let Some((strip, _)) = t {
                if strip.is_empty() {
                    strip.clone_from(&last);
                } else {
                    last.clone_from(strip);
                }
            }
        }
        // stabil: gleiche Leiste und Nummer bleiben in EWF-Reihenfolge; Einträge ohne Klemme ans Ende
        v.sort_by_cached_key(|(_, t)| match t {
            Some((strip, num)) => (0, natural_key(strip), natural_key(num)),
            None => (1, vec![], vec![]),
        });
    }
    v.into_iter().map(|(i, _)| i).collect()
}

impl Session {
    fn list_entries(&self, family: &str) -> Option<Vec<i64>> {
        let p = self.project()?;
        Some(match family {
            "Stk" => p
                .main
                .section("TYPES")
                .map(|s| s.records().enumerate().filter(|(_, r)| r.get_str("cnt").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0) > 0).map(|(i, _)| i as i64 + 1).collect())
                .unwrap_or_default(),
            "Kle" => terminal_entries(p, self.terminal_order),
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
                if o.raw_kind() != "List" {
                    continue;
                }
                let kind = o.raw_get("kind").unwrap_or_default();
                let family = kind.trim().split('_').next().unwrap_or("").to_string();
                let Some(entries) = self.list_entries(&family) else { continue };
                let rows: Vec<i64> = o.rec.lines.iter().filter(|l| l.key() == b"row").map(|l| l.value_str().trim().parse().unwrap_or(0)).collect();
                let first = o.raw_int("first").unwrap_or(1).max(1) as usize;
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
