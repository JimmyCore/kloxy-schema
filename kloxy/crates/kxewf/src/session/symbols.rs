//! Placing library symbols: placement, main device, terminal numbers and device tags.

use super::*;

impl Session {
    // ------------------------------------------------------------ symbols

    /// The device tag a new `sym` gets on page `num` (a main device the next free number of its letter, a contact the tag of the last
    /// device of that letter): what [`Session::place_symbol`] writes, without changing anything (preview of placing).
    pub fn default_tag(&self, num: i64, sym: &SymbolFile) -> Option<String> {
        let kind = sym.kind();
        if !sym.is_device() {
            return None;
        }
        if kind.starts_with('M') {
            self.tag_letters(sym).map(|l| self.tag_text(&format!("{}{}", l, self.next_tag_number(num, &l))))
        } else {
            self.last_tag_for_letter(num, kind_letter(&kind))
        }
    }

    /// Places a library symbol with insertion point `at` and returns the ids of the new objects (in drawing order).
    /// `bmk` overrides the automatic device tag.
    pub fn place_symbol(&mut self, num: i64, sym: &SymbolFile, at: [f64; 2], bmk: Option<&str>) -> Option<Vec<kxmodel::ElementId>> {
        let r = self.place_symbol_range(num, sym, at, bmk)?;
        Some(self.ids_in(num, r))
    }

    /// Ids of the objects in slot range `r` of page `num` (just placed or pasted).
    pub(crate) fn ids_in(&self, num: i64, r: std::ops::Range<usize>) -> Vec<kxmodel::ElementId> {
        self.doc(num).map(|d| d.ids_at(&r.collect::<Vec<_>>())).unwrap_or_default()
    }

