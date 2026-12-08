//! Loop 4: contact mirror (Kontaktspiegel) and coil ↔ contact links.
//!
//! Format (verified on all 76 slots of the sample project):
//! * The coil's `Sym` holds one block per contact slot:
//!   `que <TYPE>_<n>` [`sym <contact Sym>`] `end`  (no `sym` = free slot).
//!   Main contacts use `L1_0`/`L2_0`/`L3_0`, all three pointing to the
//!   same 3-pole contact.
//! * On the coil's page every slot is an `sQue` object (`kind <TYPE>_<n>`,
//!   `que N`, text "/<contact lage>"). `N` is the position of the slot
//!   among all `que` blocks of SYMBOLS (global, 1..n).
//! * The contact's `Sym` has `sym <coil>`, its `Symb` has `ref <coil>`, its
//!   `sLge` shows "/<coil lage>".
//! * In library symbols the slot is `sQue kind <TYPE>_0` followed by `qPin`
//!   objects with the terminal numbers for that slot. On pages the pins are
//!   part of the drawing stream; `_0` slots (except L1..L3) are numbered.

use super::Session;
use crate::library::SymbolFile;
use crate::project::{rec_index, SYM_ORDER};
use crate::raw::{Line, Record};
use std::collections::HashMap;

/// Slot list of a coil Sym: (slot kind, assigned contact).
pub fn que_slots(r: &Record) -> Vec<(String, Option<i64>)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Option<i64>)> = None;
    for l in &r.lines {
        match l.key() {
            b"que" => cur = Some((l.value_str().trim().to_string(), None)),
            b"sym" if cur.is_some() => {
                if let Some(c) = cur.as_mut() {
                    c.1 = l.value_str().trim().parse().ok();
                }
            }
            b"end" => {
                if let Some(c) = cur.take() {
                    out.push(c);
                }
            }
            _ => {}
        }
    }
    out
}

/// Master link of a Sym (the `sym` line outside `que` blocks).
pub fn master_of(r: &Record) -> Option<i64> {
    let mut in_que = false;
    for l in &r.lines {
        match l.key() {
            b"que" => in_que = true,
            b"end" => in_que = false,
            b"sym" if !in_que => return l.value_str().trim().parse().ok(),
            _ => {}
        }
    }
    None
}

/// Contact type of a contact kind (`LKon_NO` -> "NO", `LKon_3L` -> "3L").
fn contact_type(kind: &str) -> Option<&str> {
    kind.strip_prefix("LKon_").or_else(|| kind.strip_prefix("lKon_"))
}

/// Slot type of a PLC station symbol: one slot per card position, linked to the card overview.
pub const CARD_SLOT: &str = "SK";

pub fn slot_type(slot: &str) -> &str {
    slot.split('_').next().unwrap_or(slot)
}

/// Contact slots and their terminal numbers from a library coil symbol.
pub fn library_slots(sym: &SymbolFile) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for r in &sym.objects {
        match r.head_value().as_str() {
            "sQue" => out.push((r.get_str("kind").unwrap_or_default().trim().to_string(), Vec::new())),
            "qPin" => {
                if let (Some(last), Some(t)) = (out.last_mut(), r.get("text").and_then(|l| l.payload.as_ref())) {
                    last.1.push(crate::text::decode(t));
                }
            }
            _ => {}
        }
    }
    out
}

/// Page slot kinds for library slots: `_0` gets the running number
/// (main contacts L1..L3 keep `_0`).
pub fn numbered_slots(lib: &[(String, Vec<String>)]) -> Vec<String> {
    let mut n = 0;
    lib.iter()
        .map(|(k, _)| {
            let t = slot_type(k);
            let suffix = k.rsplit('_').next().unwrap_or("0");
            if matches!(t, "L1" | "L2" | "L3") {
                k.clone()
            } else {
                n += 1;
                if suffix == "0" {
                    format!("{t}_{n}")
                } else {
                    k.clone()
                }
            }
        })
        .collect()
}

