//! Loop 2: page management (remove, move, insert, template, fields).
//!
//! Invariants kept (as found in EWF projects):
//! * `PAGES` records are sorted by page number and numbered `Pge 1..n`;
//!   `Sym pge` refers to that index.
//! * `lage` of a symbol is "<page num>.<column>".
//! * Form fields (`Feld_lck kind Pge_*`, `Pro_*`) show the page/project data.

use super::{Clipboard, Session};
use crate::doc::{write_atomic, Doc};
use crate::project::{rec_index, Project};
use crate::raw::{Entry, Line, Record};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

/// Editable page data (Schemablatt-Einstellungen).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageSettings {
    pub title: String,
    pub anl: String,
    pub ort: String,
    pub idx: String,
}

impl Session {
    fn pge_record(&self, num: i64) -> Option<Record> {
        let p = self.project()?;
        let idx = p.page_by_num(num)?.index;
        p.main.section("PAGES")?.records().find(|r| rec_index(r) == idx).cloned()
    }

    pub fn page_settings(&self, num: i64) -> Option<PageSettings> {
        let r = self.pge_record(num)?;
        Some(PageSettings {
            title: r.get_str("txt").unwrap_or_default(),
            anl: r.get_str("anl").unwrap_or_default(),
            ort: r.get_str("ort").unwrap_or_default(),
            idx: r.get_str("idx").unwrap_or_default(),
        })
    }

    pub fn set_page_settings(&mut self, num: i64, s: &PageSettings) {
        let Some(old) = self.page_settings(num) else { return };
        if old == *s {
            return;
        }
        let idx = self.project().and_then(|p| p.page_by_num(num)).map(|i| i.index).unwrap_or(0);
        let p = self.project_mut().unwrap();
        for (k, ov, nv) in [("txt", &old.title, &s.title), ("anl", &old.anl, &s.anl), ("ort", &old.ort, &s.ort), ("idx", &old.idx, &s.idx)] {
            if ov != nv {
                if nv.is_empty() && k != "idx" {
                    if let Some(sec) = p.main.section_mut("PAGES") {
                        for r in sec.records_mut() {
                            if rec_index(r) == idx {
                                r.remove(k);
                            }
                        }
                    }
                    p.mark_modified();
                    p.reload_pages();
                } else {
                    p.set_page_field(idx, k, if nv.is_empty() { "-" } else { nv });
                }
            }
        }
        let _ = self.update_fields();
    }

    /// Sets the creation date of page `num` (`iso` = yyyy-mm-dd) and updates the form fields. `false` if unchanged or no project.
    pub fn set_page_created(&mut self, num: i64, iso: &str) -> bool {
        let Some(r) = self.pge_record(num) else { return false };
        if r.get_str("cre").unwrap_or_default() == iso {
            return false;
        }
        let idx = self.project().and_then(|p| p.page_by_num(num)).map(|i| i.index).unwrap_or(0);
        let Some(p) = self.project_mut() else { return false };
        p.set_page_field(idx, "cre", iso);
        let _ = self.update_fields();
        true
    }

