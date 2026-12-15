//! Saving and saving as (with plant model, locks and project agents).

use super::Workspace;
use std::path::{Path, PathBuf};

/// How often saving follows up the linked texts and writes again; a settled schematic needs one round at most.
const FOLLOW_ROUNDS: usize = 3;

impl Workspace {
    /// Saves. Returns the path of the backup copy of the original if one was made.
    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        self.save_with(None)
    }

    /// [`Workspace::save`] with the reason a red check gate in front of the write-back into the EWF project is passed.
    pub fn save_with(&mut self, reason: Option<&str>) -> Result<Option<PathBuf>, String> {
        if self.doc.kloxy.is_some() {
            // what linked texts still have to follow is written too
            for _ in 0..FOLLOW_ROUNDS {
                if !self.follow_pending() {
                    break;
                }
            }
            self.run_pipeline_on_save();
            let back = self.write_back_gate(reason);
            self.doc.save_kloxy()?;
            if back {
                self.write_back_twin();
            }
            self.write_form_file()?;
            return Ok(None);
        }
        let Some(s) = self.doc.session.as_mut() else { return Err("Kein Schema geöffnet".into()) };
        let r = s.save().map_err(|e| e.to_string())?;
        kxsdk::editing::locks::save_from(s).map_err(|e| format!("Sperren konnten nicht gespeichert werden: {e}"))?;
        // PLC data names symbols by their number: follow up after renumbering
        crate::plant::plcdraw::follow_renumbering(self);
        self.doc.gen += 1;
        // Saving renumbers symbols and brings derived data up to date, which linked texts follow. Those changes are
        // written too, or the schematic would be unsaved right after saving.
        for _ in 0..FOLLOW_ROUNDS {
            if !self.follow_pending() {
                break;
            }
            let Some(s) = self.doc.session.as_mut() else { break };
            s.save().map_err(|e| e.to_string())?;
            self.doc.gen += 1;
        }
        // the report of the run on saving is written with the plant model and the other records of the project file
        self.run_pipeline_on_save();
        self.doc.write_sidecar()?;
        Ok(r)
    }

    /// Writes the open form into its form file, locked; what could not be written goes to the notes.
    fn write_form_file(&mut self) -> Result<(), String> {
        let (Some(f), Some(k)) = (self.doc.form_file.as_mut(), self.doc.kloxy.as_ref()) else { return Ok(()) };
        let lost = kxadapter::ewf::save_form(k, &f.read, &f.path)?;
        // what is written is what the next save compares with
        f.read = kxadapter::ewf::read_form(&f.path)?;
        if !lost.is_empty() {
            self.doc.notes.push(format!("Im Formular nicht gespeichert: {}.", lost.join(", ")));
        }
        Ok(())
    }

    /// Save as: copy of the schematic with plant model and locks at `target` (an `.ewf` folder or a `.kxs` folder for a
    /// kloxy schematic, must not exist); afterwards the copy is the open schematic, the original stays unchanged. The
    /// folder beside the schematic (versions, revisions) goes along.
    pub fn save_as(&mut self, target: &Path) -> Result<PathBuf, String> {
        let old_key = self.doc.project_path().map(|p| p.to_string_lossy().to_string());
        let (old, target) = if self.doc.kloxy.is_some() { self.save_as_kloxy(target)? } else { self.save_as_ewf(target)? };
        // the copy is a kloxy project of its own
        self.doc.twin = None;
        crate::plant::plcdraw::follow_renumbering(self);
        // From here the copy is the open schematic: path, plant model and locks point to it first (what is in memory
        // rules); errors with the side data become a warning, not a failure.
        self.doc.path = Some(target.clone());
        self.doc.lock_cache.replace(None);
        let mut warn: Vec<String> = Vec::new();
        // project agents (and their sessions) move with the schematic
        if let Some(old_key) = old_key {
            if let Err(e) = self.agents_follow_project(&old_key, &target.to_string_lossy()) {
                warn.push(e);
            }
        }
        // `<Name>.kx.json` and `<Name>.kx/` are shared by `.ewd` and `.ewf` of the same name: if the target already has
        // the other kind, its files stay untouched
        let shared = {
            let other = match target.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
                Some("ewf") => Some("ewd"),
                Some("ewd") => Some("ewf"),
                _ => None,
            };
            other.map(|o| target.with_extension(o).exists()).unwrap_or(false)
        };
        let (so, sn) = (kxsdk::project::sidecar::sidecar_path(&old), kxsdk::project::sidecar::sidecar_path(&target));
        let (od, nd) = (kxsdk::editing::locks::locks_path(&old).parent().map(|p| p.to_path_buf()), kxsdk::editing::locks::locks_path(&target).parent().map(|p| p.to_path_buf()));
        if shared {
            warn.push("Neben dem Ziel liegt ein gleichnamiges Schema der anderen Art (.ewd/.ewf): dessen Projektdatei und Sperren bleiben unverändert, die Kopie hat keine eigenen.".to_string());
            // the copy has no sidecar of its own to write
            self.doc.records_saved();
        } else {
            let _ = std::fs::remove_file(&sn);
            if so.is_file() {
                if let Err(e) = std::fs::copy(&so, &sn) {
                    warn.push(format!("Anlagenmodell konnte nicht kopiert werden: {e}"));
                }
            }
            // the folder `<Name>.kx/` (locks, project folders, …) belongs to it; leftovers at the target disappear
            if let (Some(od), Some(nd)) = (od, nd) {
                let _ = std::fs::remove_dir_all(&nd);
                if od.is_dir() {
                    if let Err(e) = kxewf::session::copy_dir(&od, &nd) {
                        warn.push(format!("Zusatzdaten konnten nicht kopiert werden: {e}"));
                    }
                }
            }
            // write plant model and locks from memory too (in case copying failed)
            self.doc.kp_changed();
            if let Err(e) = self.doc.write_sidecar() {
                warn.push(e);
            }
            self.doc.records_saved();
            if let Err(e) = self.doc.save_locks() {
                warn.push(format!("Sperren konnten nicht gespeichert werden: {e}"));
            }
        }
        crate::plant::structure::recent_add(&target);
        self.doc.touch_all();
        if !warn.is_empty() {
            self.view.set_message(format!("Gespeichert, aber: {}", warn.join(" ")));
        }
        Ok(target)
    }
}

