//! Device tags (BMK) and article types; the terminal and cable numbering is in `terminalnum`.
//!
//! Facts from EWF projects:
//! * `Symb typ` == `Sym typ` always; an `sTyp` text, if the field exists,
//!   shows the same type.
//! * A tag lives in `Ken` (txt without prefix, num = number part). Every
//!   symbol of the device (coil, contacts, sub symbols) refers to it with
//!   `ken`; the `sKen` text on the page shows it with prefix ("-K1").
//! * HEADER `bmk` = tag format, e.g. `knn_pre_anl_upr_din` (by number,
//!   with prefix, upper case, DIN) or `man` (manual).

use super::Session;
use crate::project::{rec_index, SYM_ORDER};
use kxmodel::placing::split_tag;
use kxmodel::Tagged;
use std::collections::{BTreeMap, HashMap};

/// Key order of `Symb` objects on pages.
const SYMB_ORDER: &[&str] = &["pt", "kind", "rect", "sym", "ref", "ext", "typ"];

/// Sort key of a device when renumbering (page, column, y, x).
type TagOrderKey = (i64, i64, f64, f64);

#[derive(Clone, Debug, PartialEq)]
pub struct TagFormat {
    /// `man`, `knn` (by number), others kept as text
    pub mode: String,
    pub prefix: bool,
    pub upper: bool,
    /// numbering per =Anlage ("Nach Norm")
    pub per_anl: bool,
}

impl Session {
    pub fn tag_format(&self) -> TagFormat {
        let s = self.project().and_then(|p| p.header("bmk")).unwrap_or_else(|| "knn_pre_upr_din".into());
        let parts: Vec<&str> = s.trim().split('_').collect();
        TagFormat { mode: parts.first().copied().unwrap_or("man").to_string(), prefix: parts.contains(&"pre"), upper: parts.contains(&"upr"), per_anl: parts.first() == Some(&"nrm") }
    }

    /// Sets the article type of the device containing element `id`.
    pub fn set_device_type(&mut self, num: i64, id: kxmodel::ElementId, typ: &str) {
        if let Some(i) = self.doc(num).and_then(|d| d.slot_of(id.as_u32())) {
            self.set_device_type_slots(num, i, typ);
        }
    }

    /// Like [`Session::set_device_type`] with the place in the object list (freshly placed objects, until).
    pub fn set_device_type_slots(&mut self, num: i64, idx: usize, typ: &str) {
        let typ = typ.trim().to_string();
        let Some(doc) = self.doc(num) else { return };
        let Some((s, e)) = doc.group_of(idx) else { return };
        let Some(si) = (s..=e).find(|i| doc.objects[*i].raw_kind() == "Symb") else { return };
        let sym = doc.objects[si].raw_int("sym").filter(|x| *x > 0);
        let styp: Vec<usize> = (s..=e).filter(|i| doc.objects[*i].raw_kind() == "sTyp").collect();
        let doc = self.doc_mut(num).unwrap();
        let enc = doc.enc;
        {
            let o = &mut doc.objects[si];
            if typ.is_empty() {
                o.rec.remove("typ");
            } else {
                o.rec.set_ordered("typ", &typ, SYMB_ORDER);
            }
        }
        for i in styp {
            let o = &mut doc.objects[i];
            o.set_text(&typ, enc);
            super::fit_rect(o, &typ);
        }
        if let (Some(id), Some(p)) = (sym, self.project_mut()) {
            if let Some(mut r) = p.sym(id).cloned() {
                if let Some(old) = r.get_str("typ") {
                    p.type_cnt_delta(&old, -1);
                }
                if typ.is_empty() {
                    r.remove("typ");
                } else {
                    r.set_ordered("typ", &typ, SYM_ORDER);
                    p.type_cnt_delta(&typ, 1);
                }
                p.put_sym(r);
            }
        }
    }

    /// Display text of a tag in the project format ("-K1" / "K1").
    /// The stored case is kept ("upper case" only applies to input).
    pub fn tag_text(&self, letter_and_num: &str) -> String {
        if self.tag_format().prefix {
            format!("-{letter_and_num}")
        } else {
            letter_and_num.to_string()
        }
    }

    /// sKen text of a tag on page `num`, as EWF shows it:
    /// `=Anlage` / `+Ort` lines only where they differ from the page,
    /// external devices without own tag show only `+Ort`.
    /// Lines are separated by '\n' (stored as CR).
    pub fn display_tag(&self, ken: &crate::raw::Record, num: i64) -> String {
        let page = self.page_settings(num).unwrap_or_default();
        let anl = ken.get_str("anl").unwrap_or_default();
        let ort = ken.get_str("ort").unwrap_or_default();
        let txt = ken.get_str("txt").unwrap_or_default();
        let mut parts = Vec::new();
        if !anl.is_empty() && anl != page.anl {
            parts.push(format!("={anl}"));
        }
        if !ort.is_empty() && (ort != page.ort || txt.is_empty()) {
            parts.push(format!("+{ort}"));
        }
        if !txt.is_empty() {
            parts.push(self.tag_text(&txt));
        }
        parts.join("\n")
    }