    /// Sorts PAGES by number, renumbers `Pge 1..n` and remaps `Sym pge`.
    pub fn normalize_pages(&mut self) {
        let Some(p) = self.project_mut() else { return };
        let Some(sec) = p.main.section_mut("PAGES") else { return };
        let before: Vec<i64> = sec.records().map(rec_index).collect();
        let mut recs: Vec<Record> = sec.records().cloned().collect();
        let num_of = |r: &Record| r.get_str("num").and_then(|v| v.trim().parse::<i64>().ok()).unwrap_or(0);
        recs.sort_by_key(num_of);
        // unchanged if already sorted and numbered 1..n
        if recs.iter().map(rec_index).eq(1..=before.len() as i64) && before.iter().copied().eq(1..=before.len() as i64) {
            return;
        }
        let mut map: HashMap<i64, i64> = HashMap::new();
        for (i, r) in recs.iter_mut().enumerate() {
            let old = rec_index(r);
            let new = i as i64 + 1;
            map.insert(old, new);
            if old != new {
                r.head = Line::new(format!("Pge {new}"));
            }
        }
        let extra: Vec<Entry> = sec.entries.iter().filter(|e| matches!(e, Entry::Line(_))).cloned().collect();
        sec.entries = recs.into_iter().map(Entry::Record).collect();
        sec.entries.extend(extra);
        if let Some(sy) = p.main.section_mut("SYMBOLS") {
            for r in sy.records_mut() {
                if let Some(v) = r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) {
                    if let Some(n) = map.get(&v) {
                        if *n != v {
                            r.set("pge", &n.to_string());
                        }
                    }
                }
            }
        }
        p.mark_modified();
        p.reload_pages();
    }

    /// Value of a form field kind for a page (None = unknown kind, untouched).
    fn field_value(&self, num: i64, kind: &str) -> Option<String> {
        let p = self.project()?;
        let r = self.pge_record(num)?;
        let nums: Vec<i64> = p.pages.iter().map(|x| x.num).collect();
        let pos = nums.iter().position(|n| *n == num)?;
        let g = |k: &str| r.get_str(k).unwrap_or_default();
        Some(match kind {
            "Pge_num" => num.to_string(),
            "Pge_lst" => nums.last().copied().unwrap_or(num).to_string(),
            "Pge_nxt" => nums.get(pos + 1).map(|n| n.to_string()).unwrap_or_default(),
            "Pge_prv" => pos.checked_sub(1).and_then(|i| nums.get(i)).map(|n| n.to_string()).unwrap_or_default(),
            "Pge_tit_0" => g("txt"),
            "Pge_anl" => {
                let a = g("anl");
                if a.is_empty() {
                    String::new()
                } else {
                    format!("={a}")
                }
            }
            "Pge_ort" => {
                let o = g("ort");
                if o.is_empty() {
                    String::new()
                } else {
                    format!("+{o}")
                }
            }
            "Pge_idx" => g("idx"),
            "Pro_0" => p.header("txt").unwrap_or_default(),
            "Pro_1" => p.header("tx1").unwrap_or_default(),
            "Pro_2" => p.header("tx2").unwrap_or_default(),
            k if k.starts_with("Pge_cre_") => super::format_date(&g("cre"), &k["Pge_cre_".len()..]),
            _ => return None,
        })
    }

    /// Updates all form fields on all pages (only where the text differs).
    pub fn update_fields(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        let mut changed = 0;
        for n in nums {
            self.ensure_loaded(n)?;
            let updates: Vec<(usize, String)> = self.pages[&n]
                .doc
                .objects
                .iter()
                .enumerate()
                .filter(|(_, o)| o.raw_kind().starts_with("Feld"))
                .filter_map(|(i, o)| {
                    let k = o.raw_get("kind")?;
                    // Pfadnummer über dem Pfad: „Blatt.Pfad“ aus der Mitte des Felds (folgt Blattnummer und Einteilung)
                    let v = if k.trim() == "Pge_path" {
                        let r = o.raw_nums("rect").filter(|r| r.len() >= 4)?;
                        format!("{n}.{}", self.pages[&n].doc.header().path_at(r[0] + r[2] / 2.0))
                    } else {
                        self.field_value(n, k.trim())?
                    };
                    (o.text().unwrap_or_default() != v).then_some((i, v))
                })
                .collect();
            if !updates.is_empty() {
                let doc = self.doc_mut(n).unwrap();
                let enc = doc.enc;
                for (i, v) in updates {
                    doc.objects[i].set_text(&v, enc);
                    changed += 1;
                }
            }
        }
        Ok(changed)
    }

    /// Cross reference texts of interruption points (`sLge` = "/" + partner lage).
    pub fn refresh_cross_refs(&mut self) -> std::io::Result<usize> {
        if self.project().is_none() {
            return Ok(0);
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let p = self.project().unwrap();
        let lages: HashMap<i64, String> = p.symbols().filter_map(|r| Some((rec_index(r), r.get_str("lage")?.trim().to_string()))).collect();
        let mut updates = Vec::new();
        for n in nums {
            let doc = &self.pages[&n].doc;
            // auch gesperrte Gruppen: Kanalzeilen der SPS-Karten stehen so im Schema
            for (s, e) in doc.all_groups() {
                // (points without counterpart keep their text, as EWF does;
                // `fit_breaks` empties it for points set in by the user)
                let Some(r) = doc.objects[s..=e].iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("ref")).filter(|r| *r > 0) else { continue };
                let Some(lage) = lages.get(&r) else { continue };
                let want = format!("/{lage}");
                for i in s..=e {
                    let o = &doc.objects[i];
                    if o.raw_kind() == "sLge" && o.text().as_deref() != Some(want.as_str()) {
                        updates.push((n, i, want.clone()));
                    }
                }
            }
        }
        let changed = updates.len();
        for (n, i, t) in updates {
            self.set_object_text_slots(n, i, &t);
        }
        Ok(changed)
    }

    /// Removes a page; references to its symbols are cleared everywhere.
    pub fn remove_page(&mut self, num: i64) -> std::io::Result<()> {
        if self.project().and_then(|p| p.page_by_num(num)).is_none() {
            return Err(std::io::Error::other(format!("Blatt {num} gibt es nicht")));
        }
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let idx = self.project().unwrap().page_by_num(num).unwrap().index;
        let mut ids: BTreeSet<i64> = self.pages[&num].doc.objects.iter().filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).filter(|s| *s > 0).collect();
        ids.extend(self.project().unwrap().symbols().filter(|r| r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) == Some(idx)).map(rec_index));
        // partners on other pages: clear ref and cross reference text
        for n in nums.iter().filter(|n| **n != num) {
            let doc = &self.pages[n].doc;
            let mut hits = Vec::new();
            for (s, e) in doc.groups() {
                if let Some(si) = (s..=e).find(|i| doc.objects[*i].raw_kind() == "Symb" && doc.objects[*i].raw_int("ref").map(|r| ids.contains(&r)).unwrap_or(false)) {
                    hits.push(si);
                    hits.extend((s..=e).filter(|i| doc.objects[*i].raw_kind() == "sLge"));
                }
            }
            if !hits.is_empty() {
                let doc = self.doc_mut(*n).unwrap();
                for i in hits {
                    let o = &mut doc.objects[i];
                    if o.raw_kind() == "Symb" {
                        o.rec.set("ref", "0");
                    } else {
                        o.rec.remove("text");
                    }
                }
            }
        }
        let ids: Vec<i64> = ids.into_iter().collect();
        let p = self.project_mut().unwrap();
        p.remove_syms(&ids);
        if let Some(sec) = p.main.section_mut("PAGES") {
            sec.entries.retain(|e| !matches!(e, Entry::Record(r) if rec_index(r) == idx));
            let c = sec.records().count();
            sec.set_count(c);
        }
        p.mark_modified();
        p.reload_pages();
        self.removed_syms.extend(ids);
        self.pages.remove(&num);
        self.delete_files.insert(num);
        self.normalize_pages();
        self.update_fields()?;
        Ok(())
    }

    /// Gives a page a new number (file, header, lage, cross references, fields).
    pub fn move_page(&mut self, old: i64, new: i64) -> std::io::Result<()> {
        if old == new {
            return Ok(());
        }
        let p = self.project().ok_or_else(|| std::io::Error::other("kein Projekt"))?;
        if p.page_by_num(new).is_some() {
            return Err(std::io::Error::other(format!("Blatt {new} existiert bereits")));
        }
        let idx = p.page_by_num(old).ok_or_else(|| std::io::Error::other(format!("Blatt {old} gibt es nicht")))?.index;
        if !(1..=9999).contains(&new) {
            return Err(std::io::Error::other("Blattnummer 1…9999"));
        }
        self.ensure_loaded(old)?;
        let mut st = self.pages.remove(&old).unwrap();
        crate::doc::edit_doc(&mut st.doc).set_header("number", &new.to_string());
        st.dirty = true;
        self.pages.insert(new, st);
        self.delete_files.insert(old);
        self.delete_files.remove(&new);
        let p = self.project_mut().unwrap();
        p.set_page_field(idx, "num", &new.to_string());
        // lage "old.col" -> "new.col"
        if let Some(sec) = p.main.section_mut("SYMBOLS") {
            for r in sec.records_mut() {
                if r.get_str("pge").and_then(|v| v.trim().parse::<i64>().ok()) == Some(idx) {
                    if let Some(l) = r.get_str("lage") {
                        if let Some((_, col)) = l.trim().split_once('.') {
                            r.set("lage", &format!("{new}.{col}"));
                        }
                    }
                }
            }
        }
        p.mark_modified();
        self.normalize_pages();
        self.refresh_cross_refs()?;
        self.update_fields()?;
        Ok(())
    }

    /// Inserts page `src_num` of another project (or a template document
    /// when `src` is a file) as new page `num`. Devices are registered.
    pub fn insert_page_from(&mut self, num: i64, src: &Path, src_num: Option<i64>, title: &str) -> std::io::Result<()> {
        let (doc, syms) = if src.is_dir() {
            let sp = Project::open(src)?;
            let n = src_num.or_else(|| sp.pages.first().map(|p| p.num)).ok_or_else(|| std::io::Error::other("Quellprojekt ohne Blätter"))?;
            let d = sp.load_page(n)?;
            let syms: HashMap<i64, Record> = sp.symbols().map(|r| (rec_index(r), r.clone())).collect();
            (d, syms)
        } else {
            (Doc::load(src)?, HashMap::new())
        };
        self.insert_doc(num, doc, &syms, title)
    }

    /// Page `doc` as new page `num`; its devices are pasted (and registered) with the records in `syms`.
    fn insert_doc(&mut self, num: i64, doc: Doc, syms: &HashMap<i64, Record>, title: &str) -> std::io::Result<()> {
        // device groups are pasted (and registered) separately
        let groups = doc.groups();
        let mut idxs = Vec::new();
        for (s, e) in &groups {
            idxs.extend(*s..=*e);
        }
        let clip = clip_from(&doc, &idxs, syms);
        self.add_page_doc(num, doc, title)?;
        if !clip.objs.is_empty() {
            self.paste(num, &clip, 0.0, 0.0);
        }
        self.refresh_cross_refs()?;
        Ok(())
    }

    /// Copies pages old → new (`map`, e.g. from [`copy_targets`]); titles and texts get `swaps`, tags follow the page
    /// numbers, interruption points pair again. One call for a whole plant.
    pub fn copy_pages(&mut self, map: &[(i64, i64)], swaps: &[(String, String)]) -> std::io::Result<usize> {
        let titles: HashMap<i64, String> = self.page_list().into_iter().collect();
        let mut n = 0;
        for (o, new) in map {
            let t = swap_words(titles.get(o).map(String::as_str).unwrap_or(""), swaps);
            n += self.copy_page(*o, *new, &t, swaps, map)?;
        }
        self.reassign_breaks()?;
        Ok(n)
    }

    /// Copies page `src` of this project as new page `num` (title `title`). `swaps` replace whole words in every text
    /// of the copy and in the texts of its devices (`H12` → `H13`); device tags that start with a page number of
    /// `pages` (old → new; `src` → `num` always counts) get the new one (`-132K5` → `-142K5`, a contact `-131K2` of a coil
    /// on a page copied along → `-141K2`). Links to other pages (PLC boxes) are not copied; interruption points pair
    /// again by [`Session::reassign_breaks`]. Returns the number of replaced texts.
    pub fn copy_page(&mut self, src: i64, num: i64, title: &str, swaps: &[(String, String)], pages: &[(i64, i64)]) -> std::io::Result<usize> {
        if self.project().and_then(|p| p.page_by_num(src)).is_none() {
            return Err(std::io::Error::other(format!("Blatt {src} gibt es nicht")));
        }
        self.ensure_loaded(src)?;
        let mut doc: Doc = (*self.pages[&src].doc).clone();
        let mut syms: HashMap<i64, Record> = self.project().map(|p| p.symbols().map(|r| (rec_index(r), r.clone())).collect()).unwrap_or_default();
        let enc = doc.enc;
        let mut n = 0;
        let mut pmap: Vec<(String, String)> = vec![(src.to_string(), num.to_string())];
        pmap.extend(pages.iter().filter(|(o, _)| *o != src).map(|(o, n)| (o.to_string(), n.to_string())));
        // längere Nummern zuerst (13 nicht in 132 finden)
        pmap.sort_by_key(|(o, _)| std::cmp::Reverse(o.len()));
        for o in doc.objects.iter_mut() {
            let Some(t) = o.text() else { continue };
            let mut v = swap_words(&t, swaps);
            if o.raw_kind() == "sKen" {
                for (a, b) in &pmap {
                    let w = swap_page_prefix(&v, a, b);
                    if w != v {
                        v = w;
                        break;
                    }
                }
            }
            if v != t {
                o.set_text(&v, enc);
                n += 1;
            }
        }
        // texts of the devices (AKS, function, remark): ASCII words only, the records keep their encoding
        let ascii: Vec<(String, String)> = swaps.iter().filter(|(a, b)| a.is_ascii() && b.is_ascii()).cloned().collect();
        let ids: BTreeSet<i64> = doc.objects.iter().filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).filter(|s| *s > 0).collect();
        for id in ids {
            let Some(r) = syms.get_mut(&id) else { continue };
            for l in r.lines.iter_mut() {
                if !matches!(l.key_str(), "txt" | "tx1" | "tx2" | "tx3" | "tx4" | "tx5" | "bem" | "fun") || l.payload.is_some() {
                    continue;
                }
                // bytes as Latin-1 characters: the words are ASCII, every other byte stays as it is
                let key = l.key_str().to_string();
                let val: String = l.value().iter().map(|b| *b as char).collect();
                let v = swap_words(&val, &ascii);
                if v != val {
                    let mut bytes = format!("{key} ").into_bytes();
                    bytes.extend(v.chars().map(|c| c as u32 as u8));
                    *l = Line::new(bytes);
                    n += 1;
                }
            }
        }
        self.insert_doc(num, doc, &syms, title)?;
        Ok(n)
    }

    /// Writes a page as standalone document (`Als Vorlage sichern`).
    pub fn save_page_as_template(&self, num: i64, path: &Path) -> std::io::Result<()> {
        let doc = self.doc(num).ok_or_else(|| std::io::Error::other("Blatt nicht geladen"))?;
        let mut d = doc.clone();
        d.touch();
        write_atomic(path, &d.to_bytes())
    }

    /// Main.ewm registration for a pasted device without source record.
    pub(super) fn synth_sym(objs: &[crate::doc::Obj], ext: Option<&Record>) -> Record {
        let mut r = Record::new("Sym 0");
        let symb = objs.iter().find(|o| o.raw_kind() == "Symb");
        let sign = ext.and_then(|e| e.get_str("symbol")).unwrap_or_default();
        let kind = symb.and_then(|o| o.raw_get("kind")).unwrap_or_default();
        r.lines.push(Line::new(format!("sign {}", sign.trim())));
        r.lines.push(Line::new(format!("kind {}", kind.trim())));
        r.lines.push(Line::new("lage 0.0"));
        r.lines.push(Line::new("pt 0 0"));
        r.lines.push(Line::new("pge 0"));
        let typ = symb.and_then(|o| o.raw_get("typ")).or_else(|| objs.iter().find(|o| o.raw_kind() == "sTyp").and_then(|o| o.text()));
        if let Some(t) = typ.filter(|t| !t.trim().is_empty()) {
            r.lines.push(Line::new(format!("typ {}", t.trim())));
        }
        if let Some(n) = ext.and_then(|e| e.get_str("name")) {
            r.lines.push(Line::new(format!("name {n}")));
        }
        for o in objs.iter().filter(|o| o.raw_kind() == "sAns") {
            r.lines.push(Line::new(format!("ans {}", o.text().unwrap_or_default())));
        }
        r
    }
}

