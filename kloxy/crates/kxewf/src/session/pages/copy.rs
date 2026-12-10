//! Inserting and copying pages, saving a page as a template, and the text swaps copies need.

use crate::doc::{write_atomic, Doc};
use crate::project::{rec_index, Project};
use crate::raw::{Line, Record};
use crate::session::{Clipboard, Session};
use std::collections::{BTreeSet, HashMap};
use std::path::Path;

impl Session {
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
        // longer numbers first (do not find 13 in 132)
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
    pub(in crate::session) fn synth_sym(objs: &[crate::doc::Obj], ext: Option<&Record>) -> Record {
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

/// Replaces whole words: `H12` in "H12.PU61" and "H12 Gruppe", not in "H120" or "AH12".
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
pub(in crate::session) fn clip_from(doc: &Doc, idxs: &[usize], syms: &HashMap<i64, Record>) -> Clipboard {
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
    use crate::session::pages::{compact_pages, is_plant_code, plant_pages_of, plants_of};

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
