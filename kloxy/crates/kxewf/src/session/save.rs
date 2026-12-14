//! Speichern: Sicherung, Speichern unter, Speichern, Symbol-Nummern verdichten, Ordner kopieren.

use super::*;

impl Session {
    // ------------------------------------------------------------ saving

    /// Copies the project folder / file once per session before the first save.
    pub(super) fn backup(&mut self) -> std::io::Result<Option<PathBuf>> {
        if self.backup_done {
            return Ok(None);
        }
        let stamp = now_stamp();
        let target = match &self.container {
            Container::Project(p) => {
                let name = p.dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Schema".into());
                let dst = p.dir.parent().unwrap_or(Path::new(".")).join(format!("{name}.backup-{stamp}"));
                copy_dir(&p.dir, &dst)?;
                dst
            }
            Container::Single(f) => {
                let mut s = f.as_os_str().to_owned();
                s.push(format!(".backup-{stamp}"));
                let dst = PathBuf::from(s);
                std::fs::copy(f, &dst)?;
                dst
            }
        };
        self.backup_done = true;
        Ok(Some(target))
    }

    /// The schema on disk is already secured elsewhere (e.g. a version was just restored): the next save makes no
    /// backup copy of the folder.
    pub fn mark_backed_up(&mut self) {
        self.backup_done = true;
    }

    /// Save as: copies the schema as it is on disk to `target`, makes that the open schema and writes the unsaved
    /// changes there. The original stays as it was (no backup of the new copy is needed). `target` must not exist.
    pub fn save_as(&mut self, target: &Path) -> std::io::Result<()> {
        if target.exists() {
            return Err(std::io::Error::other(format!("{} existiert bereits", target.display())));
        }
        if let Container::Project(p) = &self.container {
            if target.starts_with(&p.dir) {
                return Err(std::io::Error::other("Das Ziel darf nicht im Schema selbst liegen."));
            }
        }
        let old_container = match &self.container {
            Container::Project(p) => p.dir.clone(),
            Container::Single(f) => f.clone(),
        };
        let restore = |s: &mut Session, old: &Path| match &mut s.container {
            Container::Project(p) => p.dir = old.to_path_buf(),
            Container::Single(f) => *f = old.to_path_buf(),
        };
        let r = self.save_as_inner(target);
        if r.is_err() {
            // Zustand zurück aufs Original, halb geschriebene Kopie wegräumen
            restore(self, &old_container);
            self.backup_done = false;
            let _ = std::fs::remove_dir_all(target).or_else(|_| std::fs::remove_file(target));
        }
        r
    }

    pub(super) fn save_as_inner(&mut self, target: &Path) -> std::io::Result<()> {
        match &mut self.container {
            Container::Project(p) => {
                copy_dir(&p.dir, target)?;
                p.dir = target.to_path_buf();
                // alte Sicherungen und Voransichten gehören dem Original, nicht der Kopie
                if let Ok(rd) = std::fs::read_dir(target) {
                    for e in rd.flatten() {
                        if e.file_name().to_string_lossy().contains(".backup-") {
                            let _ = std::fs::remove_dir_all(e.path()).or_else(|_| std::fs::remove_file(e.path()));
                        }
                    }
                }
                // Blätter, die nur im Speicher geändert sind, bleiben geändert und werden jetzt in die Kopie geschrieben
            }
            Container::Single(f) => {
                if let Some(d) = target.parent() {
                    std::fs::create_dir_all(d)?;
                }
                std::fs::copy(&*f, target)?;
                *f = target.to_path_buf();
            }
        }
        self.backup_done = true;
        self.save().map(|_| ())
    }