/// Plant code such as `H12`, `S01`, `L3`, `KL02`: 1 to 3 letters, then 1 to 3 digits.
pub fn is_plant_code(w: &str) -> bool {
    let letters = w.chars().take_while(|c| c.is_ascii_alphabetic()).count();
    let digits = w.chars().skip(letters).take_while(|c| c.is_ascii_digit()).count();
    (1..=3).contains(&letters) && (1..=3).contains(&digits) && letters + digits == w.chars().count()
}

/// Plants by page titles (`H12 Gruppe FBH / Anlagedeckblatt`): code, name (title of the first page without code and
/// after „ / “), pages.
pub fn plants_of(pages: &[(i64, String)]) -> Vec<(String, String, Vec<i64>)> {
    let mut out: Vec<(String, String, Vec<i64>)> = Vec::new();
    for (n, t) in pages {
        let Some(w) = t.split_whitespace().next() else { continue };
        if !is_plant_code(w) {
            continue;
        }
        match out.iter_mut().find(|p| p.0.eq_ignore_ascii_case(w)) {
            Some(p) => p.2.push(*n),
            None => {
                let rest = t.trim_start()[w.len()..].trim();
                let name = rest.split('/').next().unwrap_or("").trim().to_string();
                out.push((w.to_string(), name, vec![*n]));
            }
        }
    }
    out
}

