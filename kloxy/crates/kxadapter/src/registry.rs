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
        let converted = self.adapter(source)?.read(source)?;
        std::fs::create_dir(target).map_err(|e| format!("{}: {e}", target.display()))?;
        let mut folder = kxkxp::Folder::create(target, converted.data);
        for sheet in converted.sheets {
            folder.put_sheet(sheet);
        }
        folder.save().map_err(|e| e.to_string())?;
        Ok(converted.report)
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
