//! Releasing a revision and taking back an interrupted release: the undo step, saving and reloading around the release
//! files of `kxdocs::revisions`. Kept apart because it is the only step that swaps schema and revision store on disk
//! together.

use crate::out::all_pages;
use crate::workspace::Workspace;
use kxdocs::revisions::{self as rev, open_index, RevOut};
use kxdocs::versions::{Note, VerKind};

impl Workspace {
    /// Releases the open revision: records the changes, index on the sheets, change sheet, clouds, title block, saves
    /// the schema and keeps the state. One undo step for the schema.
    ///
    /// Atomic: first everything is prepared in memory and the schema on disk is backed up, then written (schema, new
    /// state staged, swapped in, last the store). When a step fails, disk (schema files and old state) and memory go
    /// back to the state before; the revision stays open.
    pub fn rev_release(&mut self) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let mut st = f.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        // leftovers of an interrupted release: its backup is the only copy of the state before and never goes silently
        f.release_ready(&st)?;
        self.doc.rev_refresh_in(&mut st)?;
        let id = st.revisions[i].id.clone();
        let proj_dir = self.doc.rev_project_dir()?;
        let mut files = f.release_begin(&id, &proj_dir)?;
        // prepare in memory (index, change sheet, clouds, title block)
        let form = if st.settings.sheet_enabled { self.default_form() } else { None };
        self.doc.checkpoint();
        let mut st2 = st.clone();
        let prepared = match rev::release_prepare(self.doc.session.as_mut().expect("Schema offen: rev_guard weiter oben"), &mut st2, i, form.as_deref()) {
            Ok(p) => p,
            Err(e) => {
                self.rollback();
                files.discard();
                return Err(e);
            }
        };
        // from here the disk may change: on failure everything is rolled back
        let step: Result<(), String> = (|| {
            self.save().map_err(|e| format!("Schema konnte nicht gespeichert werden: {e}"))?;
            files.swap_in()?;
            let r = &mut st2.revisions[i];
            r.frozen = true;
            r.date = kxewf::session::today();
            r.status = st2.settings.statuses.last().cloned().unwrap_or_default();
            f.write(&st2)
        })();
        match step {
            Ok(()) => {
                files.finish();
                self.doc.rev_forget_old();
                self.doc.touch_all();
                let ch = all_pages(self);
                let index = st2.revisions[i].index.clone();
                let note = self.ver_note(Note { tag: Some(index.clone()), ..Note::new(VerKind::Freigabe, &format!("Revision {index} freigegeben"), "Du") });
                let msg = format!(
                    "Revision {} freigegeben: {} Blätter mit neuem Index, {} Schriftfelder ergänzt{}, Stand gesichert.{}",
                    index,
                    prepared.pages,
                    prepared.title_blocks,
                    if prepared.clouds > 0 { format!(", {} Wolken", prepared.clouds) } else { String::new() },
                    note.map(|n| format!(" {n}")).unwrap_or_default()
                );
                Ok(self.doc.rev_out(msg, ch))
            }
            Err(e) => {
                let notes = files.undo();
                self.rollback();
                Err(if notes.is_empty() { format!("{e} Nichts wurde verändert.") } else { format!("{e} Zurückrollen unvollständig: {}", notes.join("; ")) })
            }
        }
    }

    /// Takes back an interrupted release (crash) and loads the schema again from disk. Unsaved changes in memory and
    /// undo steps are lost (it is the state after the crash); the revision stays open. When restoring fails, the
    /// leftovers stay as they are.
    pub fn rev_recover(&mut self) -> Result<RevOut, String> {
        let f = self.rev_guard()?;
        let st = f.store()?;
        let proj_dir = self.doc.rev_project_dir()?;
        let path = self.doc.path.clone().ok_or("Kein Schema geöffnet.")?;
        let (ids, files) = f.recover(&st, &proj_dir)?;
        // the schema in memory no longer matches the restored files
        let fresh = Workspace::open(&path);
        if !fresh.doc.is_open() {
            return Err(format!("Stand zurückgespielt, das Schema liess sich aber nicht neu laden: {}", fresh.doc.error.clone().unwrap_or_default()));
        }
        self.replace_with(fresh);
        self.doc.touch_all();
        let ch = all_pages(self);
        Ok(self.doc.rev_out(
            format!("Unterbrochene Freigabe ({}) zurückgenommen: Stand vor der Freigabe zurückgespielt ({files} Schemadateien), Reste aufgeräumt. Die Revision ist weiter offen; erneut freigeben, wenn alles stimmt.", ids.join(", ")),
            ch,
        ))
    }
}