/// Pages of plant `code` (title starts with it, any case; a leading `=` is ignored).
pub fn plant_pages_of(pages: &[(i64, String)], code: &str) -> Vec<i64> {
    let c = code.trim().trim_start_matches('=');
    pages.iter().filter(|(_, t)| t.split_whitespace().next().is_some_and(|w| w.eq_ignore_ascii_case(c))).map(|p| p.0).collect()
}

/// Where copies of `src` go: from `start` on with the same gaps, or (without) the next free block of ten above the
/// first source page. Old → new.
pub fn copy_targets(existing: &[i64], src: &[i64], start: Option<i64>) -> Result<Vec<(i64, i64)>, String> {
    let mut list: Vec<i64> = src.to_vec();
    list.sort();
    list.dedup();
    let Some(&first) = list.first() else { return Err("Keine Blätter angegeben.".into()) };
    if let Some(n) = list.iter().find(|n| !existing.contains(n)) {
        return Err(format!("Blatt {n} gibt es nicht."));
    }
    let span = list[list.len() - 1] - first;
    let free = |s: i64| s >= 1 && s + span <= 9999 && (s..=s + span).all(|n| !existing.contains(&n));
    let start = match start {
        Some(s) if free(s) => s,
        Some(s) => return Err(format!("Ab Blatt {s} ist kein Platz: {s} bis {} müssen frei sein.", s + span)),
        None => (1..=999).map(|k| (first / 10 + k) * 10).find(|s| free(*s)).ok_or("Kein freier Zehnerblock für die Kopie.")?,
    };
    Ok(list.iter().map(|n| (*n, start + n - first)).collect())
}

