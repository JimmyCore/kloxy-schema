//! Zwischenablage: Objekte kopieren und einfügen (Geräte mit Sym-Einträgen).

use super::symbols::add_klemme;
use super::*;

impl Session {
    // ------------------------------------------------------------ clipboard

    /// Copies objects (device groups complete) incl. their drawing streams
    /// and main.ewm records.
    pub fn copy(&self, num: i64, ids: &[kxmodel::ElementId]) -> Option<Clipboard> {
        let all = self.expand_groups_slots(num, &self.doc(num)?.slots_of(ids));
        let doc = self.doc(num)?;
        let mut objs = Vec::new();
        let mut exts = HashMap::new();
        let mut syms = HashMap::new();
        for &i in &all {
            let o = doc.objects.get(i)?;
            if let Some(e) = o.raw_int("ext") {
                if let Some(r) = doc.ext(e) {
                    exts.insert(e, r.clone());
                }
            }
            if o.raw_kind() == "Symb" {
                if let (Some(id), Some(p)) = (o.raw_int("sym").filter(|s| *s > 0), self.project()) {
                    if let Some(r) = p.sym(id) {
                        syms.insert(id, r.clone());
                    }
                }
            }
            objs.push(o.clone());
        }
        let bbox = objs.iter().filter_map(|o| o.bbox()).fold([f64::MAX, f64::MAX, f64::MIN, f64::MIN], |b, c| [b[0].min(c[0]), b[1].min(c[1]), b[2].max(c[2]), b[3].max(c[3])]);
        Some(Clipboard { objs, exts, syms, bbox })
    }

    /// Device tag text (sKen) of a pasted group, by its new Sym id.
    pub(super) fn pasted_tag(&self, num: i64, range: &std::ops::Range<usize>, sym: i64) -> Option<String> {
        self.doc(num)?.objects[range.clone()].iter().find(|o| o.raw_kind() == "sKen" && o.raw_int("sym") == Some(sym)).and_then(|o| o.text()).filter(|t| !t.trim().is_empty())
    }

    /// Inserts clipboard content shifted by (dx, dy). Devices get new Sym
    /// numbers; tags (BMK) are kept as in EWF (renumber afterwards).
    /// Returns the ids of the new objects (in drawing order).
    pub fn paste(&mut self, num: i64, clip: &Clipboard, dx: f64, dy: f64) -> Option<Vec<kxmodel::ElementId>> {
        let r = self.paste_range(num, clip, dx, dy)?;
        Some(self.ids_in(num, r))
    }

