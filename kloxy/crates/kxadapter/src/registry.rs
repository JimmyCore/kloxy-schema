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
        self.import_reviewed(source, target, |_, _| Ok(()))
    }

    pub fn import_reviewed(&self, source: &Path, target: &Path, review: impl FnOnce(&[crate::Capability], &crate::Report) -> Result<(), String>) -> Result<crate::Report, String> {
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
            review(self.adapter(source)?.holds(), &converted.report)?;
            Ok(converted.report)
        })
    }

    /// Export into a new file only. A failed conversion must leave existing drawings alone.
    pub fn export(&self, folder: &mut kxkxp::Folder, target: &Path, basis: &crate::Basis) -> Result<crate::Report, String> {
        self.export_reviewed(folder, target, basis, |_, _| Ok(()))
    }

    /// Review the report for the exact converted file before making it visible.
    /// A refusal discards the staged conversion and preserves the original.
    pub fn export_reviewed(
        &self,
        folder: &mut kxkxp::Folder,
        target: &Path,
        basis: &crate::Basis,
        review: impl FnOnce(&[crate::Capability], &crate::Report) -> Result<(), String>,
    ) -> Result<crate::Report, String> {
        let adapter = self.adapter(target)?;
        if target.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", target.display()));
        }
        let ids: Vec<_> = folder.data.project.sheets.iter().map(|s| s.id).collect();
        let sheets = ids.into_iter().map(|id| folder.read(id).cloned().map_err(|e| e.to_string())).collect::<Result<Vec<_>, _>>()?;
        let name = target.file_name().ok_or("Dateiname fehlt.")?;
        let stage = Stage::new(target)?;
        let file = stage.path.join(name);
        let report = adapter.write(&folder.data, &sheets, &file, basis)?;
        let kind = file.symlink_metadata().map_err(|e| e.to_string())?.file_type();
        if !kind.is_file() && !kind.is_dir() {
            return Err("Exportdatei fehlt.".into());
        }
        review(adapter.holds(), &report)?;
        if kind.is_dir() {
            publish_folder(target, || Ok(()), || std::fs::rename(&file, target))?;
        } else {
            // A hard link creates the destination atomically and never replaces a competing file.
            std::fs::hard_link(&file, target).map_err(|e| e.to_string())?;
        }
        Ok(report)
    }
}

/// Write a new native folder beside its destination and expose it only after all files are complete.
/// The writer must close every handle before returning and cannot retain staged paths.
pub fn publish_import<T>(target: &Path, write: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    stage_import(target, true, write)
}

/// Run a complete native build privately. Preview discards even a successful build.
pub fn stage_import<T>(target: &Path, publish: bool, write: impl FnOnce(&Path) -> Result<T, String>) -> Result<T, String> {
    stage_import_guarded(target, publish, write, || Ok(()))
}

/// Revalidate authority and inputs immediately before each attempt to publish.
pub fn stage_import_guarded<T>(target: &Path, publish: bool, write: impl FnOnce(&Path) -> Result<T, String>, mut validate: impl FnMut() -> Result<(), String>) -> Result<T, String> {
    let stage = Stage::new(target)?;
    let value = write(&stage.path)?;
    if publish {
        publish_folder(target, validate, || std::fs::rename(&stage.path, target))?;
        stage.disarm();
    } else {
        validate()?;
        std::fs::remove_dir_all(&stage.path).map_err(|e| e.to_string())?;
        stage.disarm();
    }
    Ok(value)
}

struct Stage {
    path: std::path::PathBuf,
    cleanup: bool,
}

impl Stage {
    fn new(target: &Path) -> Result<Self, String> {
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
        Ok(Self { path: staged, cleanup: true })
    }
    fn disarm(mut self) {
        self.cleanup = false;
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        if self.cleanup {
            let _ = std::fs::remove_dir_all(&self.path);
        }
    }
}

// Windows can temporarily deny a directory rename while another process inspects a new file.
// Only retry publication. Never rerun the conversion or replace a competing import.
fn publish_folder(target: &Path, mut validate: impl FnMut() -> Result<(), String>, mut rename: impl FnMut() -> std::io::Result<()>) -> Result<(), String> {
    let mut delays = [10, 20, 40, 80, 160, 320].into_iter();
    loop {
        if target.try_exists().map_err(|e| e.to_string())? {
            return Err(format!("{} gibt es schon.", target.display()));
        }
        validate()?;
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
    publish_folder(
        &target,
        || Ok(()),
        || {
            calls += 1;
            if calls == 1 {
                return Err(std::io::Error::from_raw_os_error(5));
            }
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(calls, 2);
    let mut attempts = 0;
    let mut valid = true;
    let result = publish_folder(
        &target,
        || {
            if !valid {
                return Err("revoked".into());
            }
            valid = false;
            Ok(())
        },
        || {
            attempts += 1;
            Err(std::io::Error::from_raw_os_error(32))
        },
    );
    assert_eq!(result.unwrap_err(), "revoked");
    assert_eq!(attempts, 1);
    assert!(publish_folder(
        &target,
        || Ok(()),
        || {
            std::fs::create_dir(&target)?;
            Err(std::io::Error::from_raw_os_error(32))
        }
    )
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