/// `[3, 130, 131, 132, 140]` → „3, 130–132, 140“.
pub fn compact_pages(nums: &[i64]) -> String {
    let mut v = nums.to_vec();
    v.sort();
    v.dedup();
    let mut parts: Vec<String> = Vec::new();
    let mut i = 0;
    while i < v.len() {
        let mut j = i;
        while j + 1 < v.len() && v[j + 1] == v[j] + 1 {
            j += 1;
        }
        parts.push(match j - i {
            0 => v[i].to_string(),
            1 => format!("{}, {}", v[i], v[j]),
            _ => format!("{}–{}", v[i], v[j]),
        });
        i = j + 1;
    }
    parts.join(", ")
}

/// Replaces whole words: `H12` in „H12.PU61“ and „H12 Gruppe“, not in „H120“ or „AH12“.
pub fn swap_words(text: &str, swaps: &[(String, String)]) -> String {
    let mut out = text.to_string();
    for (a, b) in swaps {
        if a.is_empty() || a == b {
            continue;
        }
        let mut res = String::with_capacity(out.len());
        let mut rest = out.as_str();
        let mut prev: Option<char> = None;
        while let Some(i) = rest.find(a.as_str()) {
            let before = rest[..i].chars().next_back().or(if i == 0 { prev } else { None });
            let after = rest[i + a.len()..].chars().next();
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            res.push_str(&rest[..i]);
            if word(before) || word(after) {
                res.push_str(a);
            } else {
                res.push_str(b);
            }
            prev = a.chars().next_back();
            rest = &rest[i + a.len()..];
        }
        res.push_str(rest);
        out = res;
    }
    out
}

