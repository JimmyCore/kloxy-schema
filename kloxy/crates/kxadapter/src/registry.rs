//! The adapters known to the program and the lookup of the one for a file.

use crate::adapter::Adapter;
use crate::ewf::EwfAdapter;
use std::path::Path;

/// The adapters, searched in the order they were added.
#[derive(Default)]
pub struct Registry {
    adapters: Vec<Box<dyn Adapter>>,
}

impl Registry {
    pub fn new() -> Self {
        Registry::default()
    }

    /// Every adapter the program ships with.
    pub fn standard() -> Self {
        Registry::new().with(EwfAdapter)
    }

    pub fn with(mut self, adapter: impl Adapter + 'static) -> Self {
        self.adapters.push(Box::new(adapter));
        self
    }

    pub fn all(&self) -> impl Iterator<Item = &dyn Adapter> {
        self.adapters.iter().map(|a| a.as_ref())
    }

    /// The adapter that reads `path`, `None` for an unknown format.
    pub fn find(&self, path: &Path) -> Option<&dyn Adapter> {
        self.all().find(|a| a.reads(path))
    }

    fn adapter(&self, path: &Path) -> Result<&dyn Adapter, String> {
        self.find(path).ok_or_else(|| format!("Unbekanntes Schemaformat: {}", path.display()))
    }

    /// Import into a fresh native folder, preserving the adapter's conversion report.
    pub fn import(&self, source: &Path, target: &Path) -> Result<crate::Report, String> {
        if target.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", target.display()));
        }
        let converted = self.adapter(source)?.read(source)?;
        // Reject a partial or ambiguous conversion before reserving a project directory.
        let mut expected = std::collections::BTreeMap::new();
        let mut numbers = std::collections::BTreeSet::new();
        for sheet in &converted.data.project.sheets {
            if expected.insert(sheet.id, sheet.number).is_some() || !numbers.insert(sheet.number) {
                return Err("Doppelte Blattkennung oder Blattnummer.".into());
            }
        }
        for sheet in &converted.sheets {
            if expected.remove(&sheet.head.id) != Some(sheet.head.number) {
                return Err(format!("Abweichendes Blatt {}.", sheet.head.number));
            }
        }
        if !expected.is_empty() {
            return Err("Unvollständiges Projekt. Blätter fehlen.".into());
        }
        publish_import(target, |staged| {
            let mut folder = kxkxp::Folder::create(staged, converted.data);
            for sheet in converted.sheets {
                folder.put_sheet(sheet);
            }
            folder.save().map_err(|e| e.to_string())?;
            Ok(converted.report)
        })
    }

    /// Export into a new file only. A failed conversion must leave existing drawings alone.
    pub fn export(&self, folder: &mut kxkxp::Folder, target: &Path, basis: &crate::Basis) -> Result<crate::Report, String> {
        let adapter = self.adapter(target)?;
        if target.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", target.display()));
        }
        let ids: Vec<_> = folder.data.project.sheets.iter().map(|s| s.id).collect();
        let sheets = ids.into_iter().map(|id| folder.read(id).cloned().map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        adapter.write(&folder.data, &sheets, target, basis)
    }
}

/// Write a new native folder beside its destination and expose it only after all files are complete.
/// The writer must close every handle before returning and cannot retain staged paths.
pub fn publish_import<T>(target: &Path, write: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    stage_import(target, true, write)
}

/// Run a complete native build privately. Preview discards even a successful build.
pub fn stage_import<T>(target: &Path, publish: bool, write: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let parent = target.parent().ok_or("Projektordner fehlt.")?;
    let staged = loop {
        let path = parent.join(format!(".kloxy-import-{}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
        match std::fs::create_dir(&path) {
            Ok(()) => break path,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    };
    let result = write(&staged).and_then(|value| {
        if publish {
            publish_folder(target, || std::fs::rename(&staged, target))?;
        } else {
            std::fs::remove_dir_all(&staged).map_err(|e| e.to_string())?;
        }
        Ok(value)
    });
    if result.is_err() {
        let _ = std::fs::remove_dir_all(staged);
    }
    result
}

// Windows can temporarily deny a directory rename while another process inspects a new file.
// Only retry publication. Never rerun the conversion or replace a competing import.
fn publish_folder(target: &Path, mut rename: impl FnMut() -> std::io::Result<()>) -> Result<(), String> {
    let mut delays = [10, 20, 40, 80, 160, 320].into_iter();
    loop {
        if target.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", target.display()));
        }
        let Err(error) = rename() else { return Ok(()) };
        if cfg!(windows) && matches!(error.raw_os_error(), Some(5 | 32 | 33)) {
            if let Some(ms) = delays.next() {
                std::thread::sleep(std::time::Duration::from_millis(ms));
                continue;
            }
        }
        return Err(format!("Import nach {} fehlgeschlagen: {error}", target.display()));
    }
}

#[cfg(windows)]
#[test]
fn transient_lock_retries_only_publication_and_respects_new_targets() {
    let dir = kxtest::Temp::new("import-lock");
    let target = dir.path().join("drawing.kxs");
    let mut calls = 0;
    publish_folder(&target, || {
        calls += 1;
        if calls == 1 {
            return Err(std::io::Error::from_raw_os_error(5));
        }
        Ok(())
    })
    .unwrap();
    assert_eq!(calls, 2);
    assert!(publish_folder(&target, || {
        std::fs::create_dir(&target)?;
        Err(std::io::Error::from_raw_os_error(32))
    })
    .is_err());
    assert!(target.is_dir());
}

#[test]
fn failed_import_never_publishes_partial_sheets() {
    let dir = kxtest::Temp::new("failed-import");
    let target = dir.path().join("drawing.kxs");
    let failed = publish_import(&target, |path| {
        std::fs::write(path.join("first"), b"partial").unwrap();
        Err::<(), _>("interrupted".into())
    });
    assert!(failed.is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 0);
    assert!(publish_import(&target, |_| {
        std::fs::write(&target, b"other").unwrap();
        Ok(())
    })
    .is_err());
    assert_eq!(std::fs::read(&target).unwrap(), b"other");
}