    /// Saves all changed pages and main.ewm. Returns the backup path on the first save.
    pub fn save(&mut self) -> std::io::Result<Option<PathBuf>> {
        let backup = self.backup()?;
        if !self.removed_syms.is_empty() {
            self.compact_symbols()?;
        }
        // derived data like EWF keeps it (no-op on consistent projects)
        if self.project().is_some() && self.is_dirty() {
            self.renumber_que()?;
            self.refresh_contact_mirror()?;
            self.refresh_cross_refs()?;
            self.refresh_lists()?;
        }
        match &mut self.container {
            Container::Project(p) => {
                let renew = self.update_previews && self.pages.values().any(|st| st.dirty);
                if renew {
                    // previews show the saved state (list contents without article data)
                    let lookup = |id: &str| self.symbol_lookup.as_ref().and_then(|f| f(id));
                    let lists = crate::lists::ProjectLists::new(p, &[]).with_symbols(&lookup);
                    let logos: Vec<Record> = p.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
                    for st in self.pages.values_mut().filter(|st| st.dirty) {
                        let h = st.doc.header();
                        let items = crate::draw::doc_items_with(&st.doc, &logos, &lists);
                        crate::doc::edit_doc(&mut st.doc).set_preview_pdf(crate::pdf::to_pdf(&[crate::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items }]));
                    }
                }
                for (num, st) in self.pages.iter_mut() {
                    if st.dirty {
                        crate::doc::edit_doc(&mut st.doc).set_header("modify", &today());
                        write_atomic(&p.dir.join(page_file_name(*num)), &st.doc.to_bytes())?;
                        st.dirty = false;
                        // update page modification date in main.ewm
                        if let Some(idx) = p.page_by_num(*num).map(|x| x.index) {
                            p.set_page_field(idx, "mod", &today());
                        }
                    }
                }
                let t = today();
                if let Some(h) = p.main_mut().section_mut("HEADER") {
                    h.set("modify", &t);
                }
                p.mark_modified();
                p.save_main()?;
                // QuickLook preview of the whole schema (all pages)
                let ql = p.dir.join("QuickLook");
                if renew && ql.is_dir() {
                    let lookup = |id: &str| self.symbol_lookup.as_ref().and_then(|f| f(id));
                    let lists = crate::lists::ProjectLists::new(p, &[]).with_symbols(&lookup);
                    let logos: Vec<Record> = p.main.section("EXTENSION").map(|s| s.records().cloned().collect()).unwrap_or_default();
                    let mut pages = Vec::new();
                    for pg in &p.pages {
                        // loaded pages are drawn in place (a copy of every page costs more than drawing it)
                        let loaded;
                        let doc = match self.pages.get(&pg.num) {
                            Some(st) => &st.doc,
                            None => match p.load_page(pg.num) {
                                Ok(d) => {
                                    loaded = d;
                                    &loaded
                                }
                                Err(_) => continue,
                            },
                        };
                        let h = doc.header();
                        pages.push(crate::pdf::PdfPage { width: h.paper[2], height: h.paper[3], items: crate::draw::doc_items_with(doc, &logos, &lists) });
                    }
                    write_atomic(&ql.join("Preview.pdf"), &crate::pdf::to_pdf(&pages))?;
                }
                // removed / moved pages: delete old files after main.ewm no longer lists them
                for n in std::mem::take(&mut self.delete_files) {
                    if p.page_by_num(n).is_none() {
                        let f = p.dir.join(page_file_name(n));
                        if f.exists() {
                            std::fs::remove_file(f)?;
                        }
                    }
                }
            }
            Container::Single(f) => {
                let form = f.extension().is_some_and(|e| e.eq_ignore_ascii_case("ewp"));
                if let Some(st) = self.pages.get_mut(&0) {
                    if st.dirty {
                        crate::doc::edit_doc(&mut st.doc).set_header("modify", &today());
                        // a form file keeps its parts locked; while open they stay free
                        let bytes = if form { super::formedit::locked(&st.doc).to_bytes() } else { st.doc.to_bytes() };
                        write_atomic(f, &bytes)?;
                        st.dirty = false;
                    }
                }
            }
        }
        Ok(backup)
    }

    /// Renumbers Sym records to 1..n (as EWF keeps them) and updates
    /// every reference on all pages and in main.ewm.
    pub(super) fn compact_symbols(&mut self) -> std::io::Result<()> {
        let nums: Vec<i64> = self.page_list().iter().map(|p| p.0).collect();
        for n in &nums {
            self.ensure_loaded(*n)?;
        }
        let Some(p) = self.project_mut() else {
            return Ok(());
        };
        let ids: Vec<i64> = p.symbols().map(rec_index).collect();
        let map: HashMap<i64, i64> = ids.iter().enumerate().map(|(i, id)| (*id, i as i64 + 1)).collect();
        let renumbered = map.clone();
        // KLEMMEN: drop entries of removed terminals, renumber
        let mut kle_map: HashMap<i64, i64> = HashMap::new();
        if let Some(sec) = p.main_mut().section_mut("KLEMMEN") {
            let mut new = Vec::new();
            for e in sec.entries.drain(..) {
                match e {
                    Entry::Record(mut r) => {
                        let old = rec_index(&r);
                        let own = r.get("kle").map(|l| parse_nums(l.value())).and_then(|v| v.first().map(|x| *x as i64));
                        if own.map(|s| !map.contains_key(&s)).unwrap_or(false) {
                            continue;
                        }
                        r.lines.retain(|l| {
                            let v = parse_nums(l.value());
                            !(matches!(l.key(), b"kle" | b"kab" | b"ext" | b"int") && v.first().map(|s| !map.contains_key(&(*s as i64))).unwrap_or(false))
                        });
                        for l in r.lines.iter_mut() {
                            if matches!(l.key(), b"kle" | b"kab" | b"ext" | b"int") {
                                let mut v = parse_nums(l.value());
                                if let Some(f) = v.first_mut() {
                                    *f = map[&(*f as i64)] as f64;
                                }
                                let k = l.key_str().to_string();
                                let t = key_nums(&k, &v).into_bytes();
                                if l.text != t {
                                    l.text = t;
                                }
                            }
                        }
                        let ni = new.len() as i64 + 1;
                        kle_map.insert(old, ni);
                        if ni != old {
                            r.head = Line::new(format!("Kle {ni}"));
                        }
                        new.push(Entry::Record(r));
                    }
                    other => new.push(other),
                }
            }
            sec.entries = new;
            let n = sec.records().count();
            sec.set_count(n);
        }
        if let Some(sec) = p.main_mut().section_mut("SYMBOLS") {
            for r in sec.records_mut() {
                let old = rec_index(r);
                let ni = map[&old];
                if ni != old {
                    r.head = Line::new(format!("Sym {ni}"));
                }
                r.remap_refs(&["sym", "abb"], &|v| map.get(&v).copied());
                if let Some(v) = r.get_str("kle").and_then(|s| s.trim().parse::<i64>().ok()) {
                    match kle_map.get(&v) {
                        Some(n) if *n != v => r.set("kle", &n.to_string()),
                        Some(_) => {}
                        None => r.remove("kle"),
                    }
                }
            }
        }
        if let Some(sec) = p.main_mut().section_mut("CABINET") {
            for r in sec.records_mut() {
                for l in r.lines.iter_mut() {
                    if l.key() == b"sym" {
                        if let Ok(v) = l.value_str().trim().parse::<i64>() {
                            if let Some(n) = map.get(&v) {
                                if *n != v {
                                    *l = Line::new(format!("sym {n}"));
                                }
                            }
                        }
                    }
                }
            }
        }
        p.mark_modified();
        // pages
        for st in self.pages.values_mut() {
            // erst lesend prüfen: ein unverändertes Blatt bleibt geteilt (Rückgängig-Schnappschüsse)
            let touches = st.doc.objects.iter().any(|o| {
                let keys: &[&str] = if o.raw_kind() == "Symb" { &["sym", "ref"] } else { &["sym"] };
                keys.iter().any(|key| o.raw_int(key).is_some_and(|v| v > 0 && map.get(&v).copied().unwrap_or(0) != v))
            });
            if !touches {
                continue;
            }
            let mut changed = false;
            for o in crate::doc::edit_doc(&mut st.doc).objects.iter_mut() {
                let keys: &[&str] = if o.raw_kind() == "Symb" { &["sym", "ref"] } else { &["sym"] };
                for key in keys {
                    if let Some(v) = o.raw_int(key) {
                        if v <= 0 {
                            continue;
                        }
                        let nv = map.get(&v).copied().unwrap_or(0);
                        if nv != v {
                            o.rec.set(key, &nv.to_string());
                            changed = true;
                        }
                    }
                }
            }
            if changed {
                st.dirty = true;
                crate::doc::edit_doc(&mut st.doc).touch();
            }
        }
        self.removed_syms.clear();
        self.sym_renumbered = Some(renumbered.into_iter().map(|(a, b)| (crate::devices::placement_id(a), crate::devices::placement_id(b))).collect());
        Ok(())
    }
}

/// Copies a folder recursively (a target inside the source is skipped, so copying into oneself ends).
pub fn copy_dir(src: &Path, dst: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dst)?;
    for e in std::fs::read_dir(src)? {
        let e = e?;
        let p = e.path();
        let t = dst.join(e.file_name());
        if p == dst {
            continue;
        }
        if p.is_dir() {
            copy_dir(&p, &t)?;
        } else {
            std::fs::copy(&p, &t)?;
        }
    }
    Ok(())
}