    /// Renames the device or cable a placement shows: its tag record gets the new name and keeps its number, every view
    /// on every sheet shows it. Plant and place stay; a tag another device or cable has is refused.
    pub(super) fn rename_device(&mut self, place: kxmodel::PlacementId, input: &str) -> Result<(), String> {
        let (anl, ort, txt) = self.parse_tag_input(input);
        if anl.is_some() || ort.is_some() {
            return Err("Anlage und Ort kommen vom Blatt; umbenennen ändert nur das Kennzeichen.".into());
        }
        if txt.is_empty() {
            return Err("Kennzeichen darf nicht leer sein.".into());
        }
        let devs = self.devices();
        let dev = devs.tagged_of(place).ok_or("Das Symbol gehört zu keinem Gerät und keinem Kabel.")?;
        // a break carries the tag of its source and occupies nothing
        let is_break = |t: &Tagged| matches!(t, Tagged::Device(d) if d.class == kxmodel::Class::Break);
        if !is_break(&dev) && devs.tagged().any(|t| t != dev && !is_break(&t) && t.tag().eq_ignore_ascii_case(&txt) && t.plant() == dev.plant() && t.place() == dev.place()) {
            return Err(format!("-{txt} gibt es schon. Um diese Ansicht jenem Gerät zuzuordnen, das Kennzeichen am Symbol ändern."));
        }
        let pages: Vec<i64> = dev.placements().iter().filter_map(|p| devs.placement(*p)).map(|x| x.page).collect();
        // devices and cables are both tag records of EWF
        let ken = match dev {
            Tagged::Device(d) => d.id.as_i64(),
            Tagged::Cable(c) => c.id.as_i64(),
        };
        for p in pages {
            self.ensure_loaded(p).map_err(|e| e.to_string())?;
        }
        let n = split_tag(&txt).1.unwrap_or(1);
        self.apply_ken_renames(&[(ken, txt, n)]).map_err(|e| e.to_string())
    }

    /// Splits tag input like "=LA21.G2-K1", "+R1F1", "-K3", "K3".
    pub fn parse_tag_input(&self, input: &str) -> (Option<String>, Option<String>, String) {
        let s: String = input.split_whitespace().collect::<Vec<_>>().join("");
        let s = if self.tag_format().upper { s.to_uppercase() } else { s };
        let (mut anl, mut ort, mut txt) = (None, None, String::new());
        // split at prefix characters
        let mut cur = String::new();
        let mut kind = '-';
        let mut flush = |k: char, v: &mut String| {
            if v.is_empty() {
                return;
            }
            match k {
                '=' => anl = Some(std::mem::take(v)),
                '+' => ort = Some(std::mem::take(v)),
                _ => txt = std::mem::take(v),
            }
        };
        for c in s.chars() {
            if c == '=' || c == '+' || c == '-' {
                flush(kind, &mut cur);
                kind = c;
            } else {
                cur.push(c);
            }
        }
        flush(kind, &mut cur);
        (anl, ort, txt)
    }

