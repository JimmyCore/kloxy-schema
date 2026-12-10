//! Contact mirror and the assignment of contacts to coils.

use super::slots::*;
use crate::devices::placement_id;
use crate::model::KindCode;
use crate::project::{rec_index, SYM_ORDER};
use crate::raw::Line;
use crate::session::Session;
use kxmodel::placing;
use std::collections::HashMap;

impl Session {
    /// Renumbers `que` of all sQue objects to their global slot position.
    pub fn renumber_que(&mut self) -> std::io::Result<usize> {
        let Some(p) = self.project() else { return Ok(0) };
        let mut numbers: HashMap<i64, Vec<(i64, String)>> = HashMap::new();
        let mut n = 0;
        for s in p.symbols() {
            for (k, _) in que_slots(s) {
                n += 1;
                numbers.entry(rec_index(s)).or_default().push((n, k));
            }
        }
        let nums: Vec<i64> = self.page_list().iter().map(|x| x.0).collect();
        let mut changed = 0;
        for pn in nums {
            self.ensure_loaded(pn)?;
            let doc = &self.pages[&pn].doc;
            let mut upd: Vec<(usize, i64)> = Vec::new();
            for (s, e) in doc.groups() {
                let Some(id) = doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("sym")).filter(|x| *x > 0) else { continue };
                let Some(list) = numbers.get(&id) else { continue };
                let ques: Vec<usize> = (s..=e).filter(|i| doc.objects[*i].raw_kind() == "sQue").collect();
                for (i, (q, _)) in ques.into_iter().zip(list.iter()) {
                    if doc.objects[i].raw_int("que") != Some(*q) {
                        upd.push((i, *q));
                    }
                }
            }
            if !upd.is_empty() {
                let doc = self.doc_mut(pn).unwrap();
                for (i, q) in upd {
                    doc.objects[i].rec.set_ordered("que", &q.to_string(), &["kind", "que", "rect"]);
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Contact mirror texts of coils: "/<lage of assigned contact>".
    pub fn refresh_contact_mirror(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|x| x.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let devices = self.devices();
        let mut wanted: Vec<(i64, Vec<(kxmodel::ElementId, String)>)> = Vec::new();
        for pn in nums {
            let Some(facts) = self.page_facts(pn) else { continue };
            let mut upd: Vec<(kxmodel::ElementId, String)> = Vec::new();
            for g in &facts.groups {
                let Some(id) = g.sym else { continue };
                for ((i, text), want) in g.que.iter().zip(placing::mirror_texts(&devices, id)) {
                    if *text != want {
                        upd.push((*i, want));
                    }
                }
            }
            if !upd.is_empty() {
                wanted.push((pn, upd));
            }
        }
        let mut changed = 0;
        for (pn, upd) in wanted {
            let doc = self.doc_mut(pn).unwrap();
            let enc = doc.enc;
            for (i, t) in upd {
                let Some(k) = doc.slot_of(i.as_u32()) else { continue };
                doc.objects[k].set_text(&t, enc);
                changed += 1;
            }
        }
        Ok(changed)
    }

    /// Assigns the contact `sym` (an `L…Kon` symbol) to a free matching slot
    /// of the coil with the same tag. Terminal numbers are taken from the
    /// coil's library symbol when `self.symbol_lookup` finds it.
    /// Returns the coil Sym id.
    pub(crate) fn assign_contact(&mut self, sym: i64) -> Option<i64> {
        self.assign_contact_pick(sym, None)
    }

    /// Like [`Session::assign_contact`], into slot `slot` (index among the coil's `que` blocks) of the coil with the same
    /// tag: a PLC channel goes to the row of its channel, not to the first free one. The contact leaves its old slot first.
    pub fn assign_contact_at(&mut self, sym: kxmodel::PlacementId, slot: usize) -> Option<kxmodel::PlacementId> {
        let sym = sym.as_i64();
        self.unassign_contact(sym);
        self.assign_contact_pick(sym, Some(slot)).map(placement_id)
    }

    /// Links slot `slot` of `coil` to `target` (or frees it) without the tag rule: a PLC station lists the overviews of
    /// its cards (slot type [`CARD_SLOT`]). Returns whether something changed.
    pub fn set_que_link(&mut self, coil: kxmodel::PlacementId, slot: usize, target: Option<kxmodel::PlacementId>) -> bool {
        let (coil, target) = (coil.as_i64(), target.map(|t| t.as_i64()));
        let Some(p) = self.project_mut() else { return false };
        let Some(mut r) = p.sym(coil).cloned() else { return false };
        if que_slots(&r).get(slot).map(|(_, a)| *a) == Some(target) || que_slots(&r).len() <= slot {
            return false;
        }
        let mut lines = Vec::new();
        let (mut i, mut in_que) = (0usize, false);
        for l in r.lines.drain(..) {
            match l.key() {
                b"que" => in_que = true,
                b"sym" if in_que && i == slot => continue,
                b"end" if in_que => {
                    if i == slot {
                        if let Some(t) = target {
                            lines.push(Line::new(format!("sym {t}")));
                        }
                    }
                    in_que = false;
                    i += 1;
                }
                _ => {}
            }
            lines.push(l);
        }
        r.lines = lines;
        p.put_sym(r);
        let _ = self.refresh_contact_mirror();
        true
    }

    fn assign_contact_pick(&mut self, sym: i64, pick: Option<usize>) -> Option<i64> {
        let p = self.project()?;
        let c = p.sym(sym)?.clone();
        let code = KindCode::parse(&c.get_str("kind")?);
        let ctype = placing::contact_type(&code.family()).filter(|_| matches!(code.role, kxmodel::Role::Linked | kxmodel::Role::LinkedPart))?.to_string();
        let ken = c.get_str("ken")?.trim().parse::<i64>().ok()?;
        // already assigned to a coil with this tag?
        if let Some(m) = master_of(&c).filter(|_| pick.is_none()) {
            if p.sym(m).map(|r| r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(ken)).unwrap_or(false) {
                return Some(m);
            }
        }
        let (coil_id, taken) = placing::coil_for(&self.devices(), placement_id(sym), crate::devices::device_id(ken), &ctype, pick)?;
        let coil_id = coil_id.as_i64();
        let coil = p.sym(coil_id)?;
        let coil_sign = coil.get_str("sign").unwrap_or_default();
        let coil_lage = coil.get_str("lage").unwrap_or_default();
        // pins from the library symbol of the coil
        let pins: Vec<String> = self
            .symbol_lookup
            .as_ref()
            .and_then(|f| f(coil_sign.trim()))
            .map(|ls| {
                let lib = library_slots(&ls);
                taken.iter().flat_map(|i| lib.get(*i).map(|(_, p)| p.clone()).unwrap_or_default()).collect()
            })
            .unwrap_or_default();
        // write coil que blocks
        let p = self.project_mut()?;
        let mut coil_rec = p.sym(coil_id)?.clone();
        let mut slot = 0usize;
        let mut lines = Vec::new();
        let mut in_que = false;
        for l in coil_rec.lines.drain(..) {
            match l.key() {
                b"que" => {
                    in_que = true;
                    lines.push(l);
                    continue;
                }
                b"end" if in_que => {
                    if taken.contains(&slot) {
                        lines.push(Line::new(format!("sym {sym}")));
                    }
                    in_que = false;
                    slot += 1;
                    lines.push(l);
                    continue;
                }
                b"sym" if in_que && taken.contains(&slot) => continue,
                _ => lines.push(l),
            }
        }
        coil_rec.lines = lines;
        p.put_sym(coil_rec);
        // contact: master link + pins
        let mut cr = p.sym(sym)?.clone();
        cr.remap_refs(&["sym"], &|_| None);
        cr.set_ordered("sym", &coil_id.to_string(), SYM_ORDER);
        if !pins.is_empty() {
            let mut i = 0;
            for l in cr.lines.iter_mut() {
                if l.key() == b"ans" {
                    if let Some(pn) = pins.get(i) {
                        *l = Line::new(format!("ans {pn}"));
                    }
                    i += 1;
                }
            }
        }
        p.put_sym(cr);
        // page objects of the contact: Symb ref, sAns pins, sLge
        let cpge = c.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok());
        let cpage = p.pages.iter().find(|x| Some(x.index) == cpge).map(|x| x.num);
        if let Some(pn) = cpage {
            if self.ensure_loaded(pn).is_ok() {
                let doc = self.doc_mut(pn)?;
                let enc = doc.enc;
                let mut ai = 0;
                for o in doc.objects.iter_mut().filter(|o| o.raw_int("sym") == Some(sym)) {
                    match o.raw_kind().as_str() {
                        "Symb" => o.rec.set_ordered("ref", &coil_id.to_string(), &["pt", "kind", "rect", "sym", "ref", "ext", "typ"]),
                        "sAns" => {
                            if let Some(pn) = pins.get(ai) {
                                o.set_text(pn, enc);
                                crate::session::fit_rect(o, pn);
                            }
                            ai += 1;
                        }
                        "sLge" => {
                            let t = format!("/{}", coil_lage.trim());
                            o.set_text(&t, enc);
                        }
                        _ => {}
                    }
                }
            }
        }
        let _ = self.refresh_contact_mirror();
        Some(coil_id)
    }

    /// Removes a contact from its coil (slot becomes free).
    pub(crate) fn unassign_contact(&mut self, sym: i64) {
        let Some(p) = self.project_mut() else { return };
        let Some(m) = p.sym(sym).and_then(master_of) else { return };
        if let Some(mut coil) = p.sym(m).cloned() {
            if !que_slots(&coil).is_empty() {
                // drop `sym <contact>` lines inside que blocks
                let mut in_que = false;
                coil.lines.retain(|l| {
                    match l.key() {
                        b"que" => in_que = true,
                        b"end" => in_que = false,
                        b"sym" if in_que => return l.value_str().trim().parse::<i64>().ok() != Some(sym),
                        _ => {}
                    }
                    true
                });
                p.put_sym(coil);
                if let Some(mut c) = p.sym(sym).cloned() {
                    c.remap_refs(&["sym"], &|v| (v != m).then_some(v));
                    p.put_sym(c);
                }
            }
        }
        let _ = self.refresh_contact_mirror();
    }
}
