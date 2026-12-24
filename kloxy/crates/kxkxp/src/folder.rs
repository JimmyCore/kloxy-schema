//! A `.kxs` folder on disk: the project-wide files read when it opens, sheets read when first asked, and saving that
//! touches only what changed. A sheet file is named by the sheet's number; when a number changes, the file of a sheet
//! that was not loaded is renamed instead of read and written.

use crate::file::{ProjectData, SheetFile};
use crate::io::{self, ReadError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Independent sheet files can be processed together. Keep the order of results and errors
/// deterministic and avoid creating workers for ordinary one-sheet changes.
fn sheet_jobs<T: Sync, U: Send, E: Send>(jobs: &[T], run: impl Fn(&T) -> Result<U, E> + Sync) -> Result<Vec<U>, E> {
    let workers = std::thread::available_parallelism().map_or(1, usize::from).min(4);
    if jobs.len() < 4 || workers == 1 {
        return jobs.iter().map(run).collect();
    }
    std::thread::scope(|scope| {
        let run = &run;
        let handles: Vec<_> = jobs.chunks(jobs.len().div_ceil(workers)).map(|chunk| scope.spawn(move || chunk.iter().map(run).collect::<Result<Vec<_>, _>>())).collect();
        let mut out = Vec::with_capacity(jobs.len());
        for handle in handles {
            out.extend(handle.join().unwrap_or_else(|e| std::panic::resume_unwind(e))?);
        }
        Ok(out)
    })
}

/// What a save did, as paths relative to the folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Saved {
    pub written: Vec<String>,
    pub renamed: Vec<(String, String)>,
    pub removed: Vec<String>,
}

/// A single save attempt. The original sheet reference is the revision token.
#[derive(Default)]
pub struct PreparedSheets {
    owner: std::sync::Weak<()>,
    sheets: BTreeMap<u32, (Arc<SheetFile>, String)>,
}

/// One generation of local files. The lease also protects against overlapping synchronous saves.
pub struct FileSave {
    copy: Folder,
    owner: std::sync::Weak<()>,
    lease: Arc<()>,
}
pub struct FileCommit(FileSave);

impl FileSave {
    pub fn run_as(mut self, target: &Path) -> std::io::Result<FileCommit> {
        self.copy.save_as(target)?;
        Ok(FileCommit(self))
    }
    pub fn run(mut self) -> std::io::Result<FileCommit> {
        self.copy.save()?;
        Ok(FileCommit(self))
    }
}

pub struct Folder {
    pending: std::sync::Weak<()>,
    identity: Arc<()>,
    prepared: PreparedSheets,
    dir: PathBuf,
    pub data: ProjectData,
    /// sheets read or made so far, by sheet id; shared with a read copy until one of them changes the sheet
    sheets: BTreeMap<u32, Arc<SheetFile>>,
    /// file of each sheet as it is on disk now, by sheet id
    on_disk: BTreeMap<u32, String>,
    /// each sheet as the last save wrote it or found it on disk already, by sheet id: a sheet that is still this one (the
    /// same shared copy; a change makes a copy of its own) is not written again
    saved: BTreeMap<u32, Arc<SheetFile>>,
}

impl Folder {
    /// A new project at `dir`; nothing is on disk until it is saved.
    pub fn create(dir: &Path, data: ProjectData) -> Folder {
        Folder {
            pending: Default::default(),
            identity: Arc::default(),
            prepared: PreparedSheets::default(),
            dir: dir.to_path_buf(),
            data,
            sheets: BTreeMap::new(),
            on_disk: BTreeMap::new(),
            saved: BTreeMap::new(),
        }
    }

    /// Opens a project folder; sheets are read when first asked.
    pub fn open(dir: &Path) -> Result<Folder, ReadError> {
        let data = io::read_project(dir)?;
        let on_disk = data.project.sheets.iter().map(|s| (s.id, io::sheet_file(s.number))).collect();
        Ok(Folder {
            pending: Default::default(),
            identity: Arc::default(),
            prepared: PreparedSheets::default(),
            dir: dir.to_path_buf(),
            data,
            sheets: BTreeMap::new(),
            on_disk,
            saved: BTreeMap::new(),
        })
    }

    fn check_writer(&self) -> std::io::Result<()> {
        if self.pending.upgrade().is_some() {
            return Err(std::io::Error::new(std::io::ErrorKind::WouldBlock, "Das Schema wird bereits gespeichert."));
        }
        Ok(())
    }