    /// Like [`Session::place_symbol`], with the slot range of the new objects (only inside the format).
    pub(crate) fn place_symbol_range(&mut self, num: i64, sym: &SymbolFile, at: [f64; 2], bmk: Option<&str>) -> Option<std::ops::Range<usize>> {
        self.ensure_loaded(num).ok()?;
        let is_project = self.project().is_some();
        let kind = sym.kind();
        let device = sym.is_device();
        let light = !is_project && self.doc(num)?.objects.iter().all(|o| o.raw_kind() != "Symb");

        // tag
        let tag = match bmk {
            Some(b) => Some(b.to_string()),
            None => self.default_tag(num, sym),
        };

        // Sym id + Ken (projects only)
        let sym_id = if is_project && device { self.project().unwrap().next_sym_index() } else { 0 };
        // terminals: next number on the same terminal strip
        let term_no = if kind.ends_with("Kle_X") { Some(self.next_terminal_number(num, tag.as_deref(), &kind, at)) } else { None };

        let doc = self.doc_mut(num)?;
        let ext_n = doc.intern_ext(xref::ext_with_pins(sym));
        let start = doc.objects.len();
        let enc = doc.enc;

        if light || !device {
            // plain graphic (EWF Light style)
            let f = sym.frame();
            let mut o = Obj::new("Pict", Style::initial());
            o.rec.lines.push(Line::new(key_nums("pt", &at)));
            o.rec.lines.push(Line::new(key_nums("rect", &[at[0] + f[0], at[1] + f[1], f[2], f[3]])));
            o.rec.lines.push(Line::new("type stm"));
            o.rec.lines.push(Line::new(format!("ext {ext_n}")));
            doc.objects.push(o);
            if light && device {
                // symbol texts as plain texts
                let mut st = Style::initial();
                for r in &sym.objects {
                    let k = r.head_value();
                    style::apply(r, &k, &mut st);
                    if k == "sKen" || k == "sAns" {
                        let txt = if k == "sKen" { tag.clone() } else { r.get("text").and_then(|l| l.payload.clone()).map(|p| crate::text::decode(&p)) };
                        if let (Some(t), Some(rect)) = (txt, r.get("rect").map(|l| parse_nums(l.value()))) {
                            let mut o = Obj::new("Text", st.clone());
                            o.rec.lines.push(Line::new(key_nums("rect", &rect)));
                            o.set_text(&t, enc);
                            fit_rect(&mut o, &t);
                            o.translate(at[0], at[1]);
                            doc.objects.push(o);
                        }
                    }
                }
            }
            return Some(start..doc.objects.len());
        }

        // device group
        let term_text = term_no.filter(|_| kind.ends_with("Kle_X")).map(|n| n.to_string());
        let group = device_group(sym, sym_id, ext_n, at, enc, &|k, _| match k {
            "sKen" => tag.clone(),
            "sAns" => term_text.clone(),
            _ => None,
        });
        let ans: Vec<String> = group.iter().filter(|o| o.raw_kind() == "sAns").map(|o| o.text().unwrap_or_default()).collect();
        doc.objects.extend(group);
        let slot_kinds = xref::numbered_slots(&xref::library_slots(sym));
        let end = doc.objects.len();
        if self.auto_break {
            self.break_wires(num, &(start..end).collect::<Vec<_>>());
        }

        // main.ewm registration
        if is_project {
            let lage = Project::lage(&self.pages[&num].doc, num, at[0]);
            let ph = Project::paper_height(&self.pages[&num].doc);
            let (pge, anl, ort) = self.pge_of(num).unwrap_or((0, String::new(), String::new()));
            let master = if kind.starts_with('m') { self.find_master(num, &kind, at) } else { None };
            let p = self.project_mut().unwrap();
            let ken = match (&master, &tag) {
                (Some((_, k)), _) => Some(*k),
                (None, Some(t)) => Some(p.intern_ken(t.trim_start_matches(['-', '=', '+']), &kind, &anl, &ort)),
                _ => None,
            };
            let mut r = Record::new(format!("Sym {sym_id}"));
            r.lines.push(Line::new(format!("sign {}", sym.id())));
            r.lines.push(Line::new(format!("kind {kind}")));
            r.lines.push(Line::new(format!("lage {lage}")));
            r.lines.push(Line::new(format!("pt {}", fmt_nums(&[at[0], ph - at[1]]))));
            r.lines.push(Line::new(format!("pge {pge}")));
            if let Some((m, _)) = master {
                r.lines.push(Line::new(format!("sym {m}")));
            }
            if let Some(k) = ken {
                r.lines.push(Line::new(format!("ken {k}")));
            }
            r.lines.push(Line::new(format!("name {}", sym.name())));
            for a in &ans {
                r.lines.push(Line::new(format!("ans {a}")));
            }
            if kind.ends_with("Kle_X") {
                let k = add_klemme(p, sym_id);
                r.lines.push(Line::new(format!("kle {k}")));
            }
            for sk in &slot_kinds {
                r.lines.push(Line::new(format!("que {sk}")));
                r.lines.push(Line::new("end"));
            }
            p.put_sym(r);
            if let Some(k) = ken {
                p.ken_used_delta(k, 1);
            }
            if !slot_kinds.is_empty() {
                let _ = self.renumber_que();
            }
            // a contact with a tag goes to the coil with that tag
            if kind.starts_with('L') && kind.contains("Kon") {
                self.assign_contact(sym_id);
            }
            // a part symbol with the tag of a device is a view of it
            if kind.starts_with('L') && kind.contains("Ger") {
                self.link_to_tag_device(sym_id);
            }
        }
        Some(start..end)
    }

