//! "Schaltschrank aktualisieren": devices that belong to a cabinet but are
//! not in its device list yet (`CABINET` box) are added and put on a rail of
//! the cabinet view (`Work` object); the ranges (`first`/`count`) of the
//! rails follow.
//!
//! A device belongs to the cabinet of its tag's `+Ort` (or of its page).
//! Only devices whose type has dimensions in the project (`TYPES`: `wid`)
//! are taken, the others cannot be drawn. The rail is the one that already
//! carries the most devices of the same family (contactors next to
//! contactors, terminals next to terminals) if there is room, otherwise the
//! first rail with room.

use super::Session;
use crate::lists::{CabItem, ProjectLists};
use crate::project::rec_index;
use crate::raw::Line;
use std::collections::HashSet;

/// What an update did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CabinetUpdate {
    /// (tag, type, rail number 1…)
    pub added: Vec<(String, String, usize)>,
    /// added although the rail is full
    pub too_wide: Vec<String>,
}

pub(super) struct RailRef {
    /// line indices of `first` / `count` inside the Work object's records
    pub(super) first_line: usize,
    pub(super) count_line: usize,
    pub(super) first: usize,
    pub(super) count: usize,
    /// free width in mm is computed from the rail length
    pub(super) length_mm: f64,
}

pub(super) fn takes_room(it: &CabItem) -> bool {
    !it.brk && it.w > 0.0 && !matches!(it.montage.as_str(), "A-FC" | "A-FL")
}

/// Rails (`comp rail`) of a Work object in order, with the positions of
/// their `first` / `count` lines.
pub(super) fn read_rails(o: &crate::doc::Obj, scale: f64) -> Vec<RailRef> {
    let mut rails: Vec<RailRef> = Vec::new();
    let mut in_rail = false;
    let (mut fl, mut cl, mut first, mut count, mut len) = (0, 0, 1usize, 0usize, 0.0);
    for (i, l) in o.rec.lines.iter().enumerate() {
        match l.key() {
            b"comp" => {
                in_rail = l.value_str().trim() == "rail";
                (fl, cl, first, count, len) = (0, 0, 1, 0, 0.0);
            }
            b"end" if in_rail => {
                if fl > 0 && cl > 0 {
                    rails.push(RailRef { first_line: fl, count_line: cl, first, count, length_mm: len / scale });
                }
                in_rail = false;
            }
            b"rect" if in_rail => len = crate::num::parse_nums(l.value()).get(2).copied().unwrap_or(0.0),
            b"first" if in_rail => {
                fl = i;
                first = l.value_str().trim().parse().unwrap_or(1);
            }
            b"count" if in_rail => {
                cl = i;
                count = l.value_str().trim().parse().unwrap_or(0);
            }
            _ => {}
        }
    }
    rails
}

/// Cabinet data of a device as the view uses it (dimensions from `TYPES`).
pub(super) fn cab_item(p: &crate::project::Project, id: i64) -> Option<CabItem> {
    let s = p.sym(id)?;
    let typ = s.get_str("typ").unwrap_or_default().trim().to_string();
    let rec = p.main.section("TYPES").and_then(|t| t.records().find(|r| r.get_str("typ").map(|x| x.trim() == typ).unwrap_or(false)))?;
    let num = |k: &str| rec.get_str(k).unwrap_or_default().trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let tag = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).and_then(|k| k.get_str("txt")).unwrap_or_default().trim().to_string();
    Some(CabItem {
        brk: false,
        master: s.get_str("kind").map(|k| k.trim().starts_with('M')).unwrap_or(false),
        tag,
        typ,
        w: num("wid"),
        h: num("hig"),
        montage: rec.get_str("mon").unwrap_or_default().trim().to_string(),
        picture: None,
        sym: crate::devices::placement_id(id),
        master_sym: crate::devices::placement_id(id),
    })
}