    /// Renumbers device tags ("-Kennzeichnung nummerieren"): per letter (and
    /// per =Anlage for the norm format) in order of page, column, height.
    /// Terminals, cables and interruption points keep their tags.
    /// Returns the number of changed tags.
    pub fn renumber_tags(&mut self) -> std::io::Result<usize> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let per_anl = self.tag_format().per_anl;
        let Some(p) = self.project() else { return Ok(0) };
        let page_num: HashMap<i64, i64> = p.pages.iter().map(|x| (x.index, x.num)).collect();
        // first appearance of every Ken among master symbols
        let mut first: HashMap<i64, (i64, i64, f64, f64)> = HashMap::new();
        for s in p.symbols() {
            let kind = s.get_str("kind").unwrap_or_default();
            if !kind.starts_with('M') || kind.contains("Kle") || kind.contains("Kab") || kind.contains("Abb") {
                continue;
            }
            let Some(k) = s.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) else { continue };
            let pge = s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
            let lage = s.get_str("lage").unwrap_or_default();
            let col: i64 = lage.split('.').nth(1).and_then(|c| c.trim().parse().ok()).unwrap_or(0);
            let pt = s.get("pt").map(|l| crate::num::parse_nums(l.value())).unwrap_or_default();
            let key = (page_num.get(&pge).copied().unwrap_or(0), col, pt.get(1).copied().unwrap_or(0.0), pt.first().copied().unwrap_or(0.0));
            let e = first.entry(k).or_insert(key);
            if key < *e {
                *e = key;
            }
        }
        // group by (anl?, letter)
        let mut groups: BTreeMap<(String, String), Vec<(i64, TagOrderKey)>> = BTreeMap::new();
        for (k, key) in first {
            let Some(r) = p.ken(k) else { continue };
            let (letter, n) = split_tag(&r.get_str("txt").unwrap_or_default());
            if letter.is_empty() || n.is_none() {
                continue;
            }
            let anl = if per_anl { r.get_str("anl").unwrap_or_default() } else { String::new() };
            groups.entry((anl, letter)).or_default().push((k, key));
        }
        let mut renames: Vec<(i64, String, i64)> = Vec::new();
        for ((_, letter), mut v) in groups {
            v.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
            for (i, (k, _)) in v.into_iter().enumerate() {
                let n = i as i64 + 1;
                let txt = format!("{letter}{n}");
                if p.ken(k).and_then(|r| r.get_str("txt")).as_deref() != Some(txt.as_str()) {
                    renames.push((k, txt, n));
                }
            }
        }
        let count = renames.len();
        self.apply_ken_renames(&renames)?;
        Ok(count)
    }

    /// Renames Ken records and updates every sKen text showing them.
    pub(super) fn apply_ken_renames(&mut self, renames: &[(i64, String, i64)]) -> std::io::Result<()> {
        if renames.is_empty() {
            return Ok(());
        }
        let map: HashMap<i64, (String, i64)> = renames.iter().map(|(k, t, n)| (*k, (t.clone(), *n))).collect();
        let p = self.project_mut().unwrap();
        if let Some(sec) = p.main_mut().section_mut("KENNZEICHEN") {
            for r in sec.records_mut() {
                if let Some((t, n)) = map.get(&rec_index(r)) {
                    r.set("txt", t);
                    r.set("num", &n.to_string());
                }
            }
        }
        p.mark_modified();
        let sym_ken: HashMap<i64, i64> = p.symbols().filter_map(|s| Some((rec_index(s), s.get_str("ken")?.trim().parse().ok()?))).collect();
        let nums: Vec<i64> = self.page_list().iter().map(|x| x.0).collect();
        for n in nums {
            let p = self.project().unwrap();
            // a sheet not loaded shows no view of the renamed devices (callers load those)
            let Some(page) = self.pages.get(&n) else { continue };
            let hits: Vec<(usize, String)> = page
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.raw_kind() == "sKen" && o.text().map(|t| !t.trim().is_empty()).unwrap_or(false))
                .filter_map(|(i, o)| {
                    let k = sym_ken.get(&o.raw_int("sym")?)?;
                    map.get(k)?;
                    Some((i, self.display_tag(p.ken(*k)?, n)))
                })
                .collect();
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
        Ok(())
    }

    /// Changes =Anlage and/or +Ort for pages `from..=to` (pages, tags, fields).
    pub fn change_anl_ort(&mut self, from: i64, to: i64, anl: Option<&str>, ort: Option<&str>) -> std::io::Result<usize> {
        let targets: Vec<i64> = self.page_list().iter().map(|p| p.0).filter(|n| *n >= from && *n <= to).collect();
        let mut changed = 0;
        for n in &targets {
            let Some(mut st) = self.page_settings(*n) else { continue };
            if let Some(a) = anl {
                st.anl = a.to_string();
            }
            if let Some(o) = ort {
                st.ort = o.to_string();
            }
            let idx = self.project().unwrap().page_by_num(*n).unwrap().index;
            let p = self.project_mut().unwrap();
            for (k, v) in [("anl", anl), ("ort", ort)] {
                if let Some(v) = v {
                    p.set_page_field(idx, k, v);
                }
            }
            // tags of devices on these pages follow the page
            let kens: Vec<i64> = p.symbols().filter(|s| s.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) == Some(idx)).filter_map(|s| s.get_str("ken")?.trim().parse().ok()).collect();
            if let Some(sec) = p.main_mut().section_mut("KENNZEICHEN") {
                for r in sec.records_mut() {
                    if kens.contains(&rec_index(r)) {
                        for (k, v) in [("anl", anl), ("ort", ort)] {
                            if let Some(v) = v {
                                if r.get_str(k).as_deref() != Some(v) {
                                    r.set_ordered(k, v, &["used", "kind", "fun", "num", "anl", "ort", "txt"]);
                                    changed += 1;
                                }
                            }
                        }
                    }
                }
            }
            p.mark_modified();
        }
        self.update_fields()?;
        Ok(changed)
    }
}