/// Page `Ext` record of a library symbol: drawing stream plus the slot
/// terminal numbers (`qPin`) as texts, as EWF stores coils on pages.
pub fn ext_with_pins(sym: &SymbolFile) -> Record {
    let mut r = sym.ext_record();
    let mut st = crate::style::Style::initial();
    let mut first = true;
    for o in &sym.objects {
        let k = o.head_value();
        crate::style::apply(o, &k, &mut st);
        if k != "qPin" {
            continue;
        }
        let (Some(rect), Some(t)) = (o.get("rect"), o.get("text")) else { continue };
        if first {
            r.lines.push(Line::new(format!("tfont {}", st.get(crate::style::Attr::Tfont).unwrap_or("Helvetica"))));
            first = false;
        }
        r.lines.push(Line::new(format!("tsize {}", crate::num::fmt_num(st.tsize()))));
        r.lines.push(Line::new(format!("tjust {}", st.tjust())));
        r.lines.push(rect.clone());
        r.lines.push(Line { text: format!("Text {}", t.payload.as_ref().map(|p| p.len()).unwrap_or(0)).into_bytes(), payload: t.payload.clone() });
    }
    r
}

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
        let p = self.project().unwrap();
        let slots: HashMap<i64, Vec<(String, Option<i64>)>> = p.symbols().map(|s| (rec_index(s), que_slots(s))).filter(|(_, v)| !v.is_empty()).collect();
        let lage: HashMap<i64, String> = p.symbols().filter_map(|s| Some((rec_index(s), s.get_str("lage")?.trim().to_string()))).collect();
        // card slots of a PLC station (`SK`): "<card tag> <type>  /<lage>" (the type is the symbol name up to the colon)
        let card = |c: i64| {
            let Some(s) = p.sym(c) else { return String::new() };
            let tag = s.get_str("ken").and_then(|k| k.trim().parse::<i64>().ok()).and_then(|k| p.ken(k)).and_then(|k| k.get_str("txt")).unwrap_or_default();
            let name = s.get_str("name").unwrap_or_default();
            let typ = name.split(':').next().unwrap_or("").trim().to_string();
            format!("-{} {typ}", tag.trim())
        };
        let mut wanted: Vec<(i64, Vec<(kxmodel::ElementId, String)>)> = Vec::new();
        for pn in nums {
            let Some(facts) = self.page_facts(pn) else { continue };
            let mut upd: Vec<(kxmodel::ElementId, String)> = Vec::new();
            for g in &facts.groups {
                let Some(list) = g.sym.and_then(|id| slots.get(&id.as_i64())) else { continue };
                for ((i, text), (k, c)) in g.que.iter().zip(list.iter()) {
                    let at = c.and_then(|c| lage.get(&c)).map(|l| format!("/{l}"));
                    let want = match (at, slot_type(k) == CARD_SLOT) {
                        (Some(l), true) => format!("{}  {l}", c.map(card).unwrap_or_default()),
                        (Some(l), false) => l,
                        (None, _) => String::new(),
                    };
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
        self.assign_contact_pick(sym, Some(slot)).map(crate::devices::placement_id)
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
        let kind = c.get_str("kind")?;
        let ctype = contact_type(kind.trim())?.to_string();
        let ken = c.get_str("ken")?.trim().parse::<i64>().ok()?;
        // already assigned to a coil with this tag?
        if let Some(m) = master_of(&c).filter(|_| pick.is_none()) {
            if p.sym(m).map(|r| r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(ken)).unwrap_or(false) {
                return Some(m);
            }
        }
        let wanted: Vec<&str> = if ctype == "3L" { vec!["L1", "L2", "L3"] } else { vec![ctype.as_str()] };
        // coil: same tag, has free slots of the wanted type(s)
        let coil = p.symbols().find(|r| {
            r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(ken)
                && rec_index(r) != sym
                && match pick {
                    Some(i) => wanted.len() == 1 && que_slots(r).get(i).is_some_and(|(k, a)| slot_type(k) == wanted[0] && a.is_none()),
                    None => wanted.iter().all(|w| que_slots(r).iter().any(|(k, a)| slot_type(k) == *w && a.is_none())),
                }
        })?;
        let coil_id = rec_index(coil);
        let coil_sign = coil.get_str("sign").unwrap_or_default();
        let coil_lage = coil.get_str("lage").unwrap_or_default();
        let coil_pge = coil.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok());
        // which slots (index in que list)
        let slots = que_slots(coil);
        let mut taken = Vec::new();
        if let Some(i) = pick {
            taken.push(i);
        }
        for w in wanted.iter().filter(|_| pick.is_none()) {
            let i = slots.iter().enumerate().position(|(i, (k, a))| slot_type(k) == *w && a.is_none() && !taken.contains(&i))?;
            taken.push(i);
        }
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
        let _ = coil_pge;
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
                                super::fit_rect(o, pn);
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

    /// Unterbrechungsstellen des Potentials `ans` im ganzen Projekt: (Blatt, nach rechts `>`), nach Blatt geordnet. Aus
    /// der Projektdatei, ohne Blätter zu laden.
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
