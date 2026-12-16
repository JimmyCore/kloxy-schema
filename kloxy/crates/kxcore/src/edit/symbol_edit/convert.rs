//! The command `sym.convert` («Bibliothek umwandeln»): the symbol files of company libraries as definitions.

use super::{guard_library, out, Workspace};
use crate::base::symbols::{company_libraries, library_label};
use crate::commands::CommandOut;
use crate::docs::projdata::company_dir;
use kxadapter::ewf::library::{convert, Converted};
use std::path::PathBuf;

/// The report of one library in words.
fn report(name: &str, c: &Converted) -> String {
    let mut text = format!("{name}: {} Symbole als Definitionen abgelegt, die Symboldateien bleiben.", c.done.len());
    if !c.refused.is_empty() {
        let list: Vec<String> = c.refused.iter().map(|(id, why)| format!("{id} ({why})")).collect();
        text.push_str(&format!(" Nicht umgewandelt, bleiben Symboldateien ({}): {}.", c.refused.len(), list.join("; ")));
    }
    text
}

/// Writes the definitions of the library `lib` (a library folder), else of every library of the company folder, next to
/// the library (`Firma Elektro.ewl` gives `Firma Elektro.kxl`). Returns the report.
pub fn convert_libraries(w: &Workspace, lib: &str) -> Result<String, String> {
    let lib = lib.trim();
    guard_library(w, lib)?;
    let roots: Vec<PathBuf> = if lib.is_empty() {
        company_libraries(&company_dir())
    } else {
        let root = PathBuf::from(lib);
        if !root.join("_index.txt").is_file() {
            return Err(format!("Die Bibliothek {} gibt es nicht.", root.display()));
        }
        vec![root]
    };
    if roots.is_empty() {
        return Err("Keine Firmenbibliothek vorhanden: zuerst ein Symbol speichern oder Symbole einlesen.".into());
    }
    let mut lines = Vec::new();
    for root in &roots {
        let done = convert(root).map_err(|e| format!("{}: {e}", root.display()))?;
        lines.push(report(&library_label(root), &done));
    }
    Ok(lines.join(" "))
}

/// `sym.convert`. `arg`: the library folder (`….ewl`); empty: every library of the company folder.
pub fn convert_command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    match convert_libraries(w, arg.unwrap_or("")) {
        Ok(m) => out(w, true, m),
        Err(e) => out(w, false, e),
    }
}