    pub fn begin_save(&mut self) -> std::io::Result<FileSave> {
        self.check_writer()?;
        let mut copy = self.read_view();
        copy.saved = self.saved.clone();
        copy.prepared = std::mem::take(&mut self.prepared);
        let lease = Arc::new(());
        self.pending = Arc::downgrade(&lease);
        Ok(FileSave { copy, owner: Arc::downgrade(&self.identity), lease })
    }

    /// Advance only the disk baseline. Edits made while the snapshot was being written stay live.
    pub fn accept_save(&mut self, FileCommit(job): FileCommit) -> bool {
        if !job.owner.ptr_eq(&Arc::downgrade(&self.identity)) || !self.pending.ptr_eq(&Arc::downgrade(&job.lease)) {
            return false;
        }
        if self.dir != job.copy.dir {
            self.dir = job.copy.dir;
            self.identity = Arc::default();
            self.prepared = PreparedSheets::default();
        }
        self.on_disk = job.copy.on_disk;
        self.saved = job.copy.saved;
        true
    }

    /// A copy to read from another thread: the sheets are shared, the project-wide data are copied.
    pub fn read_view(&self) -> Folder {
        Folder {
            pending: Default::default(),
            identity: Arc::default(),
            prepared: PreparedSheets::default(),
            dir: self.dir.clone(),
            data: self.data.clone(),
            sheets: self.sheets.clone(),
            on_disk: self.on_disk.clone(),
            saved: BTreeMap::new(),
        }
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The sheet `id` to change, read from disk the first time. A sheet shared with a read copy or with what the last
    /// save wrote is copied first; to only read it, take [`Folder::read`].
    pub fn sheet(&mut self, id: u32) -> Result<&mut SheetFile, ReadError> {
        self.read(id)?;
        Ok(Arc::make_mut(self.sheets.get_mut(&id).expect("just read")))
    }

    /// Stage the missing sheets before publishing any of them to the in-memory folder.
    pub(crate) fn load_all(&mut self) -> Result<(), ReadError> {
        let missing: Vec<_> = self.data.project.sheets.iter().map(|s| s.id).filter(|id| !self.sheets.contains_key(id)).collect();
        let loaded = sheet_jobs(&missing, |id| {
            let name = self.on_disk.get(id).ok_or_else(|| ReadError::NotKloxy(format!("Das Blatt {id} gibt es im Projekt nicht.")))?;
            io::read_sheet_file(&self.dir, name).map(|s| (*id, Arc::new(s)))
        })?;
        self.sheets.extend(loaded);
        Ok(())
    }

    /// The sheet `id` to read, read from disk the first time.
    pub fn read(&mut self, id: u32) -> Result<&SheetFile, ReadError> {
        if !self.sheets.contains_key(&id) {
            let name = self.on_disk.get(&id).cloned().ok_or_else(|| ReadError::NotKloxy(format!("Das Blatt {id} gibt es im Projekt nicht.")))?;
            let sheet = io::read_sheet_file(&self.dir, &name)?;
            self.sheets.insert(id, Arc::new(sheet));
        }
        Ok(&self.sheets[&id])
    }

    /// The sheet `id`, read from disk the first time, together with the project-wide data.
    pub fn sheet_and_data(&mut self, id: u32) -> Result<(&mut SheetFile, &mut ProjectData), ReadError> {
        self.sheet(id)?;
        Ok((Arc::make_mut(self.sheets.get_mut(&id).expect("just read")), &mut self.data))
    }

    /// The sheet `id` if it is read already.
    pub fn loaded(&self, id: u32) -> Option<&SheetFile> {
        self.sheets.get(&id).map(|s| &**s)
    }

    /// The sheets read so far.
    pub fn loaded_sheets(&self) -> impl Iterator<Item = &SheetFile> {
        self.sheets.values().map(|s| &**s)
    }

    /// The sheets read so far as the project shares them, by sheet id: a copy kept of one stays the same copy until the
    /// sheet changes.
    pub(crate) fn shared_sheets(&self) -> impl Iterator<Item = (u32, &Arc<SheetFile>)> {
        self.sheets.iter().map(|(id, s)| (*id, s))
    }

    /// The sheet `id` as the project shares it, if it is read.
    pub(crate) fn shared(&self, id: u32) -> Option<&Arc<SheetFile>> {
        self.sheets.get(&id)
    }

    /// The sheet `id` as its file is on disk now, read again; `None` if it has no file.
    pub fn stored(&self, id: u32) -> Option<SheetFile> {
        io::read_sheet_file(&self.dir, self.on_disk.get(&id)?).ok()
    }

    /// Is the sheet read already?
    pub fn is_loaded(&self, id: u32) -> bool {
        self.sheets.contains_key(&id)
    }

    /// Puts a sheet in (new or replaced); it is written with the next save.
    pub fn put_sheet(&mut self, sheet: SheetFile) {
        self.sheets.insert(sheet.head.id, Arc::new(sheet));
    }

    /// Restore the shared file so a rejected edit does not dirty a saved sheet.
    /// A sheet opened during the edit has its original version on disk.
    pub(crate) fn rewind_sheet(&mut self, id: u32, original: Option<Arc<SheetFile>>) {
        if let Some(file) = original.or_else(|| self.stored(id).map(Arc::new)) {
            self.sheets.insert(id, file);
        } else {
            self.drop_sheet(id);
        }
    }

    /// Takes a sheet out; its file goes with the next save if it is no longer in the book.
    pub fn drop_sheet(&mut self, id: u32) {
        self.sheets.remove(&id);
    }

    /// Writes the whole project to `dir`, which must not exist, and makes it this project's folder: every sheet is read
    /// first, so none stays behind in the old folder, which is left as it was. When writing fails the project keeps its
    /// old folder.
    pub fn save_as(&mut self, dir: &Path) -> std::io::Result<Saved> {
        self.check_writer()?;
        if dir.exists() {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, format!("{} gibt es schon.", dir.display())));
        }
        let ids: Vec<u32> = self.data.project.sheets.iter().map(|s| s.id).collect();
        for id in ids {
            self.sheet(id).map_err(std::io::Error::other)?;
        }
        let (old_dir, old_files, old_saved) = (std::mem::replace(&mut self.dir, dir.to_path_buf()), std::mem::take(&mut self.on_disk), std::mem::take(&mut self.saved));
        let result = self.save().inspect_err(|_| {
            self.dir = old_dir;
            self.on_disk = old_files;
            self.saved = old_saved;
        });
        if result.is_ok() {
            self.identity = Arc::default();
        }
        result
    }

    /// Every file of the schematic as a save would write it now, without writing: all sheets are read first.
    pub fn memory_files(&mut self) -> Result<io::Files, ReadError> {
        let mut out = io::Files::new();
        let ids: Vec<(u32, i64)> = self.data.project.sheets.iter().map(|s| (s.id, s.number)).collect();
        for (id, number) in ids {
            let sheet = self.sheet(id)?;
            sheet.head.number = number;
            out.insert(io::sheet_file(number), io::sheet_text(sheet).into_bytes());
        }
        for (name, text) in io::project_texts(&self.data) {
            out.insert(name.to_string(), text.into_bytes());
        }
        Ok(out)
    }

    /// Capture only changed sheets. The worker never publishes files or marks the book saved.
    /// Studio, validation and follow-up can still change sheets before the actual commit.
    pub fn prepare_save(&self) -> impl FnOnce() -> PreparedSheets + Send + 'static + use<> {
        let owner = Arc::downgrade(&self.identity);
        let dirty: Vec<_> = self.sheets.iter().filter(|(id, s)| !self.saved.get(id).is_some_and(|last| Arc::ptr_eq(last, s))).map(|(&id, s)| (id, s.clone())).collect();
        move || {
            let entries = sheet_jobs(&dirty, |(id, s)| Ok::<_, std::convert::Infallible>((*id, (s.clone(), io::sheet_text(s))))).unwrap();
            PreparedSheets { owner, sheets: entries.into_iter().collect() }
        }
    }

    /// A reopened folder, even under the same name, is a different save target.
    pub fn accept_prepared(&mut self, prepared: PreparedSheets) -> bool {
        if !prepared.owner.ptr_eq(&Arc::downgrade(&self.identity)) {
            return false;
        }
        self.prepared = prepared;
        true
    }

    pub fn clear_prepared(&mut self) {
        self.prepared = PreparedSheets::default();
    }

    /// Writes what changed: renamed sheets first (through temporary names, so two sheets may swap numbers), then the
    /// read sheets, then the project-wide files with `project.json` last; files of sheets no longer in the book go.
    pub fn save(&mut self) -> std::io::Result<Saved> {
        self.check_writer()?;
        let prepared = std::mem::take(&mut self.prepared);
        let mut saved = Saved::default();
        let targets: BTreeMap<u32, String> = self.data.project.sheets.iter().map(|s| (s.id, io::sheet_file(s.number))).collect();
        if targets.values().collect::<std::collections::BTreeSet<_>>().len() != targets.len() {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "Zwei Blätter haben dieselbe Nummer."));
        }
        let numbers: BTreeMap<u32, i64> = self.data.project.sheets.iter().map(|s| (s.id, s.number)).collect();
        // unread sheets whose number changed: away to a temporary name, then to the new one
        let moving: Vec<(u32, String, String)> =
            targets.iter().filter(|(id, _)| !self.sheets.contains_key(id)).filter_map(|(id, to)| self.on_disk.get(id).filter(|from| *from != to).map(|from| (*id, from.clone(), to.clone()))).collect();
        for (id, from, _) in &moving {
            std::fs::rename(self.dir.join(from), self.dir.join(format!("{}/.{id}.moving", io::SHEETS)))?;
        }
        for (id, from, to) in &moving {
            std::fs::create_dir_all(self.dir.join(io::SHEETS))?;
            std::fs::rename(self.dir.join(format!("{}/.{id}.moving", io::SHEETS)), self.dir.join(to))?;
            saved.renamed.push((from.clone(), to.clone()));
        }
        let mut dirty = Vec::new();
        for (id, sheet) in self.sheets.iter_mut() {
            let Some(to) = targets.get(id) else { continue };
            // the same sheet the last save wrote, in the same file: nothing to write
            let unchanged = self.saved.get(id).is_some_and(|s| Arc::ptr_eq(s, sheet)) && self.on_disk.get(id) == Some(to) && sheet.head.number == numbers[id];
            if unchanged {
                continue;
            }
            if sheet.head.number != numbers[id] {
                Arc::make_mut(sheet).head.number = numbers[id];
            }
            dirty.push((*id, to, sheet.clone()));
        }
        let written = sheet_jobs(&dirty, |(id, to, sheet)| {
            let path = self.dir.join(to);
            if let Some((_, text)) = prepared.sheets.get(id).filter(|(source, _)| Arc::ptr_eq(source, sheet)) {
                io::write_if_changed(&path, text)
            } else {
                io::write_if_changed(&path, &io::sheet_text(sheet))
            }
        })?;
        for ((id, to, sheet), changed) in dirty.into_iter().zip(written) {
            if changed {
                saved.written.push(to.clone());
            }
            self.saved.insert(id, sheet);
        }
        for (name, text) in io::project_texts(&self.data).into_iter().rev() {
            if io::write_if_changed(&self.dir.join(name), &text)? {
                saved.written.push(name.to_string());
            }
        }
        if self.data.plant.is_empty() && self.dir.join(io::PLANT).exists() {
            std::fs::remove_file(self.dir.join(io::PLANT))?;
            saved.removed.push(io::PLANT.to_string());
        }
        if self.data.checks.is_empty() && self.dir.join(io::CHECKS).exists() {
            std::fs::remove_file(self.dir.join(io::CHECKS))?;
            saved.removed.push(io::CHECKS.to_string());
        }
        if self.data.objects.trim().is_empty() && self.dir.join(io::OBJECTS).exists() {
            std::fs::remove_file(self.dir.join(io::OBJECTS))?;
            saved.removed.push(io::OBJECTS.to_string());
        }
        // files of sheets that left the book, and old names of renamed read sheets
        let keep: std::collections::BTreeSet<&String> = targets.values().collect();
        if let Ok(rd) = std::fs::read_dir(self.dir.join(io::SHEETS)) {
            let mut gone: Vec<String> = rd.flatten().filter_map(|e| e.file_name().to_str().map(|n| format!("{}/{n}", io::SHEETS))).filter(|n| n.ends_with(".jsonl") && !keep.contains(n)).collect();
            gone.sort();
            for n in gone {
                std::fs::remove_file(self.dir.join(&n))?;
                saved.removed.push(n);
            }
        }
        self.sheets.retain(|id, _| targets.contains_key(id));
        self.saved.retain(|id, _| targets.contains_key(id));
        self.on_disk = targets;
        Ok(saved)
    }
}
