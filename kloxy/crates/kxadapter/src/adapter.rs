//! The interface of a project format: what it is, what it can hold, how a file becomes a kloxy project and back.

use kxkxp::file::{ProjectData, SheetFile};
use std::path::{Path, PathBuf};

/// Name and file extension of a format.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Format {
    pub name: &'static str,
    /// without the dot, lower case
    pub extension: &'static str,
}

/// A kind of data a project can hold. What a format cannot hold is lost when a project is written into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Capability {
    Sheets,
    /// the device register: devices and their placements
    Devices,
    /// the definitions of the symbols in use
    Symbols,
    Forms,
    /// the project texts the forms show
    ProjectTexts,
    TagRules,
    /// path tags and their rule
    PathTags,
    /// named potentials that do not follow from the interruption points of a net
    Potentials,
    /// attributes of devices and placements that only kloxy keeps
    Attributes,
    /// the building structure (levels)
    Levels,
}

/// What a conversion did and what it could not carry over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Report {
    pub sheets: usize,
    pub elements: usize,
    pub devices: usize,
    pub symbols: usize,
    /// potentials named in the project (most follow from the interruption points and are not stored)
    pub potentials: usize,
    /// what was lost or only estimated, one German line each
    pub notes: Vec<String>,
}

/// A project in the kloxy format, not yet on disk.
#[derive(Clone, Debug)]
pub struct Converted {
    pub data: ProjectData,
    pub sheets: Vec<SheetFile>,
    pub report: Report,
}

/// What a format needs besides the project to write one: an existing project of that format to take the header data
/// from, and the form the sheets come from.
#[derive(Clone, Debug, Default)]
pub struct Basis {
    pub template: Option<PathBuf>,
    pub form: Option<PathBuf>,
}

/// A project format that can be read into a kloxy project and written from one.
pub trait Adapter: Send + Sync {
    fn format(&self) -> Format;

    /// What the format can hold; everything else of a kloxy project is lost on writing.
    fn holds(&self) -> &'static [Capability];

    /// The file at `path` as a kloxy project; the report names what was estimated.
    fn read(&self, path: &Path) -> Result<Converted, String>;

    /// Writes the project as a new file at `target`; the report names what the format could not keep.
    fn write(&self, data: &ProjectData, sheets: &[SheetFile], target: &Path, basis: &Basis) -> Result<Report, String>;

    /// Is `path` a file of this format?
    fn reads(&self, path: &Path) -> bool {
        path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case(self.format().extension))
    }
}
