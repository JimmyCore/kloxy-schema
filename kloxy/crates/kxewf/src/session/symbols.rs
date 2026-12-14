//! Placing library symbols: placement, main device, terminal numbers and device tags.

use super::*;
use crate::model::KindCode;
use kxmodel::placing;

impl Session {
    // ------------------------------------------------------------ symbols

    /// The device tag a new `sym` gets on page `num` (a main device the next free number of its letter, a contact the tag of the last
    /// device of that letter): what [`Session::place_symbol`] writes, without changing anything (preview of placing).
    pub fn default_tag(&self, num: i64, sym: &SymbolFile) -> Option<String> {
        if !sym.is_device() {
            return None;
        }
        let kind = sym.kind();
        if kind.starts_with('M') {
            self.tag_letters(sym).map(|l| self.tag_text(&format!("{}{}", l, self.next_tag_number(num, &l))))
        } else {
            placing::last_tag(&*self.model(num)?, kind_letter(&kind)?).map(str::to_string)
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
        let part = kind.starts_with('m');
        let main = if part && is_project { self.model(num).and_then(|m| placing::main_symbol(&m, &self.devices(), &KindCode::parse(&kind).family(), at)) } else { None };
        // terminals: numbered on their strip, which a part symbol finds through its main symbol
        let term_no = kind.ends_with("Kle_X").then(|| {
            let devices = self.devices();
            let strip = if part { main.and_then(|m| m.device) } else { tag.as_deref().and_then(|t| devices.by_tag(t)).map(|d| d.id) };
            match (strip, self.model(num)) {
                (Some(s), Some(m)) => placing::new_terminal_number(&m, &devices, s, at, self.terminal_insert),
                _ => "1".to_string(),
            }
        });

        let doc = self.doc_mut(num)?;
        let ext_n = doc.intern_ext(xref::ext_with_pins(sym));
        let start = doc.objects.len();
        let enc = doc.enc;

        if light || !device {
            // plain graphic (EWF Light style)
            doc.objects.push(graphic_obj(sym, at, ext_n));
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

        let ans = write_group(doc, sym, sym_id, ext_n, at, tag.as_deref(), term_no.as_deref());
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
            let p = self.project_mut().unwrap();
            let ken = match (&main, &tag) {
                (Some(m), _) => m.device.map(|d| d.as_i64()).or(m.cable.map(|c| c.as_i64())),
                (None, Some(t)) => Some(p.intern_ken(t.trim_start_matches(['-', '=', '+']), &kind, &anl, &ort)),
                _ => None,
            };
            let mut r = Record::new(format!("Sym {sym_id}"));
            r.lines.push(Line::new(format!("sign {}", sym.id())));
            r.lines.push(Line::new(format!("kind {kind}")));
            r.lines.push(Line::new(format!("lage {lage}")));
            r.lines.push(Line::new(format!("pt {}", fmt_nums(&[at[0], ph - at[1]]))));
            r.lines.push(Line::new(format!("pge {pge}")));
            if let Some(m) = main {
                r.lines.push(Line::new(format!("sym {}", m.placement.as_i64())));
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

    /// Letters a new device tag starts with, by the profile of the session.
    pub(super) fn tag_letters(&self, sym: &SymbolFile) -> Option<String> {
        tag_letters(self.tag_profile, sym)
    }

    /// The number a new device with `letters` gets on page `num`: counted over the tags of the project, or of a single
    /// sheet with its free texts (a sheet without symbols writes tags as free texts).
    pub(super) fn next_tag_number(&self, num: i64, letters: &str) -> i64 {
        if self.project().is_some() {
            return placing::next_tag_number(self.devices().tagged().map(|t| t.tag()), letters);
        }
        let Some(m) = self.model(num) else { return 1 };
        let tags = m.dev_texts().filter(|t| t.field == kxmodel::Field::Tag).map(|t| t.text.as_str());
        placing::next_tag_number(tags.chain(m.texts.iter().map(|t| t.text.as_str())), letters)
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
        let untagged = txt.is_empty() && ort.is_none();
        let (anl, ort) = (anl.unwrap_or(page_anl), ort.unwrap_or(page_ort));
        // the only view of a device takes its tag record along: the device stays the same, with what hangs on it
        if let Some(o) = old.filter(|o| !txt.is_empty() && renames_alone(p, *o, sym, &txt, &anl, &ort)) {
            let (_, n) = kxmodel::placing::split_tag(&txt);
            if let Some(sec) = p.main_mut().section_mut("KENNZEICHEN") {
                if let Some(k) = sec.records_mut().find(|k| rec_index(k) == o) {
                    k.set("txt", &txt);
                    k.set("num", &n.unwrap_or(1).to_string());
                }
            }
            p.mark_modified();
            let p = self.project()?;
            return Some(self.display_tag(p.ken(o)?, num));
        }
        let new = if untagged { None } else { Some(p.intern_ken(&txt, &kind, &anl, &ort)) };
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

/// Whether giving symbol `sym` the tag `txt` at `anl`/`ort` renames its tag record `ken`: no other symbol uses the
/// record, it stays at its plant and place, and no other record has that tag there.
fn renames_alone(p: &crate::project::Project, ken: i64, sym: i64, txt: &str, anl: &str, ort: &str) -> bool {
    let users = p.symbols().filter(|s| s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) == Some(ken)).map(rec_index).collect::<Vec<_>>();
    let Some(k) = p.ken(ken) else { return false };
    let at = |r: &crate::raw::Record, key: &str| r.get_str(key).map(|v| v.trim().to_string()).unwrap_or_default();
    let taken = p.kens().any(|r| rec_index(r) != ken && at(r, "txt") == txt && at(r, "anl") == anl && at(r, "ort") == ort);
    users == [sym] && at(k, "anl") == anl && at(k, "ort") == ort && !at(k, "txt").is_empty() && !taken
}

/// What `sym` is as far as placing it needs to know, with the letters a new tag starts with by `profile`.
pub fn symbol_kind(profile: designation::Profile, sym: &SymbolFile) -> placing::SymbolKind {
    let kind = sym.kind();
    let code = KindCode::parse(&kind);
    let letters = if code.role == kxmodel::Role::Main { tag_letters(profile, sym) } else { None };
    placing::SymbolKind { device: sym.is_device(), role: code.role, family: code.family(), letter: kind_letter(&kind), letters, numbered: kind.ends_with("Kle_X") }
}

/// Letters a new device tag starts with: the single letter of the symbol kind (DIN 40719) or the code of the profile
/// (IEC 81346-2).
fn tag_letters(profile: designation::Profile, sym: &SymbolFile) -> Option<String> {
    let kind = sym.kind();
    if profile == designation::Profile::Din40719 {
        return kind_letter(&kind).map(|c| c.to_string());
    }
    let power = xref::library_slots(sym).iter().any(|(k, _)| k.starts_with("L1") || k.starts_with("L2") || k.starts_with("L3"));
    let code = designation::code_for(profile, &designation::DeviceInfo { kind: kind.clone(), name: sym.name(), power });
    if code.is_empty() {
        kind_letter(&kind).map(|c| c.to_string())
    } else {
        Some(code)
    }
}

/// The stamp of the drawing `ext_n` of a symbol that is no device, at `at`.
fn graphic_obj(sym: &SymbolFile, at: [f64; 2], ext_n: i64) -> Obj {
    let f = sym.frame();
    let mut o = Obj::new("Pict", Style::initial());
    o.rec.lines.push(Line::new(key_nums("pt", &at)));
    o.rec.lines.push(Line::new(key_nums("rect", &[at[0] + f[0], at[1] + f[1], f[2], f[3]])));
    o.rec.lines.push(Line::new("type stm"));
    o.rec.lines.push(Line::new(format!("ext {ext_n}")));
    o
}

/// The stamp `sym` makes at `at` where it is no device, alone on an empty sheet: the graphic a symbol makes, for a store
/// that keeps it in another format.
pub fn graphic_alone(sym: &SymbolFile, at: [f64; 2]) -> Doc {
    let mut doc = Doc::blank();
    let ext_n = doc.intern_ext(xref::ext_with_pins(sym));
    doc.objects.push(graphic_obj(sym, at, ext_n));
    doc
}

/// The device group `sym` makes at `at` as project entry `sym_id`, alone on an empty sheet, with `tag` and the pin text
/// `pins` written in as placing writes them (`None` keeps the library's): the device a symbol makes, for a store that
/// keeps it in another format. Gives the sheet and the pin texts as written.
pub fn group_alone(sym: &SymbolFile, sym_id: i64, at: [f64; 2], tag: Option<&str>, pins: Option<&str>) -> (Doc, Vec<String>) {
    let mut doc = Doc::blank();
    let ext_n = doc.intern_ext(xref::ext_with_pins(sym));
    let ans = write_group(&mut doc, sym, sym_id, ext_n, at, tag, pins);
    (doc, ans)
}

/// Writes the device group of `sym` at `at` into `doc` (see [`device_group`]) with `tag` and the pin text `pins` written
/// in; gives the pin texts as written.
fn write_group(doc: &mut Doc, sym: &SymbolFile, sym_id: i64, ext_n: i64, at: [f64; 2], tag: Option<&str>, pins: Option<&str>) -> Vec<String> {
    let group = device_group(sym, sym_id, ext_n, at, doc.enc, &|k, _| match k {
        "sKen" => tag.map(str::to_string),
        "sAns" => pins.map(str::to_string),
        _ => None,
    });
    let ans = group.iter().filter(|o| o.raw_kind() == "sAns").map(|o| o.text().unwrap_or_default()).collect();
    doc.objects.extend(group);
    ans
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