    /// Master device for a sub symbol (`mKle_X` etc.): nearest symbol with
    /// the same letter and upper case kind to the left on the same height.
    pub(super) fn find_master(&self, num: i64, kind: &str, at: [f64; 2]) -> Option<(i64, i64)> {
        let p = self.project()?;
        let (pge, _, _) = self.pge_of(num)?;
        let fam = kind.get(1..)?;
        let ph = Project::paper_height(self.doc(num)?);
        let y_main = ph - at[1];
        let mut best: Option<(f64, i64, i64)> = None;
        for r in p.symbols() {
            let k = r.get_str("kind").unwrap_or_default();
            if r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) != Some(pge) || k.get(1..) != Some(fam) {
                continue;
            }
            let pt = r.get("pt").map(|l| parse_nums(l.value())).unwrap_or_default();
            if pt.len() < 2 || (pt[1] - y_main).abs() > 1.0 || pt[0] >= at[0] {
                continue;
            }
            // master is the upper-case one; for a sub symbol take its master
            let id = rec_index(r);
            let master = if k.starts_with('M') { id } else { r.get_str("sym").and_then(|v| v.trim().parse().ok()).unwrap_or(id) };
            let ken = r.get_str("ken").and_then(|v| v.trim().parse().ok()).unwrap_or(0);
            let d = at[0] - pt[0];
            if best.map(|b| d < b.0).unwrap_or(true) {
                best = Some((d, master, ken));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// Highest numeric terminal name on the strip + 1.
    pub(super) fn next_terminal_number(&self, num: i64, tag: Option<&str>, kind: &str, at: [f64; 2]) -> i64 {
        let mut max = 0;
        if let Some(p) = self.project() {
            let ken = if kind.starts_with('m') {
                self.find_master(num, kind, at).map(|(_, k)| k)
            } else {
                tag.and_then(|t| {
                    let t = t.trim_start_matches(['-', '=', '+']);
                    p.kens().find(|r| r.get_str("txt").as_deref() == Some(t)).map(rec_index)
                })
            };
            if let Some(k) = ken {
                for r in p.symbols() {
                    if r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(k) {
                        for a in r.get_all("ans") {
                            if let Ok(n) = a.value_str().trim().parse::<i64>() {
                                max = max.max(n);
                            }
                        }
                    }
                }
            }
        }
        max + 1
    }

    /// Letters a new device tag starts with: the single letter of the symbol
    /// kind (EWF) or the code of the chosen profile (IEC 81346-2).
    pub(super) fn tag_letters(&self, sym: &SymbolFile) -> Option<String> {
        let kind = sym.kind();
        if self.tag_profile == designation::Profile::Din40719 {
            return kind_letter(&kind).map(|c| c.to_string());
        }
        let power = xref::library_slots(sym).iter().any(|(k, _)| k.starts_with("L1") || k.starts_with("L2") || k.starts_with("L3"));
        let code = designation::code_for(self.tag_profile, &designation::DeviceInfo { kind: kind.clone(), name: sym.name(), power });
        if code.is_empty() {
            kind_letter(&kind).map(|c| c.to_string())
        } else {
            Some(code)
        }
    }

    pub(super) fn next_tag_number(&self, num: i64, letter: &str) -> i64 {
        let mut max = 0;
        match self.project() {
            Some(p) => {
                for r in p.kens() {
                    let (pre, n) = split_tag(&r.get_str("txt").unwrap_or_default());
                    if pre.ends_with(letter) {
                        max = max.max(n.unwrap_or(0));
                    }
                }
            }
            None => {
                if let Some(d) = self.doc(num) {
                    for o in &d.objects {
                        if o.raw_kind() == "sKen" || o.raw_kind() == "Text" {
                            let (pre, n) = split_tag(&o.text().unwrap_or_default());
                            if pre == letter {
                                max = max.max(n.unwrap_or(0));
                            }
                        }
                    }
                }
            }
        }
        max + 1
    }

    pub(super) fn last_tag_for_letter(&self, num: i64, letter: Option<char>) -> Option<String> {
        let letter = letter?;
        let d = self.doc(num)?;
        d.objects.iter().rev().filter(|o| o.raw_kind() == "sKen").filter_map(|o| o.text()).find(|t| split_tag(t).0.ends_with(letter))
    }

    /// Changes the device tag of a placed symbol (updates Ken assignment).
    /// Assigns the tag typed into an sKen field ("=Anl+Ort-K1", "-K1",
    /// "+Ort"). Returns the text EWF would display for it.
    pub(super) fn retag_symbol(&mut self, num: i64, sym: i64, tag: &str) -> Option<String> {
        let (_, page_anl, page_ort) = self.pge_of(num)?;
        let (anl, ort, txt) = self.parse_tag_input(tag);
        let p = self.project_mut()?;
        let mut r = p.sym(sym).cloned()?;
        let kind = r.get_str("kind").unwrap_or_default();
        let old = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok());
        let new = if txt.is_empty() && ort.is_none() { None } else { Some(p.intern_ken(&txt, &kind, anl.as_deref().unwrap_or(&page_anl), ort.as_deref().unwrap_or(&page_ort))) };
        if old != new {
            match new {
                None => r.remove("ken"),
                Some(k) => r.set_ordered("ken", &k.to_string(), crate::project::SYM_ORDER),
            }
            p.put_sym(r);
            if let Some(o) = old {
                p.ken_used_delta(o, -1);
            }
            if let Some(n) = new {
                p.ken_used_delta(n, 1);
            }
        }
        let p = self.project()?;
        Some(match new {
            Some(k) => self.display_tag(p.ken(k)?, num),
            None => String::new(),
        })
    }
}

/// The objects of a device group for `sym` at `at`: SBeg with its bound, the symbol's objects, SEnd. All belong to the
/// project entry `sym_id` and draw the embedded graphic `ext_n`. `text(kind, n)` gives the text of the n-th object of a
/// text kind (`sKen`, `sAns` …); `None` keeps the library's.
pub(super) fn device_group(sym: &SymbolFile, sym_id: i64, ext_n: i64, at: [f64; 2], enc: crate::text::Encoding, text: &dyn Fn(&str, usize) -> Option<String>) -> Vec<Obj> {
    let mut out = Vec::new();
    let mut sbeg = Obj::new("SBeg", Style::initial());
    sbeg.rec.lines.push(Line::new("bound 0 0 0 0"));
    out.push(sbeg);
    let mut st = Style::initial();
    // contact mirror slots: numbered kinds, `que` set by renumber_que
    let slot_kinds = xref::numbered_slots(&xref::library_slots(sym));
    let mut slot_i = 0usize;
    let mut nth: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for r in &sym.objects {
        let k = r.head_value();
        style::apply(r, &k, &mut st);
        if k == "qPin" {
            continue; // drawn as text of the stream (see ext_with_pins)
        }
        let mut rec = r.clone();
        if k == "sQue" {
            if let Some(sk) = slot_kinds.get(slot_i) {
                rec.set("kind", sk);
            }
            slot_i += 1;
            rec.set_ordered("que", "0", &["kind", "que", "rect"]);
        }
        if k == "Symb" {
            rec.lines.retain(|l| !(l.key() == b"typ" && l.value().starts_with(b"<")));
            let pos = rec.lines.iter().position(|l| l.key() == b"rect").map(|p| p + 1).unwrap_or(rec.lines.len());
            rec.lines.insert(pos, Line::new(format!("sym {sym_id}")));
            rec.lines.insert(pos + 1, Line::new("ref 0"));
            rec.lines.insert(pos + 2, Line::new(format!("ext {ext_n}")));
        } else {
            let pos = rec.lines.iter().position(|l| l.key() == b"rect").unwrap_or(rec.lines.len());
            if !k.starts_with("sQue") {
                rec.lines.insert(pos, Line::new(format!("sym {sym_id}")));
            }
        }
        let mut o = Obj::from_record(rec, st.clone());
        let n = nth.entry(k.clone()).or_default();
        if let Some(t) = text(&k, *n) {
            o.set_text(&t, enc);
            fit_rect(&mut o, &t);
        }
        *n += 1;
        o.translate(at[0], at[1]);
        out.push(o);
    }
    out.push(Obj::new("SEnd", Style::initial()));
    let mut bb = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for o in &out[1..out.len() - 1] {
        if let Some(r) = o.raw_nums("rect").filter(|r| r.len() >= 4) {
            bb = [bb[0].min(r[0].min(r[0] + r[2])), bb[1].min(r[1].min(r[1] + r[3])), bb[2].max(r[0].max(r[0] + r[2])), bb[3].max(r[1].max(r[1] + r[3]))];
        }
    }
    if bb[0] <= bb[2] {
        out[0].raw_set_nums("bound", &[bb[0].floor(), bb[1].floor(), (bb[2] - bb[0]).ceil(), (bb[3] - bb[1]).ceil()]);
    }
    out
}

pub(super) fn add_klemme(p: &mut Project, sym_id: i64) -> i64 {
    let sec = p.main_mut().section_or_insert("KLEMMEN", Some("CONNECT"));
    let n = sec.records().count() as i64 + 1;
    let mut r = Record::new(format!("Kle {n}"));
    r.lines.push(Line::new(format!("kle {sym_id} 0")));
    sec.entries.push(Entry::Record(r));
    sec.set_count(n as usize);
    n
}
