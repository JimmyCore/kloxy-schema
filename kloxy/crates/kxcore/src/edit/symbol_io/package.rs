//! The package format: file extension, manifest name and the table of contents stored in `_kloxy.json`.

use kxmodel::{Family, Role};
use serde::{Deserialize, Serialize};

/// File extension of symbol packages.
pub const PACKAGE_EXT: &str = "kloxysym";
pub(super) const MANIFEST: &str = "_kloxy.json";

/// One symbol in the package (`_kloxy.json`).
#[derive(Deserialize, Serialize, Clone, Debug, PartialEq)]
pub struct PackedSymbol {
    pub id: String,
    pub name: String,
    /// what the symbol is: role in its device and family (older packages do not say)
    #[serde(default)]
    pub role: Role,
    #[serde(default)]
    pub family: Family,
    /// Path in the package (`Firma Elektro.ewl/FE/K/001.ews`)
    pub file: String,
    /// CRC-32 of the file (hex)
    pub crc: String,
    /// Pins: name and point relative to the insertion point
    pub pins: Vec<(String, [f64; 2])>,
}

/// Table of contents of a package.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct PackageManifest {
    pub format: String,
    pub version: u32,
    /// Name of the library the symbols come from
    pub library: String,
    pub program: String,
    pub symbols: Vec<PackedSymbol>,
}
