//! Page management: new page, move a page (new number), remove, insert from another schematic,
//! new project. Every change is one undo step; if it fails, everything stays as it was.

use crate::base::symbols::library_paths;
use crate::workspace::Document;
use crate::workspace::{Workspace, WorkspaceInfo};
use kxewf::session::pages::{compact_pages, copy_targets, plant_pages_of, plants_of};
use kxewf::session::Session;
use kxplant::structure::{forms_in, FormInfo};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Result of a page change: new page list and message.
#[derive(Serialize)]
pub struct PageOut {
    pub message: String,
    pub info: WorkspaceInfo,
}

impl Workspace {
    /// Runs `f` as one undo step. Error: state back, message.
    fn page_op(&mut self, ok_msg: String, f: impl FnOnce(&mut Session) -> std::io::Result<()>) -> Result<PageOut, String> {
        if self.doc.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        self.doc.checkpoint();
        let r = f(self.doc.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"));
        match r {
            Ok(()) => {
                self.view.clear_selection();
                self.doc.touch_all();
                Ok(PageOut { message: ok_msg, info: self.info() })
            }
            Err(e) => {
                // take back partial changes
                self.rollback();
                Err(format!("Nicht möglich: {e}"))
            }
        }
    }

    pub fn page_new(&mut self, num: i64, title: &str, form: &str) -> Result<PageOut, String> {
        let (t, f) = (title.to_string(), PathBuf::from(form));
        self.page_op(format!("Blatt {num} erstellt."), move |s| s.add_page(num, &f, &t))
    }

    pub fn page_move(&mut self, from: i64, to: i64) -> Result<PageOut, String> {
        let r = self.page_op(format!("Blatt {from} → {to} verschoben."), move |s| s.move_page(from, to));
        if r.is_ok() {
            // the locks move with the page (and back again with undo)
            self.doc.mark_side();
            self.doc.locks.renumber(from, to);
            let _ = self.doc.save_locks();
            self.sheet_kind_follow(from, Some(to));
            self.plant_pages_follow(from, Some(to));
        }
        r
    }

    pub fn page_remove(&mut self, num: i64) -> Result<PageOut, String> {
        let r = self.page_op(format!("Blatt {num} entfernt."), move |s| s.remove_page(num));
        if r.is_ok() {
            self.doc.mark_side();
            self.doc.locks.clear(num);
            let _ = self.doc.save_locks();
            self.sheet_kind_follow(num, None);
            self.plant_pages_follow(num, None);
        }
        r
    }

    /// Removes several pages at once (one undo step).
    pub fn pages_remove(&mut self, nums: &[i64]) -> Result<PageOut, String> {
        let mut list: Vec<i64> = nums.to_vec();
        list.sort();
        list.dedup();
        if list.is_empty() {
            return Err("Keine Blätter angegeben.".into());
        }
        let have: Vec<i64> = self.doc.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
        let missing: Vec<String> = list.iter().filter(|n| !have.contains(n)).map(|n| n.to_string()).collect();
        if !missing.is_empty() {
            return Err(format!("Blatt {} gibt es nicht.", missing.join(", ")));
        }
        if list.len() == have.len() {
            return Err("Das letzte Blatt bleibt: ein Schema braucht mindestens ein Blatt.".into());
        }
        let l2 = list.clone();
        let msg = if list.len() == 1 { format!("Blatt {} entfernt.", list[0]) } else { format!("{} Blätter entfernt ({}).", list.len(), compact_pages(&list)) };
        let r = self.page_op(msg, move |s| l2.iter().rev().try_for_each(|n| s.remove_page(*n)))?;
        self.doc.mark_side();
        for n in &list {
            self.doc.locks.clear(*n);
            self.sheet_kind_follow(*n, None);
            self.plant_pages_follow(*n, None);
        }
        let _ = self.doc.save_locks();
        Ok(PageOut { message: r.message, info: self.info() })
    }

    /// Copies pages of this schematic (one undo step). `start`: number of the first new page (the gaps
    /// stay); without: the next free block of ten. `swaps` replace whole words in titles and texts (`H12` → `H13`).
    /// Result: message and the mapping old → new.
    pub fn pages_copy(&mut self, src: &[i64], start: Option<i64>, swaps: &[(String, String)]) -> Result<(PageOut, Vec<(i64, i64)>), String> {
        let have: Vec<i64> = self.doc.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
        let map = copy_targets(&have, src, start)?;
        let (m2, sw) = (map.clone(), swaps.to_vec());
        let olds: Vec<i64> = map.iter().map(|m| m.0).collect();
        let news: Vec<i64> = map.iter().map(|m| m.1).collect();
        let msg = if map.len() == 1 {
            format!("Blatt {} kopiert als Blatt {}.", map[0].0, map[0].1)
        } else {
            format!("{} Blätter kopiert: {} → {}.", map.len(), compact_pages(&olds), compact_pages(&news))
        };
        let r = self.page_op(msg, move |s| s.copy_pages(&m2, &sw).map(|_| ()))?;
        // tags by path (if switched on): the copies get their own
        if self.apply_tag_rule().is_some() {
            self.doc.touch_all();
        }
        for (o, n) in &map {
            self.sheet_kind_copy(*o, *n);
        }
        Ok((PageOut { message: r.message, info: self.info() }, map))
    }

    /// Inserts page `src_num` of schematic `src` as page `num`.
    pub fn page_insert(&mut self, num: i64, src: &str, src_num: i64, title: &str) -> Result<PageOut, String> {
        let (p, t) = (PathBuf::from(src), title.to_string());
        let r = self.page_op(format!("Blatt {src_num} als Blatt {num} eingesetzt."), move |s| s.insert_page_from(num, &p, Some(src_num), &t))?;
        // adopt PLC and cards of the template right away (in the same undo step)
        if crate::plant::plcdraw::follow_drawing(self) > 0 {
            self.doc.touch_all();
            return Ok(PageOut { message: r.message, info: self.info() });
        }
        Ok(r)
    }

    /// Pages of another schematic (number, title) for "Blatt einsetzen".
    pub fn pages_of(path: &Path) -> Result<Vec<(i64, String)>, String> {
        Session::open(path).map(|s| s.page_list().into_iter().map(|p| (p.0, p.1)).collect()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

impl Document {
    /// Next free page number.
    pub fn next_page_num(&self) -> i64 {
        self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).max().unwrap_or(0) + 1).unwrap_or(1)
    }

    /// Pages of a plant: the title starts with its code (`H12 Gruppe FBH …`), case-blind.
    pub fn plant_page_list(&self, code: &str) -> Vec<i64> {
        plant_pages_of(&self.session.as_ref().map(|s| s.page_list()).unwrap_or_default(), code)
    }

    /// Plants of the schematic by page titles: code, name, pages.
    pub fn plants_by_title(&self) -> Vec<(String, String, Vec<i64>)> {
        plants_of(&self.session.as_ref().map(|s| s.page_list()).unwrap_or_default())
    }

    /// Forms next to the symbol libraries (folder "Formulare"), sorted by name.
    pub fn forms(&self) -> Vec<FormInfo> {
        let dir = crate::base::settings::forms_dir().or_else(|| library_paths().first().and_then(|l| l.parent().map(|p| p.join("Formulare"))));
        forms_in(dir.as_deref())
    }
}

/// New project: header data, logo and settings from the template (an existing `.ewf`), a first page.
pub fn new_project(name: &str, folder: &Path, template: &Path, form: &Path, title: &str) -> Result<PathBuf, String> {
    let n = name.trim().trim_end_matches(".ewf");
    if n.is_empty() || n.contains(['/', '\\', ':']) {
        return Err("Der Projektname ist leer oder enthält ungültige Zeichen.".into());
    }
    if !template.join("main.ewm").exists() {
        return Err("Die Vorlage ist kein EWF-Projekt (main.ewm fehlt).".into());
    }
    let target = folder.join(format!("{n}.ewf"));
    let mut s = Session::new_project(template, &target, form, 1, title).map_err(|e| e.to_string())?;
    s.save().map_err(|e| e.to_string())?;
    Ok(target)
}
