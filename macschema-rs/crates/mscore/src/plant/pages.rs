//! Blattverwaltung: neues Blatt, Blatt verschieben (neue Nummer), entfernen, aus einem anderen Schema einsetzen,
//! neues Projekt. Jede Änderung ist ein Rückgängig-Schritt; schlägt sie fehl, bleibt alles wie es war.

use crate::base::symbols::library_paths;
use crate::workspace::{Workspace, WorkspaceInfo};
use msformat::session::pages::{compact_pages, copy_targets, plant_pages_of, plants_of};
use msformat::session::Session;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Formular oder Blattvorlage (`.ewp`, `.ewd`).
#[derive(Serialize, Clone, Debug)]
pub struct FormInfo {
    pub name: String,
    pub path: String,
}

/// Ergebnis einer Blattänderung: neue Blattliste und Meldung.
#[derive(Serialize)]
pub struct PageOut {
    pub message: String,
    pub info: WorkspaceInfo,
}

impl Workspace {
    /// Formulare neben den Symbolbibliotheken (Ordner „Formulare“), nach Namen sortiert.
    pub fn forms(&self) -> Vec<FormInfo> {
        let dir = crate::base::settings::forms_dir().or_else(|| library_paths().first().and_then(|l| l.parent().map(|p| p.join("Formulare"))));
        let mut v: Vec<FormInfo> = dir
            .and_then(|d| std::fs::read_dir(d).ok())
            .map(|r| {
                r.flatten()
                    .map(|e| e.path())
                    .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("ewp" | "ewd")))
                    .map(|p| FormInfo { name: p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), path: p.display().to_string() })
                    .collect()
            })
            .unwrap_or_default();
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }

    /// Nächste freie Blattnummer.
    pub fn next_page_num(&self) -> i64 {
        self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).max().unwrap_or(0) + 1).unwrap_or(1)
    }

    /// Führt `f` als einen Rückgängig-Schritt aus. Fehler: Zustand zurück, Meldung.
    fn page_op(&mut self, ok_msg: String, f: impl FnOnce(&mut Session) -> std::io::Result<()>) -> Result<PageOut, String> {
        if self.session.is_none() {
            return Err("Kein Schema geöffnet.".into());
        }
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        self.checkpoint();
        let r = f(self.session.as_mut().expect("Schema offen: weiter oben in dieser Funktion geprüft"));
        match r {
            Ok(()) => {
                self.selection.clear();
                self.touch_all();
                Ok(PageOut { message: ok_msg, info: self.info() })
            }
            Err(e) => {
                // Teilweise Änderungen zurücknehmen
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
            // die Sperren wandern mit dem Blatt (und mit Rückgängig wieder zurück)
            self.mark_side();
            self.locks.renumber(from, to);
            let _ = self.save_locks();
            self.sheet_kind_follow(from, Some(to));
            self.plant_pages_follow(from, Some(to));
        }
        r
    }

    pub fn page_remove(&mut self, num: i64) -> Result<PageOut, String> {
        let r = self.page_op(format!("Blatt {num} entfernt."), move |s| s.remove_page(num));
        if r.is_ok() {
            self.mark_side();
            self.locks.clear(num);
            let _ = self.save_locks();
            self.sheet_kind_follow(num, None);
            self.plant_pages_follow(num, None);
        }
        r
    }

    /// Mehrere Blätter auf einmal entfernen (ein Rückgängig-Schritt).
    pub fn pages_remove(&mut self, nums: &[i64]) -> Result<PageOut, String> {
        let mut list: Vec<i64> = nums.to_vec();
        list.sort();
        list.dedup();
        if list.is_empty() {
            return Err("Keine Blätter angegeben.".into());
        }
        let have: Vec<i64> = self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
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
        self.mark_side();
        for n in &list {
            self.locks.clear(*n);
            self.sheet_kind_follow(*n, None);
            self.plant_pages_follow(*n, None);
        }
        let _ = self.save_locks();
        Ok(PageOut { message: r.message, info: self.info() })
    }

    /// Blätter dieses Schemas kopieren (ein Rückgängig-Schritt). `start`: Nummer des ersten neuen Blatts (die Abstände
    /// bleiben); ohne: der nächste freie Zehnerblock. `swaps` ersetzen ganze Wörter in Titeln und Texten (`H12` → `H13`).
    /// Ergebnis: Meldung und die Zuordnung alt → neu.
    pub fn pages_copy(&mut self, src: &[i64], start: Option<i64>, swaps: &[(String, String)]) -> Result<(PageOut, Vec<(i64, i64)>), String> {
        let have: Vec<i64> = self.session.as_ref().map(|s| s.page_list().iter().map(|p| p.0).collect()).unwrap_or_default();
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
        // Kennzeichen nach Pfad (wenn eingeschaltet): die Kopien bekommen ihre eigenen
        if self.apply_tag_rule().is_some() {
            self.touch_all();
        }
        for (o, n) in &map {
            self.sheet_kind_copy(*o, *n);
        }
        Ok((PageOut { message: r.message, info: self.info() }, map))
    }

    /// Blätter einer Anlage: der Titel beginnt mit ihrem Kürzel (`H12 Gruppe FBH …`), gross/klein egal.
    pub fn plant_page_list(&self, code: &str) -> Vec<i64> {
        plant_pages_of(&self.session.as_ref().map(|s| s.page_list()).unwrap_or_default(), code)
    }

    /// Anlagen des Schemas nach den Blatttiteln: Kürzel, Name, Blätter.
    pub fn plants_by_title(&self) -> Vec<(String, String, Vec<i64>)> {
        plants_of(&self.session.as_ref().map(|s| s.page_list()).unwrap_or_default())
    }

    /// Blatt `src_num` des Schemas `src` als Blatt `num` einsetzen.
    pub fn page_insert(&mut self, num: i64, src: &str, src_num: i64, title: &str) -> Result<PageOut, String> {
        let (p, t) = (PathBuf::from(src), title.to_string());
        let r = self.page_op(format!("Blatt {src_num} als Blatt {num} eingesetzt."), move |s| s.insert_page_from(num, &p, Some(src_num), &t))?;
        // SPS und Karten der Vorlage gleich übernehmen (im selben Rückgängig-Schritt)
        if crate::plant::plcdraw::follow_drawing(self) > 0 {
            self.touch_all();
            return Ok(PageOut { message: r.message, info: self.info() });
        }
        Ok(r)
    }

    /// Blätter eines anderen Schemas (Nummer, Titel) für „Blatt einsetzen“.
    pub fn pages_of(path: &Path) -> Result<Vec<(i64, String)>, String> {
        Session::open(path).map(|s| s.page_list().into_iter().map(|p| (p.0, p.1)).collect()).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Neues Projekt: Kopfdaten, Logo und Einstellungen aus der Vorlage (einem bestehenden `.ewf`), ein erstes Blatt.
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
