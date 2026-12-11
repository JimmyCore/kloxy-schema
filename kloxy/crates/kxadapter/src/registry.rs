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
}
