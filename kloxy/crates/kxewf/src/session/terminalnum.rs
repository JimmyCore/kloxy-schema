//! Terminal and cable numbering: numbers the terminals (`Kle_X`) of a strip and the cores (`Kab_W`) of a cable,
//! numbers pasted terminals on and writes the names into `main.ewm` and the `sAns` texts of the pages.

use super::Session;
use crate::project::rec_index;
use std::collections::{BTreeMap, HashMap};

/// Entry of a terminal strip: (sort key, Sym index, current name).
type StripEntry = ((i64, f64, f64), i64, String);

impl Session {
    /// Numbers terminals (`kind` suffix `Kle_X`) or cable cores (`Kab_W`) of
    /// one strip/cable (`ken`) or all, in order page / height / left to right.
    /// Names that are not numbers (N, PE …) are skipped when `only_numbered`.
    /// `reserve`: names equal to it are counted but kept.
    pub fn number_terminals(&mut self, family: &str, ken: Option<kxmodel::DeviceId>, start: i64, only_numbered: bool, reserve: &str) -> std::io::Result<usize> {
        let ken = ken.map(|k| k.as_i64());
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let Some(p) = self.project() else { return Ok(0) };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        // (ken) -> [(order key, sym id, current name)]
        let mut strips: BTreeMap<i64, Vec<StripEntry>> = BTreeMap::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            if !kind.ends_with(family) {
                continue;
            }
            let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            if ken.map(|x| x != k).unwrap_or(false) {
                continue;
            }
            let pge = s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
            let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
            let key = (page_num.get(&pge).copied().unwrap_or(0), pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0));
            let name = s.get_all("ans").next().map(|l| l.value_str()).unwrap_or_default();
            strips.entry(k).or_default().push((key, rec_index(s), name));
        }
        let mut renames: Vec<(i64, String)> = Vec::new();
        for (_, mut v) in strips {
            v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut n = start;
            for (_, id, name) in v {
                let t = name.trim();
                if only_numbered && !t.is_empty() && t.parse::<i64>().is_err() && t != reserve {
                    continue;
                }
                if !reserve.is_empty() && t == reserve {
                    n += 1;
                    continue;
                }
                if t != n.to_string() {
                    renames.push((id, n.to_string()));
                }
                n += 1;
            }
        }
        let count = renames.len();
        let map: HashMap<i64, String> = renames.into_iter().collect();
        self.apply_terminal_names(&map, &nums);
        Ok(count)
    }

    /// Terminals pasted onto page `num` (objects `ids`) that repeat a number of
    /// their strip get the next free numbers of that strip (left to right,
    /// top to bottom). Names that are not numbers (N, PE …) stay.
    pub fn number_pasted_terminals(&mut self, num: i64, ids: &[kxmodel::ElementId]) -> usize {
        let Some(doc) = self.doc(num) else { return 0 };
        let pasted: Vec<(i64, f64, f64)> = doc
            .slots_of(ids)
            .into_iter()
            .map(|i| &doc.objects[i])
            .filter(|o| o.raw_kind() == "Symb")
            .filter_map(|o| Some((o.raw_int("sym").filter(|s| *s > 0)?, o.raw_nums("pt").filter(|v| v.len() >= 2)?)))
            .map(|(s, pt)| (s, pt[0], pt[1]))
            .collect();
        let Some(p) = self.project() else { return 0 };
        let ids: std::collections::HashSet<i64> = pasted.iter().map(|x| x.0).collect();
        // strip (ken) -> highest number used by terminals that were already there
        let mut max: HashMap<i64, i64> = HashMap::new();
        for s in p.symbols() {
            if ids.contains(&rec_index(s)) || !s.get_str("kind").unwrap_or_default().ends_with("Kle_X") {
                continue;
            }
            let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            for a in s.get_all("ans") {
                if let Ok(n) = a.value_str().trim().parse::<i64>() {
                    let m = max.entry(k).or_insert(0);
                    *m = (*m).max(n);
                }
            }
        }
        // pasted terminals in reading order: left to right, then top to bottom
        let mut order: Vec<(i64, f64, f64)> = pasted.into_iter().filter(|(s, _, _)| p.sym(*s).and_then(|r| r.get_str("kind")).map(|k| k.ends_with("Kle_X")).unwrap_or(false)).collect();
        order.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal).then(b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal)));
        let mut map: HashMap<i64, String> = HashMap::new();
        for (id, _, _) in order {
            let Some(r) = p.sym(id) else { continue };
            let Some(k) = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            let name = r.get_all("ans").next().map(|l| l.value_str()).unwrap_or_default();
            let Ok(n) = name.trim().parse::<i64>() else { continue };
            let m = max.entry(k).or_insert(0);
            if n > *m {
                // still free: keep it, later copies count on from here
                *m = n;
                continue;
            }
            *m += 1;
            map.insert(id, m.to_string());
        }
        let count = map.len();
        if count > 0 {
            self.apply_terminal_names(&map, &[num]);
        }
        count
    }

    /// Writes new terminal names: first `ans` line in main.ewm and the first
    /// `sAns` of the symbol on the given pages.
    fn apply_terminal_names(&mut self, map: &HashMap<i64, String>, nums: &[i64]) {
        let Some(p) = self.project_mut() else { return };
        if let Some(sec) = p.main_mut().section_mut("SYMBOLS") {
            for r in sec.records_mut() {
                if let Some(t) = map.get(&rec_index(r)) {
                    if let Some(l) = r.lines.iter_mut().find(|l| l.key() == b"ans") {
                        *l = crate::raw::Line::new(format!("ans {t}"));
                    }
                }
            }
        }
        p.mark_modified();
        // pages: first sAns of the symbol
        for &n in nums {
            let Some(page) = self.pages.get(&n) else { continue };
            let hits: Vec<(usize, String)> = {
                let doc = &page.doc;
                let mut seen = std::collections::HashSet::new();
                doc.objects
                    .iter()
                    .enumerate()
                    .filter(|(_, o)| o.raw_kind() == "sAns")
                    .filter_map(|(i, o)| {
                        let s = o.raw_int("sym")?;
                        let t = map.get(&s)?;
                        seen.insert(s).then(|| (i, t.clone()))
                    })
                    .collect()
            };
            if hits.is_empty() {
                continue;
            }
            let doc = self.doc_mut(n).unwrap();
            let enc = doc.enc;
            for (i, t) in hits {
                let o = &mut doc.objects[i];
                o.set_text(&t, enc);
                super::fit_rect(o, &t);
            }
        }
    }

    /// Tags (Ken) of terminal strips / cables: (ken index, text).
    pub fn strips(&self, family: &str) -> Vec<(kxmodel::DeviceId, String)> {
        let Some(p) = self.project() else { return vec![] };
        let mut v: Vec<(kxmodel::DeviceId, String)> =
            p.kens().filter(|r| r.get_str("kind").map(|k| k.ends_with(family)).unwrap_or(false)).map(|r| (crate::devices::device_id(rec_index(r)), r.get_str("txt").unwrap_or_default())).collect();
        v.sort_by(|a, b| a.1.cmp(&b.1));
        v
    }
}
