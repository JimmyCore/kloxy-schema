//! Revision freigeben und eine unterbrochene Freigabe zurücknehmen (Absturzschutz). Gehört zu `revisions.rs`
//! (Speicher, Einstellungen, übrige Befehle); die Freigabe steht getrennt, weil sie als einziger Schritt Schema und
//! Revisionsspeicher gemeinsam auf der Platte tauscht.

use crate::out::all_pages;
use crate::docs::revisions::{open_index, rev_clean_done, rev_interrupted, ChangeRec, RevOut, Store, REL_MARK};
use crate::workspace::Workspace;
use msformat::revision::{restore_snapshot, write_snapshot};

impl Workspace {
    /// Offene Revision freigeben: Änderungen erfassen, Index auf die Blätter, Änderungsblatt, Wolken, Schriftfeld,
    /// Schema speichern und den Stand sichern. Ein Rückgängig-Schritt für das Schema.
    ///
    /// Atomar: erst wird alles im Speicher vorbereitet und der Plattenstand des Schemas gesichert (`<id>.vor~`), dann
    /// geschrieben (Schema, neuer Stand als `<id>.neu~`, dann an seinen Platz getauscht, zuletzt `revisions.json`). Schlägt
    /// ein Schritt fehl, kommen die Platte (Schemadateien und alter Stand) und der Speicher auf den Zustand davor zurück;
    /// die Revision bleibt offen.
    pub fn rev_release(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        let mut st = self.rev_store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let dir = self.rev_dir().ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        // Reste einer unterbrochenen Freigabe: die Sicherung `.vor~` ist dann die einzige Sicherung des Vorzustands und
        // wird nie stillschweigend gelöscht
        rev_clean_done(&dir, &st);
        let stale = rev_interrupted(&dir, Some(&st));
        if !stale.is_empty() {
            return Err(format!(
                "Eine frühere Freigabe ({}) wurde unterbrochen: in snapshots/ liegen noch Reste mit dem Stand vor der Freigabe. Stand wiederherstellen? Befehl „revision aktion=wiederherstellen“ spielt ihn zurück und räumt auf; danach lässt sich neu freigeben. Nichts wurde verändert.",
                stale.join(", ")
            ));
        }
        self.rev_refresh_in(&mut st)?;
        let id = st.revisions[i].id.clone();
        let proj_dir = self.session.as_ref().and_then(|s| s.project()).map(|p| p.dir.clone()).ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        let snaps = dir.join("snapshots");
        let (fin, backup, staging, keep) = (snaps.join(&id), snaps.join(format!("{id}.vor~")), snaps.join(format!("{id}.neu~")), snaps.join(format!("{id}.alt~")));
        // Reste eines abgebrochenen Laufs: ein ausgelagerter alter Stand kommt zurück, wenn der neue nie fertig wurde
        if keep.exists() && !fin.exists() {
            let _ = std::fs::rename(&keep, &fin);
        }
        for d in [&backup, &staging, &keep] {
            let _ = std::fs::remove_dir_all(d);
        }
        // 1. Plattenstand sichern (nichts ist bisher angefasst); das Kennzeichen kommt als Letztes, erst damit gilt die Sicherung
        let had_old = fin.is_dir();
        if let Err(e) = write_snapshot(&proj_dir, &backup).and_then(|_| std::fs::write(backup.join(REL_MARK), if had_old { "alt=ja" } else { "alt=nein" })) {
            let _ = std::fs::remove_dir_all(&backup);
            return Err(format!("Der Stand auf der Platte konnte nicht gesichert werden – nichts geändert: {e}"));
        }
        // 2. im Speicher vorbereiten (Index, Änderungsblatt, Wolken, Schriftfeld)
        self.checkpoint();
        let mut st2 = st.clone();
        let prepared = match self.rev_release_prepare(&mut st2, i) {
            Ok(p) => p,
            Err(e) => {
                self.rollback();
                let _ = std::fs::remove_dir_all(&backup);
                return Err(e);
            }
        };
        // ab hier kann die Platte geändert sein: bei einem Fehler alles zurückrollen
        let mut swapped = false;
        let step: Result<(), String> = (|| {
            // 3. Schema speichern
            self.save().map_err(|e| format!("Schema konnte nicht gespeichert werden: {e}"))?;
            // 4. neuen Stand sichern (in einen Zwischenordner)
            write_snapshot(&proj_dir, &staging).map_err(|e| format!("Stand konnte nicht gesichert werden – Revision bleibt offen: {e}"))?;
            // 5. an seinen Platz tauschen (der alte Stand bleibt bis zum Schluss erhalten)
            if had_old {
                std::fs::rename(&fin, &keep).map_err(|e| format!("Alter Stand konnte nicht ausgelagert werden: {e}"))?;
            }
            swapped = true;
            std::fs::rename(&staging, &fin).map_err(|e| format!("Neuer Stand konnte nicht eingesetzt werden: {e}"))?;
            // 6. die Revision als freigegeben eintragen
            let r = &mut st2.revisions[i];
            r.frozen = true;
            r.date = msformat::session::today();
            r.status = st2.settings.statuses.last().cloned().unwrap_or_default();
            self.rev_write(&st2)
        })();
        match step {
            Ok(()) => {
                let _ = std::fs::remove_dir_all(&keep);
                let _ = std::fs::remove_dir_all(&backup);
                self.rev_forget_old();
                self.touch_all();
                let ch = all_pages(self);
                let (pages, tb, clouds) = prepared;
                let index = st2.revisions[i].index.clone();
                let note = self.ver_note(crate::docs::versions::VerKind::Freigabe, &format!("Revision {index} freigegeben"), "Du", false, Some(index.clone()), true);
                let msg = format!("Revision {} freigegeben: {} Blätter mit neuem Index, {} Schriftfelder ergänzt{}, Stand gesichert.{}", index, pages, tb, if clouds > 0 { format!(", {clouds} Wolken") } else { String::new() }, note.map(|n| format!(" {n}")).unwrap_or_default());
                Ok(self.rev_out(msg, ch))
            }
            Err(e) => {
                let mut notes: Vec<String> = Vec::new();
                // Stand zurücktauschen: der neue verschwindet, der alte kommt wieder
                let _ = std::fs::remove_dir_all(&staging);
                if swapped {
                    let _ = std::fs::remove_dir_all(&fin);
                    if had_old {
                        if let Err(e2) = std::fs::rename(&keep, &fin) {
                            notes.push(format!("alter Stand {id} nicht zurückgetauscht: {e2}"));
                        }
                    }
                } else if had_old && !fin.exists() && keep.exists() {
                    let _ = std::fs::rename(&keep, &fin);
                }
                // Schemadateien auf der Platte zurück, Speicher zurück
                if let Err(e2) = restore_snapshot(&backup, &proj_dir) {
                    notes.push(format!("Schemadateien nicht zurückgesetzt: {e2}"));
                }
                let _ = std::fs::remove_dir_all(&backup);
                self.rollback();
                Err(if notes.is_empty() { format!("{e} Nichts wurde verändert.") } else { format!("{e} Zurückrollen unvollständig: {}", notes.join("; ")) })
            }
        }
    }

