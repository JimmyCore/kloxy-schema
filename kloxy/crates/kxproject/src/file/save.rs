//! A loaded revision belongs to one editor copy. Keep it outside project equality and JSON.
use sha2::{Digest, Sha256};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicU64, Ordering},
    Mutex,
};

#[derive(Debug, Default)]
pub(crate) struct Revision(Mutex<Option<(PathBuf, [u8; 32])>>);

impl Clone for Revision {
    fn clone(&self) -> Self {
        Self(Mutex::new(self.0.lock().unwrap().clone()))
    }
}

impl PartialEq for Revision {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Revision {
    pub(super) fn loaded(path: &Path, text: &str) -> io::Result<Self> {
        Ok(Self(Mutex::new(Some((path.canonicalize()?, Sha256::digest(text).into())))))
    }

    pub(super) fn remove(&self, path: &Path) -> io::Result<()> {
        let mut last = self.0.lock().unwrap();
        let path = std::path::absolute(path)?;
        let _lock = writer_lock(&path)?;
        let current = path.canonicalize()?;
        let actual = Sha256::digest(fs::read(&path)?).into();
        if last.as_ref() != Some(&(current, actual)) {
            return Err(conflict());
        }
        fs::remove_file(path)?;
        *last = None;
        Ok(())
    }

    pub(super) fn write(&self, path: &Path, text: &str) -> io::Result<()> {
        let mut last = self.0.lock().unwrap();
        let path = std::path::absolute(path)?;
        let _lock = writer_lock(&path)?;
        let digest: [u8; 32] = Sha256::digest(text).into();
        let target = path.parent().ok_or(io::ErrorKind::InvalidInput)?.canonicalize()?.join(path.file_name().ok_or(io::ErrorKind::InvalidInput)?);
        match fs::read(&path) {
            Ok(bytes) => {
                let current = path.canonicalize()?;
                let actual: [u8; 32] = Sha256::digest(&bytes).into();
                if actual == digest {
                    *last = Some((current, digest));
                    return Ok(());
                }
                if last.as_ref() != Some(&(current, actual)) {
                    return Err(conflict());
                }
            }
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                if last.as_ref().is_some_and(|(file, _)| file == &target) {
                    return Err(conflict());
                }
            }
            Err(e) => return Err(e),
        }
        replace(&path, text)?;
        *last = Some((target, digest));
        Ok(())
    }
}

fn conflict() -> io::Error {
    io::Error::other("Projektdatei wurde extern geändert. Bitte neu öffnen.")
}

// Windows removes the exclusive handle's file even when the writer is interrupted.
#[cfg(windows)]
fn writer_lock(path: &Path) -> io::Result<File> {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE_ON_CLOSE: u32 = 0x04000000;
    File::options().write(true).create_new(true).share_mode(0).custom_flags(DELETE_ON_CLOSE).open(path.with_added_extension("lock"))
}

#[cfg(not(windows))]
fn writer_lock(path: &Path) -> io::Result<File> {
    let directory = File::open(path.parent().ok_or(io::ErrorKind::InvalidInput)?)?;
    directory.try_lock()?;
    Ok(directory)
}

fn replace(path: &Path, text: &str) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let (tmp, mut file) = loop {
        let tmp = path.with_added_extension(format!("{}-{}.tmp~", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        match File::create_new(&tmp) {
            Ok(file) => break (tmp, file),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let result = file.write_all(text.as_bytes()).and_then(|_| file.sync_all());
    drop(file);
    let result = result.and_then(|_| fs::rename(&tmp, path));
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    }
    result
}
