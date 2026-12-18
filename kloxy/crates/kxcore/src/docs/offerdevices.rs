//! The devices of every schematic of the open project, for what an offer counts. The open schematic is read as it is
//! now; the others are read from their files once and again when a file changes.

use crate::workspace::Document;
use kxdocs::offers::SchematicDevices;
use kxmodel::edit::Book;
use kxmodel::Devices;
use kxproject::SchematicFormat;
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

/// A schematic of the project read from its file: the signature of the files then, and its devices.
pub(crate) type SideDevices = (u128, Arc<Devices>);

/// Changes when a file of the schematic at `path` changes; 0 when there is none.
fn signature(path: &Path) -> u128 {
    fn stamp(p: &Path) -> u128 {
        std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0)
    }
    fn newest(p: &Path, depth: usize) -> u128 {
        let own = stamp(p);
        if depth == 0 || !p.is_dir() {
            return own;
        }
        std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| newest(&e.path(), depth - 1)).fold(own, u128::max)
    }
    if path.exists() {
        newest(path, 3).max(1)
    } else {
        0
    }
}

fn load(path: &Path, format: SchematicFormat) -> Result<Arc<Devices>, String> {
    match format {
        SchematicFormat::Ewf => kxadapter::ewf::devices_of(path),
        SchematicFormat::Kloxy => Ok(Book::devices(&kxadapter::native::open_kxs(path, None)?)),
    }
}

impl Document {
    /// The devices of the open schematic and of the other schematics of its project, each with its schematic in the
    /// project, and a note for each that could not be read.
    pub(crate) fn project_devices(&mut self) -> (Vec<SchematicDevices>, Vec<String>) {
        let open = self.project.as_ref().map(|l| l.schematic);
        let mut devices: Vec<SchematicDevices> = Vec::new();
        if self.book().is_some() {
            let current = match &self.lists.offer_devices {
                Some((gen, d)) if *gen == self.gen => d.clone(),
                _ => {
                    let d = self.devices();
                    self.lists.offer_devices = Some((self.gen, d.clone()));
                    d
                }
            };
            devices.push((open, current));
        }
        let mut notes = Vec::new();
        let Some(link) = &self.project else {
            self.side_devices.clear();
            return (devices, notes);
        };
        let dir = link.file.parent().unwrap_or(Path::new(".")).to_path_buf();
        let others: Vec<_> = link.project.objects().schematics.iter().filter(|(id, _)| *id != link.schematic).map(|(id, s)| (id, s.name.clone(), dir.join(s.file()), s.format)).collect();
        // Rebuild the cache membership as we visit the book. Removed and missing drawings
        // must not retain their device registers or reappear after a failed reload.
        let mut previous = std::mem::take(&mut self.side_devices);
        for (id, name, path, format) in others {
            let sig = signature(&path);
            if sig == 0 {
                notes.push(format!("Das Schema «{name}» fehlt ({}): seine Geräte sind nicht gezählt.", path.display()));
                continue;
            }
            let cached = previous.remove(&path).filter(|(s, _)| *s == sig);
            match cached.map_or_else(|| load(&path, format), |(_, devices)| Ok(devices)) {
                Ok(d) => {
                    self.side_devices.insert(path, (sig, d.clone()));
                    devices.push((Some(id), d));
                }
                Err(e) => notes.push(format!("Das Schema «{name}» liess sich nicht lesen ({e}): seine Geräte sind nicht gezählt.")),
            }
        }
        (devices, notes)
    }
}
