//! The revision folder on disk: the store, its backup, the snapshots and the files of a release.

use super::*;

/// Opens the unpacked kloxy schematic in a folder as a project; the caller knows how to draw its symbols.
pub type OpenKloxy<'a> = &'a dyn Fn(&Path) -> Result<kxkxp::store::Project, String>;

/// A packed copy of the schematic files in `project_dir` at `dest`.
fn pack(project_dir: &Path, dest: &Path) -> std::io::Result<usize> {
    kloxy::write_snapshot(project_dir, dest)
}

/// Puts the files of a packed copy back into `project_dir`.
fn unpack(snapshot: &Path, project_dir: &Path) -> std::io::Result<usize> {
    kloxy::restore_snapshot(snapshot, project_dir)
}

/// The revision folder of a project: the store, its backup and the snapshots of released states.
#[derive(Clone, Debug)]
pub struct RevisionFolder {
    dir: PathBuf,
}

impl RevisionFolder {
    pub fn new(dir: PathBuf) -> Self {
        RevisionFolder { dir }
    }

    /// The folder beside the project file `schema` (`<name>.kx`).
    pub fn beside(schema: &Path) -> Option<Self> {
        Some(RevisionFolder::new(kxsdk::api::editing::locks::locks_path(schema).parent()?.to_path_buf()))
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Only a released revision can supply a workshop copy. Never rebuild from live data.
    pub fn workshop(&self, id: &str) -> Result<Vec<u8>, String> {
        let store = self.store()?;
        let revision = store.revisions.iter().find(|r| r.id == id && r.frozen && r.check.is_some()).ok_or("Keine geprüfte Freigabe für diesen Index.")?;
        self.checked_package(revision).map(|(bytes, _)| bytes)
    }

    fn checked_package(&self, revision: &Revision) -> Result<(Vec<u8>, super::issue::Evidence), String> {
        let id = &revision.id;
        if !id.starts_with('r') || id.len() < 2 || !id[1..].bytes().all(|b| b.is_ascii_digit()) {
            return Err("Ungültiger Revisionsschlüssel.".into());
        }
        let bytes = std::fs::read(self.snapshots().join(id).join("Werkstatt.zip")).map_err(|e| format!("Werkstattpaket nicht verfügbar: {e}"))?;
        let evidence = super::issue::verify(&bytes, revision)?;
        Ok((bytes, evidence))
    }

    /// Only suggest an older intact package. The caller must explicitly select that revision.
    pub fn previous_workshop(&self, id: &str) -> Result<Option<String>, String> {
        let st = self.store()?;
        let end = st.revisions.iter().position(|r| r.id == id).ok_or("Revision fehlt")?;
        for r in st.revisions[..end].iter().rev() {
            if r.frozen
                && r.workshop_digest.is_some()
                && r.check.as_ref().is_some_and(|c| !c.red && c.overridden.is_none())
                && matches!(self.checked_package(r), Ok((_, super::issue::Evidence::Checked)))
            {
                return Ok(Some(r.id.clone()));
            }
        }
        Ok(None)
    }

    fn snapshots(&self) -> PathBuf {
        self.dir.join("snapshots")
    }

    /// The store, `None` while revisions are not started. A store that exists but cannot be read is an error, so a
    /// restart never overwrites the history.
    pub fn read(&self) -> Result<Option<Store>, String> {
        let path = self.dir.join(STORE_FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => match std::fs::read_to_string(path.with_extension("json.bak")) {
                Ok(text) => text,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                Err(e) => return Err(format!("Revisionssicherung nicht lesbar: {e}")),
            },
            Err(e) => return Err(format!("Revisionsdatei nicht lesbar: {e}")),
        };
        serde_json::from_str::<Store>(&text).map(Some).map_err(|e| format!("Revisionsdatei nicht lesbar: {e} (Sicherung .bak prüfen)"))
    }

    /// The store; an error while revisions are not started.
    pub fn store(&self) -> Result<Store, String> {
        self.read()?.ok_or_else(|| "Die Revisionsverwaltung läuft noch nicht. Erst starten (Ausgangsstand sichern).".to_string())
    }

    /// Writes the store through a temporary file and keeps the previous one as `.bak`.
    pub fn write(&self, st: &Store) -> Result<(), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("Revisionsordner nicht anlegbar: {e}"))?;
        let path = self.dir.join(STORE_FILE);
        let text = serde_json::to_string_pretty(st).map_err(|e| e.to_string())?;
        let tmp = path.with_extension("json.tmp~");
        let bak = path.with_extension("json.bak");
        let staged = path.with_extension("json.bak.tmp~");
        let write = || -> std::io::Result<()> {
            std::fs::write(&tmp, text)?;
            if path.try_exists()? {
                std::fs::copy(&path, &staged)?;
                std::fs::rename(&staged, &bak)?;
            }
            std::fs::rename(&tmp, &path)
        };
        write().map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            let _ = std::fs::remove_file(&staged);
            format!("Revisionsdaten konnten nicht gespeichert werden: {e}")
        })
    }

    /// State of the revisions; a store that cannot be read counts as not started.
    pub fn info(&self) -> RevInfo {
        let st = self.read().ok().flatten();
        info_of(st.as_ref(), true, Some(&self.dir))
    }

    /// Entries of one revision (list "Änderungen").
    pub fn entries(&self, id: &str) -> Vec<ChangeRec> {
        self.read().ok().flatten().and_then(|s| s.revisions.into_iter().find(|r| r.id == id)).map(|r| r.changes).unwrap_or_default()
    }

    /// Unpacks the released state `id` of a kloxy schematic into a temporary folder and opens it with `open`; the caller
    /// removes the folder.
    pub fn old_kloxy(&self, id: &str, open: OpenKloxy) -> Result<(kxkxp::store::Project, PathBuf), String> {
        let tmp = self.temp_folder("kloxy-rev", id);
        let _ = std::fs::remove_dir_all(&tmp);
        let r = kloxy::extract_snapshot(&self.snapshots().join(id), &tmp).map_err(|e| e.to_string()).and_then(|_| open(&tmp));
        match r {
            Ok(p) => Ok((p, tmp)),
            Err(e) => {
                let _ = std::fs::remove_dir_all(&tmp);
                Err(format!("Stand {id} nicht lesbar: {e}"))
            }
        }
    }

    /// A folder in the temporary directory for this revision folder and state, named `prefix`.
    fn temp_folder(&self, prefix: &str, id: &str) -> PathBuf {
        let key = self.dir.to_string_lossy().bytes().fold(0u64, |a, b| a.wrapping_mul(31).wrapping_add(b as u64));
        std::env::temp_dir().join(format!("{prefix}-{key:x}-{id}-{}", std::process::id()))
    }

    /// First revision: the project as saved in `project_dir` becomes the base state `r001`.
    pub fn start(&self, project_dir: &Path) -> Result<(), String> {
        self.start_with(project_dir, RevSettings::default(), "")
    }

    /// [`RevisionFolder::start`] with the settings the revision management begins with; `who` is named in the base state
    /// when the settings name no one.
    pub fn start_with(&self, project_dir: &Path, settings: RevSettings, who: &str) -> Result<(), String> {
        if self.read()?.is_some() {
            return Err("Die Revisionsverwaltung läuft schon.".into());
        }
        let mut st = Store { version: 1, settings, ..Default::default() };
        let id = "r001".to_string();
        st.revisions.push(Revision {
            id: id.clone(),
            index: st.settings.base_index.clone(),
            date: kxmodel::form::today(),
            author: if st.settings.author.trim().is_empty() { who.trim().to_string() } else { st.settings.author.clone() },
            title: "Ausgangsstand".into(),
            status: st.settings.statuses.last().cloned().unwrap_or_default(),
            frozen: true,
            changes: vec![],
            check: None,
            workshop_digest: None,
        });
        pack(project_dir, &self.snapshots().join(&id)).map_err(|e| format!("Ausgangsstand konnte nicht gesichert werden: {e}"))?;
        self.write(&st)
    }

    /// Saves the settings (procedure, stages, change sheet, title block, clouds, name).
    pub fn set_settings(&self, settings: RevSettings) -> Result<(), String> {
        let mut st = self.store()?;
        if settings.statuses.is_empty() {
            return Err("Mindestens eine Stufe (die letzte gibt frei).".into());
        }
        st.settings = settings;
        self.write(&st)
    }

    /// Begins a new revision with text, date (default today, `YYYY-MM-DD`) and name (default from the settings);
    /// returns its index.
    pub fn begin(&self, title: &str, date: Option<&str>, author: Option<&str>) -> Result<String, String> {
        let mut st = self.store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen. Erst freigeben.".into());
        }
        let last = st.revisions.last().map(|r| r.index.clone()).unwrap_or_else(|| st.settings.base_index.clone());
        let index = st.settings.scheme().next(&last);
        let n = st.revisions.len() + 1;
        let status = st.settings.statuses.first().cloned().unwrap_or_default();
        let date = date.map(str::trim).filter(|d| !d.is_empty()).map(str::to_string).unwrap_or_else(kxmodel::form::today);
        let author = author.map(str::trim).filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| st.settings.author.clone());
        st.revisions.push(Revision {
            id: format!("r{n:03}"),
            index: index.clone(),
            date,
            author,
            title: title.trim().to_string(),
            status,
            frozen: false,
            changes: vec![],
            workshop_digest: None,
            check: None,
        });
        self.write(&st)?;
        Ok(index)
    }

    /// Opens the last released revision again; returns its index.
    pub fn reopen(&self) -> Result<String, String> {
        let mut st = self.store()?;
        if st.revisions.iter().any(|r| !r.frozen) {
            return Err("Es ist schon eine Revision offen.".into());
        }
        if st.revisions.len() < 2 {
            return Err("Der Ausgangsstand lässt sich nicht wieder öffnen.".into());
        }
        // leftovers of a finished release of this revision are not an interrupted release: clear them now
        rev_clean_done(&self.dir, &st);
        let stages = st.settings.statuses.clone();
        let n = st.revisions.len();
        let r = &mut st.revisions[n - 1];
        if r.workshop_digest.is_some() || self.snapshots().join(&r.id).join("Werkstatt.zip").try_exists().map_err(|e| e.to_string())? {
            return Err("Werkstattausgabe bereits archiviert. Bitte eine neue Revision anlegen.".into());
        }
        r.frozen = false;
        r.check = None;
        r.status = stages.get(stages.len().saturating_sub(2)).cloned().unwrap_or_default();
        let index = r.index.clone();
        self.write(&st)?;
        Ok(index)
    }

    /// Moves the open revision to its next stage; returns (index, new stage). The last stage releases (`release_…`).
    pub fn advance(&self) -> Result<(String, String), String> {
        let mut st = self.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let stages = st.settings.statuses.clone();
        let cur = stages.iter().position(|s| *s == st.revisions[i].status).unwrap_or(0);
        if cur + 1 >= stages.len() {
            return Err(format!("„{}“ ist die letzte Stufe: freigeben.", st.revisions[i].status));
        }
        st.revisions[i].status = stages[cur + 1].clone();
        let out = (st.revisions[i].index.clone(), st.revisions[i].status.clone());
        self.write(&st)?;
        Ok(out)
    }

    /// Records the changes of the open revision again against the last released state of a kloxy schematic, which `new`
    /// is the open state of (`open` opens the old state); manual entries, exclusions and reworded texts stay. Returns the
    /// number of changes.
    pub fn refresh_in_kloxy(&self, new: &kxkxp::store::Project, st: &mut Store, open: OpenKloxy) -> Result<usize, String> {
        let i = open_index(st).ok_or("Keine offene Revision.")?;
        let base = st.revisions[..i].iter().rev().find(|r| r.frozen).map(|r| r.id.clone()).ok_or("Kein freigegebener Stand zum Vergleichen.")?;
        let (old, tmp) = self.old_kloxy(&base, open)?;
        let skip: Vec<i64> = st.settings.sheet_page.into_iter().collect();
        let fresh = kloxy::changes(&old, new, &skip);
        let _ = std::fs::remove_dir_all(&tmp);
        let merged = merged_changes(&st.revisions[i].changes, fresh);
        let n = merged.len();
        st.revisions[i].changes = merged;
        Ok(n)
    }

    /// Adds a change by hand (sheet 0 = general), optionally with an area on the sheet; `has_page` tells whether a sheet
    /// exists.
    pub fn add_manual_if(&self, has_page: impl Fn(i64) -> bool, page: i64, text: &str, bbox: Option<[f64; 4]>) -> Result<(), String> {
        let mut st = self.store()?;
        let i = open_index(&st).ok_or("Keine offene Revision.")?;
        let text = text.trim();
        if text.is_empty() {
            return Err("Der Text der Änderung fehlt.".into());
        }
        if page > 0 && !has_page(page) {
            return Err(format!("Blatt {page} gibt es nicht."));
        }
        let n = st.revisions[i].changes.iter().filter(|c| c.manual).count();
        st.revisions[i].changes.push(ChangeRec {
            page,
            kind: "geändert".into(),
            what: text.to_string(),
            key: format!("{page}|manual|{n}"),
            new_box: bbox,
            old_box: None,
            manual: true,
            excluded: false,
            edited: true,
            new_objs: vec![],
            old_objs: vec![],
        });
        self.write(&st)
    }

    /// Clears what finished releases left and refuses when an earlier release was interrupted.
    pub fn release_ready(&self, st: &Store) -> Result<(), String> {
        rev_clean_done(&self.dir, st);
        let stale = rev_interrupted(&self.dir, Some(st));
        if stale.is_empty() {
            return Ok(());
        }
        Err(format!(
            "Eine frühere Freigabe ({}) wurde unterbrochen: in snapshots/ liegen noch Reste mit dem Stand vor der Freigabe. Stand wiederherstellen? Befehl „revision aktion=wiederherstellen“ spielt ihn zurück und räumt auf; danach lässt sich neu freigeben. Nichts wurde verändert.",
            stale.join(", ")
        ))
    }

    /// Backs up the schema files of `project_dir` before releasing revision `id`; nothing else is touched yet. The mark
    /// file comes last: only with it the backup counts.
    pub fn release_begin(&self, id: &str, project_dir: &Path) -> Result<ReleaseFiles, String> {
        let snaps = self.snapshots();
        let f = ReleaseFiles {
            fin: snaps.join(id),
            backup: snaps.join(format!("{id}.vor~")),
            staging: snaps.join(format!("{id}.neu~")),
            keep: snaps.join(format!("{id}.alt~")),
            project_dir: project_dir.to_path_buf(),
            had_old: false,
            swapped: false,
            id: id.to_string(),
        };
        // leftovers of an aborted run: an old state moved aside comes back when the new one was never finished
        if f.keep.exists() && !f.fin.exists() {
            let _ = rename_dir(&f.keep, &f.fin);
        }
        for d in [&f.backup, &f.staging, &f.keep] {
            let _ = std::fs::remove_dir_all(d);
        }
        let had_old = f.fin.is_dir();
        if let Err(e) = pack(project_dir, &f.backup).and_then(|_| std::fs::write(f.backup.join(REL_MARK), if had_old { "alt=ja" } else { "alt=nein" })) {
            let _ = std::fs::remove_dir_all(&f.backup);
            return Err(format!("Der Stand auf der Platte konnte nicht gesichert werden – nichts geändert: {e}"));
        }
        Ok(ReleaseFiles { had_old, ..f })
    }

    /// Takes back an interrupted release (crash): the schema files before the release come back from
    /// `snapshots/<id>.vor~`, a half swapped state is swapped back, the leftovers go. Returns the revision ids and the
    /// number of schema files restored; the caller reloads the schema. When restoring fails, the leftovers stay.
    pub fn recover(&self, st: &Store, project_dir: &Path) -> Result<(Vec<String>, usize), String> {
        rev_clean_done(&self.dir, st);
        let ids = rev_interrupted(&self.dir, Some(st));
        if ids.is_empty() {
            return Err("Keine unterbrochene Freigabe: nichts wiederherzustellen.".into());
        }
        let snaps = self.snapshots();
        let mut files = 0;
        let mut notes: Vec<String> = Vec::new();
        for id in &ids {
            let (fin, backup, staging, keep) = (snaps.join(id), snaps.join(format!("{id}.vor~")), snaps.join(format!("{id}.neu~")), snaps.join(format!("{id}.alt~")));
            match std::fs::read_to_string(backup.join(REL_MARK)) {
                // backup incomplete: the release never got past step 1, the schema files are untouched
                Err(_) => {
                    if keep.is_dir() && !fin.exists() {
                        let _ = rename_dir(&keep, &fin);
                    }
                }
                Ok(mark) => {
                    files += unpack(&backup, project_dir)
                        .map_err(|e| format!("Der Stand vor der Freigabe {id} konnte nicht zurückgespielt werden: {e}. Die Reste in snapshots/{id}.vor~ bleiben erhalten."))?;
                    if keep.is_dir() {
                        // the new state was already in place and the old one aside: swap back
                        let _ = std::fs::remove_dir_all(&fin);
                        if let Err(e) = rename_dir(&keep, &fin) {
                            notes.push(format!("alter Stand {id} nicht zurückgetauscht: {e}"));
                        }
                    } else if !mark.contains("alt=ja") {
                        // there was no state under this id: a half placed new one goes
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
        Ok((ids, files))
    }
}

/// The files of one release on disk: the backup of the schema files, the new state staged, the old state kept aside
/// until the end. Made by [`RevisionFolder::release_begin`].
pub struct ReleaseFiles {
    id: String,
    fin: PathBuf,
    backup: PathBuf,
    staging: PathBuf,
    keep: PathBuf,
    project_dir: PathBuf,
    had_old: bool,
    swapped: bool,
}

impl ReleaseFiles {
    /// Saves the project's new state (already saved to disk by the caller) beside the old one and swaps it in.
    pub fn swap_in(&mut self) -> Result<(), String> {
        self.swap_in_with_issue(None)
    }

    /// The optional workshop archive participates in the snapshot swap and crash recovery.
    pub fn swap_in_with_issue(&mut self, issue: Option<&[u8]>) -> Result<(), String> {
        pack(&self.project_dir, &self.staging).map_err(|e| format!("Stand konnte nicht gesichert werden – Revision bleibt offen: {e}"))?;
        if let Some(bytes) = issue {
            std::fs::write(self.staging.join("Werkstatt.zip"), bytes).map_err(|e| e.to_string())?;
        }
        if self.had_old {
            rename_dir(&self.fin, &self.keep).map_err(|e| format!("Alter Stand konnte nicht ausgelagert werden: {e}"))?;
        }
        self.swapped = true;
        rename_dir(&self.staging, &self.fin).map_err(|e| format!("Neuer Stand konnte nicht eingesetzt werden: {e}"))
    }

    /// The release went through: the backup and the old state go.
    pub fn finish(self) {
        let _ = std::fs::remove_dir_all(&self.keep);
        let _ = std::fs::remove_dir_all(&self.backup);
    }

    /// Nothing on disk changed yet (preparing failed): only the backup goes.
    pub fn discard(self) {
        let _ = std::fs::remove_dir_all(&self.backup);
    }

    /// Puts the disk back: the new state goes, the old one returns, the schema files come back from the backup.
    /// Returns what could not be put back.
    pub fn undo(self) -> Vec<String> {
        let mut notes: Vec<String> = Vec::new();
        let _ = std::fs::remove_dir_all(&self.staging);
        if self.swapped {
            let _ = std::fs::remove_dir_all(&self.fin);
            if self.had_old {
                if let Err(e) = rename_dir(&self.keep, &self.fin) {
                    notes.push(format!("alter Stand {} nicht zurückgetauscht: {e}", self.id));
                }
            }
        } else if self.had_old && !self.fin.exists() && self.keep.exists() {
            let _ = rename_dir(&self.keep, &self.fin);
        }
        if let Err(e) = unpack(&self.backup, &self.project_dir) {
            notes.push(format!("Schemadateien nicht zurückgesetzt: {e}"));
        }
        let _ = std::fs::remove_dir_all(&self.backup);
        notes
    }
}

/// Renames a folder. On Windows a virus scanner or the search index may still hold a file that was just written
/// inside it, and the rename fails with "access denied" for a moment: it is tried again for up to about a second.
fn rename_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut tries = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied && tries < 20 => {
                tries += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            r => return r,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{RevisionFolder, Store, STORE_FILE};

    #[test]
    fn backup_failures_do_not_replace_the_current_revision() {
        let dir = kxtest::Temp::new("revision-backup");
        let folder = RevisionFolder::new(dir.path().to_path_buf());
        let file = dir.join(STORE_FILE);
        let backup = file.with_extension("json.bak");
        let mut store = Store { version: 1, ..Default::default() };
        folder.write(&store).unwrap();
        std::fs::create_dir(&backup).unwrap();
        store.version = 2;
        assert!(folder.write(&store).unwrap_err().contains("Revisionsdaten"));
        assert_eq!(folder.store().unwrap().version, 1);
        assert!(!file.with_extension("json.tmp~").exists());
        assert!(!file.with_extension("json.bak.tmp~").exists());
        std::fs::remove_dir(&backup).unwrap();
        folder.write(&store).unwrap();
        assert_eq!(folder.store().unwrap().version, 2);
        // A damaged current file must not silently revert the project to a previous revision.
        std::fs::write(&file, [0xff]).unwrap();
        assert!(folder.store().unwrap_err().contains("nicht lesbar"));
        std::fs::remove_file(&file).unwrap();
        assert_eq!(folder.store().unwrap().version, 1);
    }

    #[test]
    fn rename_dir_moves_a_folder_and_reports_a_missing_one_at_once() {
        let t = kxtest::Temp::new("rename-dir");
        let (a, b) = (t.join("a"), t.join("b"));
        std::fs::create_dir_all(a.join("x")).unwrap();
        std::fs::write(a.join("x").join("f.txt"), "1").unwrap();
        super::rename_dir(&a, &b).unwrap();
        assert!(b.join("x").join("f.txt").is_file() && !a.exists());
        let start = std::time::Instant::now();
        let e = super::rename_dir(&a, &t.join("c")).unwrap_err();
        assert_eq!(e.kind(), std::io::ErrorKind::NotFound);
        assert!(start.elapsed() < std::time::Duration::from_millis(500), "only access denied is tried again");
    }
}