impl Workspace {
    /// The first part of [`Workspace::save_as`] on an EWF project: writes the copy and gives the old and the new path.
    fn save_as_ewf(&mut self, target: &Path) -> Result<(PathBuf, PathBuf), String> {
        let mut target = target.to_path_buf();
        if self.doc.session.as_ref().map(|s| matches!(s.container, kxewf::session::Container::Project(_))).unwrap_or(false)
            && target.extension().map(|e| !e.eq_ignore_ascii_case("ewf")).unwrap_or(true)
        {
            let mut n = target.as_os_str().to_owned();
            n.push(".ewf");
            target = PathBuf::from(n);
        }
        let old = self.doc.session.as_ref().and_then(kxsdk::project::sidecar::schema_path).ok_or("Kein Schema geöffnet")?;
        let s = self.doc.session.as_mut().expect("Schema offen: schema_path weiter oben gelesen");
        s.save_as(&target).map_err(|e| e.to_string())?;
        Ok((old, target))
    }

    /// The first part of [`Workspace::save_as`] on a kloxy schematic: writes the whole schematic into the new folder
    /// (what is in memory, saved or not); the undo history stays.
    fn save_as_kloxy(&mut self, target: &Path) -> Result<(PathBuf, PathBuf), String> {
        let mut target = target.to_path_buf();
        if target.extension().map(|e| !e.eq_ignore_ascii_case("kxs")).unwrap_or(true) {
            let mut n = target.as_os_str().to_owned();
            n.push(".kxs");
            target = PathBuf::from(n);
        }
        let old = self.doc.path.clone().ok_or("Kein Schema geöffnet")?;
        let k = self.doc.kloxy.as_mut().ok_or("Kein Schema geöffnet")?;
        k.folder.save_as(&target).map_err(|e| e.to_string())?;
        self.doc.kloxy_saved();
        Ok((old, target))
    }
}