    /// Eine unterbrochene Freigabe (Absturz) zurücknehmen: der Stand der Schemadateien vor der Freigabe kommt aus
    /// `snapshots/<id>.vor~` zurück (wie im Fehlerzweig von `rev_release`), ein halb getauschter Stand `<id>` wird
    /// zurückgetauscht, die Reste verschwinden, das Schema wird neu von der Platte geladen. Ungespeicherte Änderungen im
    /// Speicher gehen dabei verloren (es ist der Stand nach dem Absturz); Rückgängig-Schritte ebenso. Die Revision bleibt offen.
    /// Schlägt das Zurückspielen fehl, bleiben die Reste unverändert liegen.
    pub fn rev_recover(&mut self) -> Result<RevOut, String> {
        self.rev_guard()?;
        let st = self.rev_store()?;
        let dir = self.rev_dir().ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        let proj_dir = self.session.as_ref().and_then(|s| s.project()).map(|p| p.dir.clone()).ok_or("Revisionen gibt es nur in Projekten (.ewf).")?;
        let path = self.path.clone().ok_or("Kein Schema geöffnet.")?;
        rev_clean_done(&dir, &st);
        let ids = rev_interrupted(&dir, Some(&st));
        if ids.is_empty() {
            return Err("Keine unterbrochene Freigabe: nichts wiederherzustellen.".into());
        }
        let snaps = dir.join("snapshots");
        let mut files = 0;
        let mut notes: Vec<String> = Vec::new();
        for id in &ids {
            let (fin, backup, staging, keep) = (snaps.join(id), snaps.join(format!("{id}.vor~")), snaps.join(format!("{id}.neu~")), snaps.join(format!("{id}.alt~")));
            match std::fs::read_to_string(backup.join(REL_MARK)) {
                // Sicherung unvollständig: die Freigabe kam nie über Schritt 1, die Schemadateien sind unberührt
                Err(_) => {
                    if keep.is_dir() && !fin.exists() {
                        let _ = std::fs::rename(&keep, &fin);
                    }
                }
                Ok(mark) => {
                    files += restore_snapshot(&backup, &proj_dir).map_err(|e| format!("Der Stand vor der Freigabe {id} konnte nicht zurückgespielt werden: {e}. Die Reste in snapshots/{id}.vor~ bleiben erhalten."))?;
                    if keep.is_dir() {
                        // der neue Stand war schon eingesetzt, der alte ausgelagert: zurücktauschen
                        let _ = std::fs::remove_dir_all(&fin);
                        if let Err(e) = std::fs::rename(&keep, &fin) {
                            notes.push(format!("alter Stand {id} nicht zurückgetauscht: {e}"));
                        }
                    } else if !mark.contains("alt=ja") {
                        // es gab keinen Stand unter dieser Id: ein halb eingesetzter neuer verschwindet
                        let _ = std::fs::remove_dir_all(&fin);
                    }
                }
            }
            let _ = std::fs::remove_dir_all(&staging);
            let _ = std::fs::remove_dir_all(&backup);
        }
        if !notes.is_empty() {
            return Err(format!("Zurückgespielt, aber unvollständig aufgeräumt: {}", notes.join("; ")));
        }
        // Schema neu von der Platte laden: der Speicher passt nicht mehr zu den zurückgespielten Dateien
        let fresh = Workspace::open(&path);
        if !fresh.is_open() {
            return Err(format!("Stand zurückgespielt, das Schema liess sich aber nicht neu laden: {}", fresh.error.clone().unwrap_or_default()));
        }
        self.replace_with(fresh);
        self.touch_all();
        let ch = all_pages(self);
        Ok(self.rev_out(format!("Unterbrochene Freigabe ({}) zurückgenommen: Stand vor der Freigabe zurückgespielt ({files} Schemadateien), Reste aufgeräumt. Die Revision ist weiter offen; erneut freigeben, wenn alles stimmt.", ids.join(", ")), ch))
    }

