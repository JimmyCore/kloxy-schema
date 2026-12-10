//! Interruption points: pairing of `nxt` and `prv` across pages.

use crate::project::{rec_index, SYM_ORDER};
use crate::session::Session;
use std::collections::HashMap;

impl Session {
    /// "Abbruchstellen neu zuweisen": links interruption points (`lAbb_nxt`
    /// / `lAbb_prv`, also `LAbb_*`) like EWF does (verified on all 24
    /// points of the sample):
    /// * `sym` (+ `Symb ref`): a `nxt` on page P pairs with the `prv` with
    ///   the same potential (first `ans`) and tag (`ken`) on the nearest
    ///   following page that has one;
    /// * `abb`: `prv` and `nxt` with the same potential and tag on the same page.
    ///
    /// Returns the number of changed links.
    pub fn reassign_breaks(&mut self) -> std::io::Result<usize> {
        self.reassign_breaks_inner()
    }

    /// Tag for a new interruption point of potential `ans` on page `num`
    /// (`next` = the right one, `Verweis >`). Points pair by potential and tag,
    /// so a new point takes the tag of its counterpart: for `>` the `<` on the
    /// nearest following page, for `<` the `>` on the nearest page before.
    /// Else the tag of another point of that potential, else of any point on the page.
    pub fn break_tag_for(&self, num: i64, ans: &str, next: bool) -> Option<String> {
        let p = self.project()?;
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        let pts: Vec<(bool, i64, String, i64)> = p
            .symbols()
            .filter_map(|s| {
                let k = s.get_str("kind").unwrap_or_default().trim().to_ascii_lowercase();
                let nx = match k.as_str() {
                    "labb_nxt" => true,
                    "labb_prv" => false,
                    _ => return None,
                };
                let page = s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| page_num.get(&i).copied())?;
                let a = s.get_all("ans").next().map(|l| l.value_str().trim().to_string()).unwrap_or_default();
                let ken = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok())?;
                Some((nx, page, a, ken))
            })
            .collect();
        let ans = ans.trim();
        let pick = if next { pts.iter().filter(|x| !x.0 && x.2 == ans && x.1 > num).min_by_key(|x| x.1) } else { pts.iter().filter(|x| x.0 && x.2 == ans && x.1 < num).max_by_key(|x| x.1) }
            .or_else(|| pts.iter().filter(|x| x.2 == ans).min_by_key(|x| (x.1 - num).abs()))
            .or_else(|| pts.iter().find(|x| x.1 == num))?;
        let txt = p.ken(pick.3)?.get_str("txt")?.trim().to_string();
        (!txt.is_empty()).then_some(txt)
    }

    /// Interruption points of the potential `ans` in the whole project: (page, towards the right `>`), ordered by page.
    /// Read from the project file, without loading pages.
    pub fn break_pages(&self, ans: &str) -> Vec<(i64, bool)> {
        let Some(p) = self.project() else { return Vec::new() };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        let ans = ans.trim();
        let mut out: Vec<(i64, bool)> = p
            .symbols()
            .filter_map(|s| {
                let next = match s.get_str("kind").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
                    "labb_nxt" => true,
                    "labb_prv" => false,
                    _ => return None,
                };
                let page = s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| page_num.get(&i).copied())?;
                let a = s.get_all("ans").next().map(|l| l.value_str().trim().to_string()).unwrap_or_default();
                (a == ans).then_some((page, next))
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// Interruption points that came onto page `num` with the objects
    /// `ids` (an own net layout, a pasted rail) take the tag of their
    /// counterparts on the neighbouring sheets, so they pair; then all points
    /// are linked again. Returns the number of points that got another tag.
    pub fn fit_breaks(&mut self, num: i64, ids: &[kxmodel::ElementId]) -> std::io::Result<usize> {
        let Some(doc) = self.doc(num) else { return Ok(0) };
        let range = doc.slots_of(ids);
        let Some(p) = self.project() else { return Ok(0) };
        // (sym, next, connection name, index of the sKen object)
        let mut pts: Vec<(i64, bool, String, Option<usize>)> = Vec::new();
        for &i in &range {
            let Some(o) = doc.objects.get(i) else { break };
            if o.raw_kind() != "Symb" {
                continue;
            }
            let Some(id) = o.raw_int("sym").filter(|v| *v > 0) else { continue };
            let Some(r) = p.sym(id) else { continue };
            let next = match r.get_str("kind").unwrap_or_default().trim().to_ascii_lowercase().as_str() {
                "labb_nxt" => true,
                "labb_prv" => false,
                _ => continue,
            };
            let ans = r.get_all("ans").next().map(|l| l.value_str().trim().to_string()).unwrap_or_default();
            if ans.is_empty() {
                continue;
            }
            let ken = range.iter().copied().find(|j| doc.objects.get(*j).map(|x| x.raw_kind() == "sKen" && x.raw_int("sym") == Some(id)).unwrap_or(false));
            pts.push((id, next, ans, ken));
        }
        let mut changed = 0;
        for (id, next, ans, ken) in pts {
            let Some(tag) = self.break_tag_for(num, &ans, next) else { continue };
            let now = self
                .project()
                .and_then(|p| p.sym(id))
                .and_then(|r| r.get_str("ken"))
                .and_then(|v| v.trim().parse::<i64>().ok())
                .and_then(|k| self.project().and_then(|p| p.ken(k)))
                .and_then(|k| k.get_str("txt"))
                .map(|t| t.trim().to_string());
            if now.as_deref() == Some(tag.as_str()) {
                continue;
            }
            match ken {
                Some(i) => self.set_object_text_slots(num, i, &tag),
                None => {
                    let _ = self.retag_symbol(num, id, &tag);
                }
            }
            changed += 1;
        }
        self.reassign_breaks_inner()?;
        self.refresh_cross_refs()?;
        // points without counterpart: no place (a copied text would lead to a wrong sheet)
        let lone: Vec<usize> = match self.doc(num) {
            Some(d) => d
                .groups()
                .into_iter()
                .filter(|(a, _)| range.contains(a))
                .filter(|(a, b)| {
                    d.objects[*a..=*b].iter().any(|o| {
                        o.raw_kind() == "Symb"
                            && o.raw_get("kind").map(|k| matches!(k.trim().to_ascii_lowercase().as_str(), "labb_nxt" | "labb_prv")).unwrap_or(false)
                            && o.raw_int("ref").unwrap_or(0) <= 0
                    })
                })
                .flat_map(|(a, b)| (a..=b).filter(|i| d.objects[*i].raw_kind() == "sLge" && !d.objects[*i].text().unwrap_or_default().trim().is_empty()).collect::<Vec<_>>())
                .collect(),
            None => Vec::new(),
        };
        for i in lone {
            self.set_object_text_slots(num, i, "");
        }
        Ok(changed)
    }

    fn reassign_breaks_inner(&mut self) -> std::io::Result<usize> {
        let Some(p) = self.project() else { return Ok(0) };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        struct Pt {
            id: i64,
            next: bool,
            page: i64,
            ans: String,
            ken: String,
        }
        let mut pts = Vec::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            let k = kind.trim().to_ascii_lowercase();
            let next = match k.as_str() {
                "labb_nxt" => true,
                "labb_prv" => false,
                _ => continue,
            };
            pts.push(Pt {
                id: rec_index(s),
                next,
                page: s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|i| page_num.get(&i).copied()).unwrap_or(0),
                ans: s.get_all("ans").next().map(|l| l.value_str().trim().to_string()).unwrap_or_default(),
                ken: s.get_str("ken").unwrap_or_default().trim().to_string(),
            });
        }
        let mut partner: HashMap<i64, i64> = HashMap::new();
        let mut same: HashMap<i64, i64> = HashMap::new();
        for a in pts.iter().filter(|a| a.next) {
            let b = pts.iter().filter(|b| !b.next && b.ans == a.ans && b.ken == a.ken && b.page > a.page).min_by_key(|b| (b.page, b.id));
            if let Some(b) = b {
                partner.insert(a.id, b.id);
                partner.insert(b.id, a.id);
            }
            if let Some(b) = pts.iter().find(|b| !b.next && b.ans == a.ans && b.ken == a.ken && b.page == a.page) {
                same.insert(a.id, b.id);
                same.insert(b.id, a.id);
            }
        }
        let ids: Vec<i64> = pts.iter().map(|x| x.id).collect();
        let mut changed = 0;
        let p = self.project_mut().unwrap();
        for id in &ids {
            let Some(mut r) = p.sym(*id).cloned() else { continue };
            let before = r.clone();
            for (key, map) in [("sym", &partner), ("abb", &same)] {
                match map.get(id) {
                    Some(v) => r.set_ordered(key, &v.to_string(), SYM_ORDER),
                    None => r.remove(key),
                }
            }
            if r != before {
                p.put_sym(r);
                changed += 1;
            }
        }
        // page objects: Symb ref = partner
        let nums: Vec<i64> = self.page_list().iter().map(|x| x.0).collect();
        for n in nums {
            self.ensure_loaded(n)?;
            let upd: Vec<(usize, i64)> = self.pages[&n]
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.raw_kind() == "Symb")
                .filter_map(|(i, o)| {
                    let s = o.raw_int("sym")?;
                    if !ids.contains(&s) {
                        return None;
                    }
                    let want = partner.get(&s).copied().unwrap_or(0);
                    (o.raw_int("ref").unwrap_or(0) != want).then_some((i, want))
                })
                .collect();
            if !upd.is_empty() {
                let doc = self.doc_mut(n).unwrap();
                for (i, v) in upd {
                    doc.objects[i].rec.set_ordered("ref", &v.to_string(), &["pt", "kind", "rect", "sym", "ref", "ext", "typ"]);
                    changed += 1;
                }
            }
        }
        if changed > 0 {
            self.refresh_cross_refs()?;
        }
        Ok(changed)
    }
}