    /// Wie [`Session::paste`], mit dem Platzbereich der neuen Objekte (nur innerhalb des Formats).
    pub(crate) fn paste_range(&mut self, num: i64, clip: &Clipboard, dx: f64, dy: f64) -> Option<std::ops::Range<usize>> {
        self.ensure_loaded(num).ok()?;
        let is_project = self.project().is_some();
        // devices without a main.ewm record (templates, standalone documents)
        // get one built from their objects
        let mut synth = clip.clone();
        if is_project {
            let ids: BTreeSet<i64> = clip.objs.iter().filter(|o| o.raw_kind() == "Symb").filter_map(|o| o.raw_int("sym")).filter(|s| *s > 0).collect();
            for id in ids {
                synth.syms.entry(id).or_insert_with(|| {
                    let objs: Vec<Obj> = clip.objs.iter().filter(|o| o.raw_int("sym") == Some(id)).cloned().collect();
                    let ext = objs.iter().find(|o| o.raw_kind() == "Symb").and_then(|o| o.raw_int("ext")).and_then(|e| clip.exts.get(&e));
                    Session::synth_sym(&objs, ext)
                });
            }
        }
        let clip = &synth;
        // new Sym ids
        let mut map: HashMap<i64, i64> = HashMap::new();
        if is_project {
            let mut next = self.project().unwrap().next_sym_index();
            let mut olds: Vec<i64> = clip.syms.keys().copied().collect();
            olds.sort();
            for o in olds {
                map.insert(o, next);
                next += 1;
            }
        }
        let doc = self.doc_mut(num)?;
        let mut ext_map: HashMap<i64, i64> = HashMap::new();
        let mut olds: Vec<_> = clip.exts.keys().copied().collect();
        olds.sort();
        for e in olds {
            let n = doc.intern_ext(clip.exts[&e].clone());
            ext_map.insert(e, n);
        }
        let start = doc.objects.len();
        for o in &clip.objs {
            let mut o = o.clone();
            o.translate(dx, dy);
            if let Some(e) = o.raw_int("ext") {
                if let Some(n) = ext_map.get(&e) {
                    o.rec.set("ext", &n.to_string());
                }
            }
            if let Some(s) = o.raw_int("sym").filter(|s| *s > 0) {
                let n = if is_project { map.get(&s).copied().unwrap_or(0) } else { s };
                o.rec.set("sym", &n.to_string());
            }
            if o.raw_kind() == "Symb" && o.rec.get("ref").is_some() {
                o.rec.set("ref", "0");
            }
            doc.objects.push(o);
        }
        let end = doc.objects.len();
        if is_project && !map.is_empty() {
            let pts: Vec<(i64, [f64; 2])> = self.pages[&num].doc.objects[start..end]
                .iter()
                .filter(|o| o.raw_kind() == "Symb")
                .filter_map(|o| Some((o.raw_int("sym")?, o.raw_nums("pt").filter(|v| v.len() >= 2).map(|v| [v[0], v[1]])?)))
                .collect();
            let doc = &self.pages[&num].doc;
            let ph = Project::paper_height(doc);
            let lages: HashMap<i64, String> = pts.iter().map(|(s, p)| (*s, Project::lage(doc, num, p[0]))).collect();
            let (pge, anl, ort) = self.pge_of(num).unwrap_or((0, String::new(), String::new()));
            let tags: HashMap<i64, String> = map.values().filter_map(|n| Some((*n, self.pasted_tag(num, &(start..end), *n)?))).collect();
            let p = self.project_mut().unwrap();
            let mut olds: Vec<i64> = map.keys().copied().collect();
            olds.sort();
            // tags: re-resolve by BMK text in this project (works across projects)
            let mut new_ken: HashMap<i64, i64> = HashMap::new();
            for old in &olds {
                let new = map[old];
                let kind = clip.syms[old].get_str("kind").unwrap_or_default();
                if let Some(t) = tags.get(&new) {
                    new_ken.insert(new, p.intern_ken(t.trim_start_matches(['-', '=', '+']), &kind, &anl, &ort));
                }
            }
            for old in olds {
                let new = map[&old];
                let mut r = clip.syms[&old].clone();
                // sub symbols without own tag follow their (copied) master
                if !new_ken.contains_key(&new) {
                    if let Some(m) = r.get_str("sym").and_then(|v| v.trim().parse::<i64>().ok()).and_then(|m| map.get(&m)) {
                        if let Some(k) = new_ken.get(m).copied() {
                            new_ken.insert(new, k);
                        }
                    }
                }
                match new_ken.get(&new) {
                    Some(k) => r.set_ordered("ken", &k.to_string(), crate::project::SYM_ORDER),
                    None => {
                        // keep the old tag only if it exists here
                        if let Some(k) = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) {
                            if p.ken(k).is_none() {
                                r.remove("ken");
                            }
                        }
                    }
                }
                r.head = Line::new(format!("Sym {new}"));
                if let Some((_, pt)) = pts.iter().find(|(s, _)| *s == new) {
                    r.set("pt", &fmt_nums(&[pt[0], ph - pt[1]]));
                }
                if let Some(l) = lages.get(&new) {
                    r.set("lage", l);
                }
                r.set("pge", &pge.to_string());
                r.remove("abb");
                r.remove("que");
                // master link and contact slots: keep only links to copied symbols
                r.remap_refs(&["sym"], &|v| map.get(&v).copied());
                let kind = r.get_str("kind").unwrap_or_default();
                r.remove("kle");
                if kind.ends_with("Kle_X") {
                    let k = add_klemme(p, new);
                    r.lines.push(Line::new(format!("kle {k}")));
                }
                if let Some(k) = r.get_str("ken").and_then(|v| v.trim().parse::<i64>().ok()) {
                    p.ken_used_delta(k, 1);
                }
                if let Some(t) = r.get_str("typ") {
                    p.type_cnt_delta(&t, 1);
                }
                p.put_sym(r);
            }
        }
        Some(start..end)
    }
}
