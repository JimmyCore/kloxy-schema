//! Symbol editor (`sym.edit`): save the selection of a page as a symbol into the company library, change the data of a
//! symbol (name, group, kind, pins), delete a symbol from the library. It works on symbol definitions
//! (`kxmodel::symbol`); the library files are read and written by `kxadapter`. The window's canvas (shapes, pin points
//! with the pointer) reads the drawing with [`symbol_draw`] and writes it back as `draw` (list of [`DrawShape`]) in
//! `SaveInput` and `EditInput`; the command `sym.edit` itself does not draw.
//!
//! * It writes only into the company library `<Firma>/Symbole/Firma HLK.ewl` (created on the first save) or into the
//!   one named explicitly (`bibliothek=<Ordner.ewl>`, as the tests do). The base libraries are read only; a symbol
//!   from them is taken over as a copy into the company library (`quelle=<id>`).
//! * Source of a new symbol: a selected device (its drawing, fields and pins), else the selected shapes of the page
//!   (line, rectangle, oval, polygon, text). The anchor (insertion point) is at the top middle (`anker=oben`) or in
//!   the middle of the selection (`anker=mitte`).
//! * The symbol gets the id sector + group + running number from 101 (`FHB101`); existing devices in the schematic
//!   do not change (swap with `mod.swap`).
//!
//! Command `sym.edit`, parameters `key=value` separated by `;` (see [`command`]). Does not change the schematic.

use crate::base::args::{get, parse_args, yes};
use crate::base::symbols::library_paths;
use crate::commands::CommandOut;
use crate::docs::projdata::company_dir;
use crate::out::out_plain as out;
use crate::workspace::Workspace;
use kxmodel::library::{groups_of, Library};
use kxmodel::symbol::{Graphic, Lettering, Look, SymbolDefinition, SymbolPin, TextField};
use kxmodel::{Family, Field, Role};
use kxsdk::api::library::field::{create_company_library, LIB_NAME, SECTOR};
use kxsdk::api::principle::ports::PortTable;
use kxsdk::api::symbols::kinds::{self, KINDS};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

mod change;
mod check;
mod command;
mod convert;
mod overview;
mod save;

pub use crate::edit::symbol_draw::*;
pub use change::*;
pub use check::*;
pub use command::*;
pub use convert::*;
pub use overview::*;
pub use save::*;

/// What a symbol is: its role in its device and its family.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct SymbolKind {
    pub role: Role,
    pub family: Family,
}

impl SymbolKind {
    pub fn of(def: &SymbolDefinition) -> SymbolKind {
        SymbolKind { role: def.role, family: def.family.clone() }
    }

    /// A kind of the editor's table by its key (`geraet`, `klemme.erste` …), with the code letter for a device.
    pub fn named(key: &str, letter: &str) -> Result<SymbolKind, String> {
        let d = kinds::def_of(key.trim()).ok_or_else(|| format!("Art „{key}“ gibt es nicht: {}.", KINDS.iter().map(|k| k.key).collect::<Vec<_>>().join(", ")))?;
        Ok(SymbolKind { role: d.role, family: d.family_with(letter) })
    }

    /// The device symbol without a choice of the user: main symbol of the family `Ger_B`.
    pub fn device() -> SymbolKind {
        SymbolKind { role: Role::Main, family: Family::new("Ger_B") }
    }

    fn set(&self, def: &mut SymbolDefinition) {
        def.role = self.role;
        def.family = Family::new(self.family.as_str().trim());
    }
}

/// A kind for the window (table `kxsdk::api::symbols::kinds`).
#[derive(Serialize, Clone, Debug)]
pub struct KindRow {
    pub key: String,
    pub label: String,
    pub role: Role,
    /// family, `*` = code letter
    pub family: String,
    pub letter: String,
    pub letter_free: bool,
    pub fields: Vec<Field>,
    pub pins_min: usize,
    pub pins_max: Option<usize>,
}

/// The kinds of the editor.
pub fn kind_rows() -> Vec<KindRow> {
    KINDS
        .iter()
        .map(|d| KindRow {
            key: d.key.into(),
            label: d.label.into(),
            role: d.role,
            family: d.family.into(),
            letter: d.letter.into(),
            letter_free: d.letter_free(),
            fields: d.fields.to_vec(),
            pins_min: d.pins.0,
            pins_max: d.pins.1,
        })
        .collect()
}

/// The company library: `<Firma>/Symbole/Firma HLK.ewl`.
pub fn company_library() -> PathBuf {
    company_dir().join("Symbole").join(format!("{LIB_NAME}.ewl"))
}

pub(crate) fn same_path(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// Library that is written to: the named one, else the company's.
fn target_library(lib: Option<&str>) -> PathBuf {
    lib.map(str::trim).filter(|l| !l.is_empty()).map(PathBuf::from).unwrap_or_else(company_library)
}

/// Path check for an explicitly named library (applies only to AI calls).
pub(crate) fn guard_library(w: &Workspace, lib: &str) -> Result<(), String> {
    let l = lib.trim();
    if l.is_empty() {
        return Ok(());
    }
    crate::docs::projdata::path_guard(w, l)
}

/// Creates the company library when it is missing; another named one must already exist.
fn ensure_library(root: &Path) -> Result<(), String> {
    if root.join("_index.txt").is_file() {
        return Ok(());
    }
    if same_path(root, &company_library()) {
        create_company_library(&company_dir(), kxadapter::ewf::write_library).map(|_| ()).map_err(|e| format!("Firmenbibliothek konnte nicht angelegt werden: {e}"))
    } else {
        Err(format!("Die Bibliothek {} gibt es nicht.", root.display()))
    }
}

/// Sector symbols go into: the company's ("FH"), else the library's first.
fn sector_of(root: &Path) -> Result<(String, String), String> {
    let lib = Library::open(root);
    if let Some(s) = lib.sectors.iter().find(|s| s.code == SECTOR.0) {
        return Ok((s.code.clone(), s.name.clone()));
    }
    // a sector without symbols counts too (`Library::open` does not open groups without files)
    if root.join(SECTOR.0).is_dir() {
        return Ok((SECTOR.0.into(), SECTOR.1.into()));
    }
    lib.sectors.first().map(|s| (s.code.clone(), s.name.clone())).ok_or_else(|| format!("Die Bibliothek {} hat keinen Sektor.", root.display()))
}

/// The pins of a symbol for the window, each with its number in the symbol.
pub(crate) fn pin_inputs(def: &SymbolDefinition) -> Vec<PinInput> {
    def.pins.iter().enumerate().map(|(k, p)| PinInput { name: p.name.clone(), x: p.at[0], y: p.at[1], src: Some(k) }).collect()
}

/// `FHB101` → (group `B`, number `101`) when the id belongs to the sector.
fn split_id(sector: &str, id: &str) -> Option<(String, String)> {
    let rest = id.strip_prefix(sector)?;
    (rest.len() >= 4 && rest.is_char_boundary(rest.len() - 3)).then(|| (rest[..rest.len() - 3].to_string(), rest[rest.len() - 3..].to_string()))
}
