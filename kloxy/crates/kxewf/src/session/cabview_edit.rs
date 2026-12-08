//! Editing the cabinet view: which device stands where on the rails.
//!
//! The order of the devices on the rails is the order of the cabinet list
//! (`CABINET` box); a rail shows the part `first … first+count-1` of it.
//! Moving a device therefore reorders that list and renews the ranges.
//! A device moves together with its sub devices (e.g. the neutral
//! disconnector next to a circuit breaker).

use super::cabview_update::{cab_item, read_rails, takes_room};
use super::xref::master_of;
use super::Session;
use crate::raw::Line;

/// A device (with its sub devices) on a rail.
#[derive(Clone, Debug, PartialEq)]
pub struct CabGroup {
    /// Sym of the main device
    pub sym: kxmodel::PlacementId,
    pub tag: String,
    pub typ: String,
    /// width of the device and its sub devices in mm
    pub width_mm: f64,
}

/// A rail of the cabinet view.
#[derive(Clone, Debug, PartialEq)]
pub struct CabRail {
    pub length_mm: f64,
    pub groups: Vec<CabGroup>,
}

impl CabRail {
    pub fn used_mm(&self) -> f64 {
        self.groups.iter().map(|g| g.width_mm).sum()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CabMove {
    Left,
    Right,
    /// to the end of rail n (0-based)
    ToRail(usize),
    /// to rail n (0-based), as the `i`-th device there (0 = leftmost; the moved
    /// device itself is not counted)
    ToRailAt(usize, usize),
}

struct State {
    page: i64,
    wi: usize,
    scale: f64,
    /// list entries, `None` = break
    entries: Vec<Option<i64>>,
}

/// Zustand, Bereiche (von, bis) je Schiene und Schienenbreiten.
type CabSlices = (State, Vec<(usize, usize)>, Vec<f64>);

impl Session {
    /// Positions of the devices and rails of the cabinet views of a page.
    pub fn cabinet_geometry(&self, page: i64) -> Vec<crate::cabview::CabGeometry> {
        let (Some(p), Some(doc)) = (self.project(), self.doc(page)) else { return vec![] };
        if !doc.objects.iter().any(|o| o.raw_kind() == "Work") {
            return vec![];
        }
        let lookup = |id: &str| self.symbol_lookup.as_ref().and_then(|f| f(id));
        let lists = crate::lists::ProjectLists::new(p, &[]).with_symbols(&lookup);
        doc.objects.iter().filter(|o| o.raw_kind() == "Work").filter_map(|o| crate::cabview::work_layout(o, &lists)).map(|l| l.1).collect()
    }

    fn cab_state(&mut self, ort: &str) -> Result<State, String> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut found = None;
        for n in nums {
            if self.ensure_loaded(n).is_err() {
                continue;
            }
            if let Some(i) = self.doc(n).and_then(|d| d.objects.iter().position(|o| o.raw_kind() == "Work" && o.raw_get("ort").map(|v| v.trim() == ort).unwrap_or(false))) {
                found = Some((n, i));
                break;
            }
        }
        let (page, wi) = found.ok_or_else(|| format!("Kein Schaltschrank-Blatt für +{ort} gefunden."))?;
        let scale = self.doc(page).and_then(|d| d.objects[wi].raw_nums("scale")).and_then(|v| v.first().copied()).filter(|s| *s > 0.0).unwrap_or(0.8);
        let p = self.project().ok_or("Das gibt es nur in Projekten.")?;
        let sec = p.main.section("CABINET").ok_or("Das Projekt hat keine Schaltschrank-Liste.")?;
        let bx = sec.records().find(|r| r.head_value().trim() == ort).ok_or_else(|| format!("Keine Schaltschrank-Liste für +{ort}."))?;
        let entries = bx.lines.iter().filter(|l| l.key() == b"sym").map(|l| l.value_str().trim().parse::<i64>().ok()).collect();
        Ok(State { page, wi, scale, entries })
    }

    /// Main device of an entry (itself, or the device a sub device belongs to).
    fn cab_master(&self, id: i64) -> i64 {
        self.project().and_then(|p| p.sym(id)).and_then(master_of).unwrap_or(id)
    }

    /// Slices of the list per rail; the ranges must follow each other.
    fn cab_slices(&mut self, ort: &str) -> Result<CabSlices, String> {
        let st = self.cab_state(ort)?;
        let rails = read_rails(&self.doc(st.page).ok_or("Blatt nicht geladen")?.objects[st.wi], st.scale);
        if rails.is_empty() {
            return Err("Die Schaltschrank-Ansicht hat keine Hutschiene.".into());
        }
        let mut next = 1;
        let mut out = Vec::new();
        for r in &rails {
            if r.first != next {
                return Err("Die Schienenbereiche der Ansicht sind nicht lückenlos. Bitte die Ansicht neu aufbauen.".into());
            }
            let start = r.first - 1;
            let end = (start + r.count).min(st.entries.len());
            out.push((start.min(end), end));
            next = r.first + r.count;
        }
        Ok((st, out, rails.iter().map(|r| r.length_mm).collect()))
    }

    /// Devices on the rails, left to right.
    pub fn cabinet_layout(&mut self, ort: &str) -> Result<Vec<CabRail>, String> {
        let (st, slices, lens) = self.cab_slices(ort)?;
        let mut out = Vec::new();
        for ((a, b), len) in slices.into_iter().zip(lens) {
            let mut groups: Vec<CabGroup> = Vec::new();
            for e in st.entries[a..b].iter().flatten() {
                let Some(it) = self.project().and_then(|p| cab_item(p, *e)).filter(takes_room) else { continue };
                let m = self.cab_master(*e);
                match groups.iter_mut().find(|g| g.sym.as_i64() == m) {
                    Some(g) => g.width_mm += it.w,
                    None => {
                        let (tag, typ) =
                            if m == *e { (it.tag.clone(), it.typ.clone()) } else { self.project().and_then(|p| cab_item(p, m)).map(|x| (x.tag, x.typ)).unwrap_or((it.tag.clone(), it.typ.clone())) };
                        groups.push(CabGroup { sym: crate::devices::placement_id(m), tag, typ, width_mm: it.w });
                    }
                }
            }
            out.push(CabRail { length_mm: len, groups });
        }
        Ok(out)
    }

    /// Moves a device (with its sub devices) on its rail or to another rail.
    pub fn move_cabinet_device(&mut self, ort: &str, sym: kxmodel::PlacementId, mv: CabMove) -> Result<(), String> {
        let sym = sym.as_i64();
        let (st, slices, _) = self.cab_slices(ort)?;
        let m = self.cab_master(sym);
        let mut parts: Vec<Vec<Option<i64>>> = slices.iter().map(|(a, b)| st.entries[*a..*b].to_vec()).collect();
        let tail: Vec<Option<i64>> = st.entries[slices.last().map(|s| s.1).unwrap_or(0)..].to_vec();
        let is_mine = |this: &Session, e: &Option<i64>| e.map(|id| this.cab_master(id) == m).unwrap_or(false);
        let ri = parts.iter().position(|part| part.iter().any(|e| is_mine(self, e))).ok_or("Das Gerät steht auf keiner Schiene.")?;
        match mv {
            CabMove::Left | CabMove::Right => {
                // only the devices that take room change places; everything else keeps its slot
                let part = &parts[ri];
                let slots: Vec<usize> = part.iter().enumerate().filter(|(_, e)| e.and_then(|id| self.project().and_then(|p| cab_item(p, id))).filter(takes_room).is_some()).map(|(i, _)| i).collect();
                let mut groups: Vec<(i64, Vec<Option<i64>>)> = Vec::new();
                for i in &slots {
                    let id = part[*i].unwrap();
                    let gm = self.cab_master(id);
                    match groups.iter_mut().find(|g| g.0 == gm) {
                        Some(g) => g.1.push(Some(id)),
                        None => groups.push((gm, vec![Some(id)])),
                    }
                }
                let gi = groups.iter().position(|g| g.0 == m).ok_or("Das Gerät hat keine Maße und steht nicht in der Ansicht.")?;
                let other = match mv {
                    CabMove::Left if gi > 0 => gi - 1,
                    CabMove::Right if gi + 1 < groups.len() => gi + 1,
                    CabMove::Left => return Err("Das Gerät steht schon ganz links.".into()),
                    _ => return Err("Das Gerät steht schon ganz rechts.".into()),
                };
                groups.swap(gi, other);
                let flat: Vec<Option<i64>> = groups.into_iter().flat_map(|g| g.1).collect();
                for (slot, e) in slots.iter().zip(flat) {
                    parts[ri][*slot] = e;
                }
            }
            CabMove::ToRail(_) | CabMove::ToRailAt(_, _) => {
                let (t, at) = match mv {
                    CabMove::ToRail(t) => (t, usize::MAX),
                    CabMove::ToRailAt(t, i) => (t, i),
                    _ => unreachable!(),
                };
                if t >= parts.len() {
                    return Err("Diese Schiene gibt es nicht.".into());
                }
                if t == ri && at == usize::MAX {
                    return Ok(());
                }
                let moved: Vec<Option<i64>> = parts[ri].iter().filter(|e| is_mine(self, e)).cloned().collect();
                parts[ri].retain(|e| !is_mine(self, e));
                // position: before the `at`-th device (group) of the target rail, else at the end (before a trailing break)
                let mut seen: Vec<i64> = Vec::new();
                let mut pos = None;
                for (i, e) in parts[t].iter().enumerate() {
                    let Some(id) = e else { continue };
                    if self.project().and_then(|p| cab_item(p, *id)).filter(takes_room).is_none() {
                        continue;
                    }
                    let gm = self.cab_master(*id);
                    if !seen.contains(&gm) {
                        if seen.len() == at {
                            pos = Some(i);
                            break;
                        }
                        seen.push(gm);
                    }
                }
                let mut pos = pos.unwrap_or_else(|| {
                    let n = parts[t].len();
                    if n > 0 && parts[t][n - 1].is_none() {
                        n - 1
                    } else {
                        n
                    }
                });
                pos = pos.min(parts[t].len());
                for (k, e) in moved.into_iter().enumerate() {
                    parts[t].insert(pos + k, e);
                }
            }
        }
        // write back: list in the new order, ranges follow
        let mut entries: Vec<Option<i64>> = parts.iter().flatten().cloned().collect();
        entries.extend(tail);
        let counts: Vec<usize> = parts.iter().map(|p| p.len()).collect();
        {
            let p = self.project_mut().ok_or("kein Projekt")?;
            let bx = p.main_mut().section_mut("CABINET").and_then(|s| s.records_mut().find(|r| r.head_value().trim() == ort)).ok_or("keine Liste")?;
            let at = bx.lines.iter().position(|l| l.key() == b"sym").unwrap_or(bx.lines.len());
            bx.lines.retain(|l| l.key() != b"sym");
            for (k, e) in entries.iter().enumerate() {
                let line = match e {
                    Some(id) => format!("sym {id}"),
                    None => "sym break".to_string(),
                };
                bx.lines.insert((at + k).min(bx.lines.len()), Line::new(line));
            }
            p.mark_modified();
        }
        let rails = read_rails(&self.doc(st.page).ok_or("Blatt nicht geladen")?.objects[st.wi], st.scale);
        let doc = self.doc_mut(st.page).ok_or("Blatt nicht geladen")?;
        let o = &mut doc.objects[st.wi];
        let mut first = 1;
        for (r, c) in rails.iter().zip(counts) {
            o.rec.lines[r.first_line] = Line::new(format!("first {first}"));
            o.rec.lines[r.count_line] = Line::new(format!("count {c}"));
            first += c;
        }
        Ok(())
    }
}