    /// Die Freigabe im Speicher vorbereiten: Index auf die Blätter, Änderungsblatt, Wolken, Schriftfeldzeilen. Schreibt
    /// nichts auf die Platte. Liefert (Blätter mit neuem Index, Schriftfelder, Wolken).
    fn rev_release_prepare(&mut self, st: &mut Store, i: usize) -> Result<(usize, usize, usize), String> {
        let rev = st.revisions[i].clone();
        let used: Vec<&ChangeRec> = rev.changes.iter().filter(|c| !c.excluded).collect();
        // 1. Index auf den Blättern
        let all = all_pages(self);
        let pages: Vec<i64> = if st.settings.index_changed_only { all.iter().copied().filter(|n| used.iter().any(|c| c.page == *n)).collect() } else { all.clone() };
        {
            let s = self.session.as_mut().expect("Schema offen: rev_guard in rev_release");
            for n in &pages {
                if let Some(mut ps) = s.page_settings(*n) {
                    ps.idx = rev.index.clone();
                    s.set_page_settings(*n, &ps);
                }
            }
        }
        // 2. Änderungsblatt
        if st.settings.sheet_enabled {
            self.rev_regen_sheet(st, Some(rev.clone()))?;
        }
        // 2a. Wolken um die Änderungen (die der letzten Revision verschwinden)
        let mut clouds = 0;
        if st.settings.clouds {
            let s = self.session.as_mut().expect("Schema offen: rev_guard in rev_release");
            for n in &all {
                s.remove_revision_clouds(*n);
            }
            for c in used.iter().filter(|c| c.page > 0) {
                let Some(b) = c.new_box else { continue };
                if st.settings.sheet_page == Some(c.page) {
                    continue;
                }
                if s.add_revision_cloud(c.page, [b[0] - 5.0, b[1] - 5.0, b[2] + 5.0, b[3] + 5.0]).is_some() {
                    clouds += 1;
                }
            }
        }
        // 2b. Schriftfeldzeilen
        let mut cur = rev.clone();
        cur.date = msformat::session::today();
        let tb = self.rev_write_title_blocks(st, Some(&cur))?;
        Ok((pages.len(), tb, clouds))
    }
}