impl Session {
    /// Number of the page that carries the cabinet view of `ort`.
    fn cabinet_page(&mut self, ort: &str) -> Option<(i64, usize)> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in nums {
            if self.ensure_loaded(n).is_err() {
                continue;
            }
            if let Some(doc) = self.doc(n) {
                if let Some(i) = doc.objects.iter().position(|o| o.raw_kind() == "Work" && o.raw_get("ort").map(|v| v.trim() == ort).unwrap_or(false)) {
                    return Some((n, i));
                }
            }
        }
        None
    }

    /// Orts that have a cabinet view.
    pub fn cabinet_orts(&mut self) -> Vec<String> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut out: Vec<String> = Vec::new();
        for n in nums {
            if self.ensure_loaded(n).is_err() {
                continue;
            }
            if let Some(doc) = self.doc(n) {
                for o in doc.objects.iter().filter(|o| o.raw_kind() == "Work") {
                    if let Some(ort) = o.raw_get("ort").map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                        if !out.contains(&ort) {
                            out.push(ort);
                        }
                    }
                }
            }
        }
        out
    }

    /// Adds the devices of `ort` that are missing in the cabinet list to
    /// the cabinet view. Nothing is changed if there is nothing to add.
    pub fn update_cabinet(&mut self, ort: &str) -> Result<CabinetUpdate, String> {
        let (page, wi) = self.cabinet_page(ort).ok_or_else(|| format!("Kein Schaltschrank-Blatt für +{ort} gefunden."))?;
        let p = self.project().ok_or("Das gibt es nur in Projekten.")?;
        let scale = self.doc(page).and_then(|d| d.objects[wi].raw_nums("scale")).and_then(|v| v.first().copied()).filter(|s| *s > 0.0).unwrap_or(0.8);
        let mut rails = read_rails(&self.doc(page).ok_or("Blatt nicht geladen")?.objects[wi], scale);
        if rails.is_empty() {
            return Err("Die Schaltschrank-Ansicht hat keine Hutschiene.".into());
        }
        // list as it is and the devices that are missing
        let lists = ProjectLists::new(p, &[]);
        let mut items: Vec<CabItem> = crate::lists::ListSource::cabinet_items(&lists, ort);
        let in_box: HashSet<i64> = {
            let sec = p.main.section("CABINET").ok_or("Das Projekt hat keine Schaltschrank-Liste.")?;
            let bx = sec.records().find(|r| r.head_value().trim() == ort).ok_or_else(|| format!("Keine Schaltschrank-Liste für +{ort}."))?;
            bx.lines.iter().filter(|l| l.key() == b"sym").filter_map(|l| l.value_str().trim().parse::<i64>().ok()).collect()
        };
        let page_ort = |pge: Option<i64>| -> String {
            let Some(pge) = pge else { return String::new() };
            p.main.section("PAGES").and_then(|s| s.records().find(|r| rec_index(r) == pge)).and_then(|r| r.get_str("ort")).unwrap_or_default().trim().trim_matches('-').to_string()
        };
        let mut missing: Vec<(i64, CabItem, String)> = Vec::new();
        let mut all_items: Vec<(i64, String)> = Vec::new();
        for s in p.symbols() {
            let id = rec_index(s);
            if in_box.contains(&id) {
                continue;
            }
            let kind = s.get_str("kind").unwrap_or_default().trim().to_string();
            if !(kind.starts_with('M') || kind.starts_with('m')) || kind.contains("Kab") || kind.contains("Abb") {
                continue;
            }
            let ken = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k));
            let dort = ken
                .and_then(|k| k.get_str("ort"))
                .map(|o| o.trim().trim_matches('-').to_string())
                .filter(|o| !o.is_empty())
                .unwrap_or_else(|| page_ort(s.get_str("pge").and_then(|g| g.trim().parse().ok())));
            if dort != ort {
                continue;
            }
            all_items.push((id, kind.clone()));
        }
        for (id, kind) in all_items {
            if let Some(it) = cab_item(p, id).filter(takes_room) {
                missing.push((id, it, kind));
            }
        }
        missing.sort_by_key(|m| (!m.2.starts_with('M'), m.0));
        let kinds_in_list: Vec<String> = {
            let sec = p.main.section("CABINET").and_then(|s| s.records().find(|r| r.head_value().trim() == ort));
            sec.map(|bx| {
                bx.lines
                    .iter()
                    .filter(|l| l.key() == b"sym")
                    .map(|l| l.value_str().trim().parse::<i64>().ok().and_then(|id| p.sym(id)).and_then(|s| s.get_str("kind")).map(|k| k.trim().get(1..).unwrap_or("").to_string()).unwrap_or_default())
                    .collect()
            })
            .unwrap_or_default()
        };
        if missing.is_empty() {
            return Ok(CabinetUpdate::default());
        }
        let missing_fam: Vec<(i64, String)> = missing.iter().map(|m| (m.0, m.2.trim().get(1..).unwrap_or("").to_string())).collect();
        let mut kinds = kinds_in_list;
        let mut out = CabinetUpdate::default();
        let mut inserts: Vec<(usize, i64)> = Vec::new(); // (list position 0-based, sym)
        for ((id, it, _), (_, fam)) in missing.iter().zip(missing_fam.iter()) {
            // rail loads in mm and number of devices of this family
            let used = |r: &RailRef, items: &[CabItem]| -> f64 { items.iter().skip(r.first - 1).take(r.count).filter(|x| takes_room(x)).map(|x| x.w).sum() };
            let same = |r: &RailRef, kinds: &[String]| kinds.iter().skip(r.first - 1).take(r.count).filter(|k| *k == fam).count();
            let fits = |r: &RailRef, items: &[CabItem]| r.length_mm - used(r, items) >= it.w;
            let mut best: Option<usize> = None;
            for (ri, r) in rails.iter().enumerate() {
                if same(r, &kinds) > 0 && fits(r, &items) && best.map(|b| same(r, &kinds) > same(&rails[b], &kinds)).unwrap_or(true) {
                    best = Some(ri);
                }
            }
            if best.is_none() {
                // terminals go to the lowest rail, everything else to the first with room
                best = if fam.starts_with("Kle") { rails.iter().rposition(|r| fits(r, &items)) } else { rails.iter().position(|r| fits(r, &items)) };
            }
            let (ri, full) = match best {
                Some(b) => (b, false),
                None => {
                    // nothing fits: the rail with the most devices of the family, else the last one
                    let b = (0..rails.len()).max_by_key(|i| (same(&rails[*i], &kinds), *i)).unwrap_or(rails.len() - 1);
                    (b, true)
                }
            };
            // position: end of the rail range, before a trailing break
            let r = &rails[ri];
            let mut pos = (r.first - 1 + r.count).min(items.len());
            if pos > r.first - 1 && items.get(pos - 1).map(|x| x.brk).unwrap_or(false) {
                pos -= 1;
            }
            items.insert(pos, it.clone());
            kinds.insert(pos.min(kinds.len()), fam.clone());
            inserts.push((pos, *id));
            rails[ri].count += 1;
            for later in rails.iter_mut().skip(ri + 1) {
                later.first += 1;
            }
            if full {
                out.too_wide.push(it.tag.clone());
            }
            out.added.push((it.tag.clone(), it.typ.clone(), ri + 1));
        }
        // write: box list (insert in the order the positions were chosen), count, rails
        let ids_in_order: Vec<i64> = inserts.iter().map(|x| x.1).collect();
        // The positions were chosen on the growing list: replay them in the same order.
        {
            let p = self.project_mut().ok_or("kein Projekt")?;
            let sec = p.main_mut().section_mut("CABINET").ok_or("keine Liste")?;
            let bx = sec.records_mut().find(|r| r.head_value().trim() == ort).ok_or("keine Liste")?;
            for (pos, id) in &inserts {
                // line index of the pos-th `sym` line (or after the last one)
                let sym_lines: Vec<usize> = bx.lines.iter().enumerate().filter(|(_, l)| l.key() == b"sym").map(|(i, _)| i).collect();
                let at = sym_lines.get(*pos).copied().unwrap_or_else(|| sym_lines.last().map(|i| i + 1).unwrap_or(bx.lines.len()));
                bx.lines.insert(at, Line::new(format!("sym {id}")));
            }
            let n = bx.lines.iter().filter(|l| l.key() == b"sym").count();
            bx.set("cnt", &n.to_string());
            p.mark_modified();
        }
        let doc = self.doc_mut(page).ok_or("Blatt nicht geladen")?;
        let o = &mut doc.objects[wi];
        for r in &rails {
            o.rec.lines[r.first_line] = Line::new(format!("first {}", r.first));
            o.rec.lines[r.count_line] = Line::new(format!("count {}", r.count));
        }
        let _ = ids_in_order;
        Ok(out)
    }
}