/// Tag `-132K5` on page 132 → `-142K5` on page 142 (only when the page number is followed by a letter).
pub fn swap_page_prefix(tag: &str, from: &str, to: &str) -> String {
    let lead: String = tag.chars().take_while(|c| matches!(c, '-' | '=' | '+')).collect();
    let body = &tag[lead.len()..];
    match body.strip_prefix(from) {
        Some(rest) if rest.chars().next().is_some_and(|c| c.is_alphabetic()) => format!("{lead}{to}{rest}"),
        _ => tag.to_string(),
    }
}

/// Clipboard of `idxs` of a document, with Sym records from `syms`.
pub(super) fn clip_from(doc: &Doc, idxs: &[usize], syms: &HashMap<i64, Record>) -> Clipboard {
    let mut objs = Vec::new();
    let mut exts = HashMap::new();
    let mut s = HashMap::new();
    for &i in idxs {
        let o = &doc.objects[i];
        if let Some(e) = o.raw_int("ext") {
            if let Some(r) = doc.ext(e) {
                exts.insert(e, r.clone());
            }
        }
        if o.raw_kind() == "Symb" {
            if let Some(id) = o.raw_int("sym").filter(|x| *x > 0) {
                if let Some(r) = syms.get(&id) {
                    s.insert(id, r.clone());
                }
            }
        }
        objs.push(o.clone());
    }
    let bbox = objs.iter().filter_map(|o| o.bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
    Clipboard { objs, exts, syms: s, bbox }
}

#[cfg(test)]
mod copy_tests {
    use super::*;

    #[test]
    fn words_page_prefixes_targets_and_plants() {
        let sw = vec![("H12".to_string(), "H13".to_string())];
        assert_eq!(swap_words("H12.PU61.SB01", &sw), "H13.PU61.SB01");
        assert_eq!(swap_words("H12 Gruppe FBH / H12", &sw), "H13 Gruppe FBH / H13");
        assert_eq!(swap_words("H120 AH12 H12x", &sw), "H120 AH12 H12x");
        assert_eq!(swap_page_prefix("-132K5", "132", "142"), "-142K5");
        assert_eq!(swap_page_prefix("-1325", "132", "142"), "-1325");
        assert_eq!(swap_page_prefix("-739D3", "132", "142"), "-739D3");
        let have = [1, 130, 131, 132, 140, 141];
        assert_eq!(copy_targets(&have, &[130, 131, 132], None).unwrap(), vec![(130, 150), (131, 151), (132, 152)]);
        assert_eq!(copy_targets(&have, &[132], Some(133)).unwrap(), vec![(132, 133)]);
        assert!(copy_targets(&have, &[130, 131], Some(140)).is_err());
        assert!(copy_targets(&have, &[7], None).unwrap_err().contains("7"));
        let pages: Vec<(i64, String)> =
            [(1, "Deckblatt"), (130, "H12 Gruppe FBH / Anlagedeckblatt"), (131, "H12 Gruppe FBH Pumpe"), (140, "h12 Nachtrag"), (150, "S01 BWW")].iter().map(|(n, t)| (*n, t.to_string())).collect();
        let pl = plants_of(&pages);
        assert_eq!(pl[0], ("H12".to_string(), "Gruppe FBH".to_string(), vec![130, 131, 140]));
        assert_eq!(plant_pages_of(&pages, "=h12"), vec![130, 131, 140]);
        assert!(!is_plant_code("Deckblatt") && is_plant_code("KL02") && !is_plant_code("H1234"));
        assert_eq!(compact_pages(&[3, 130, 131, 132, 140, 141]), "3, 130–132, 140, 141");
    }
}
