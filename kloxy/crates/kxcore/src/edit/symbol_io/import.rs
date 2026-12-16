//! Import: preview with conflicts, then write the chosen symbols into the target library.

use super::export::lib_name;
use super::source::{read_source, ImportSource, Source};
use super::target::{target_of, ImportTarget};
use crate::edit::symbol_edit::{refresh_library, valid_group, SymbolKind};
use crate::workspace::Workspace;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

/// What happens to a symbol.
#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImportAction {
    /// take over: with its own id if that is free, otherwise with the next free number
    Neu,
    /// replace the symbol with the same id
    Ersetzen,
    Ueberspringen,
}

/// One row of the preview.
#[derive(Serialize, Clone, Debug)]
pub struct ImportRow {
    /// Id in the source
    pub id: String,
    pub name: String,
    pub kind: SymbolKind,
    /// Id in the target for the chosen action (empty: skipped)
    pub target_id: String,
    /// The id already exists in the target
    pub conflict: bool,
    /// … and the symbol there is identical
    pub same: bool,
    /// The symbol is already in a loaded library (project symbols)
    pub known: bool,
    pub action: ImportAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportPlan {
    pub rows: Vec<ImportRow>,
    /// Target library (folder)
    pub library: String,
    pub library_name: String,
    /// The target library is newly created
    pub new_library: bool,
    /// Sector in the target (code, name)
    pub sector: (String, String),
    /// Files of the source that are not readable symbols
    pub unreadable: Vec<String>,
}

/// A choice in the preview: id of the source and action.
#[derive(Deserialize, Serialize, Clone, Debug)]
pub struct ImportChoice {
    pub id: String,
    pub action: ImportAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct ImportResult {
    pub library: String,
    /// (id in the source, id in the target)
    pub written: Vec<(String, String)>,
    pub skipped: usize,
    pub message: String,
}

/// Place in the target: sector, group, number.
type Slot = (String, String, String);

/// Preview and writing share this calculation: target id per symbol for the chosen action.
fn plan_rows(w: &mut Workspace, src: &Source, root: &Path, new: bool, target: &ImportTarget, sector: &(String, String), choices: &[ImportChoice]) -> Vec<(ImportRow, Option<Slot>)> {
    let mut taken: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut out = Vec::new();
    let tgroup = target.group.trim().to_string();
    for s in &src.symbols {
        // no own sector (new library): that of the source, each symbol in its own
        let sec = if new { s.sector.0.clone() } else { sector.0.clone() };
        let grp = if tgroup.is_empty() {
            if valid_group(&s.group.0) {
                s.group.0.clone()
            } else {
                "I".into()
            }
        } else {
            tgroup.clone()
        };
        let path_of = |item: &str| root.join(&sec).join(&grp).join(format!("{item}.ews"));
        let conflict = !s.item.is_empty() && path_of(&s.item).is_file();
        let same =
            conflict && std::fs::read(path_of(&s.item)).ok().zip(kxadapter::ewf::renumbered(&s.bytes, &format!("{sec}{grp}{}", s.item)).ok()).is_some_and(|(a, b)| kxadapter::ewf::same_symbol(&a, &b));
        let known = w.doc.book.find(&s.id).is_some();
        let default = if same { ImportAction::Ueberspringen } else { ImportAction::Neu };
        let action = choices.iter().find(|c| c.id == s.id).map(|c| c.action).unwrap_or(default);
        let key = format!("{sec}/{grp}");
        let item = match action {
            ImportAction::Ueberspringen => None,
            ImportAction::Ersetzen if conflict => Some(s.item.clone()),
            _ if !s.item.is_empty() && !conflict && !taken.get(&key).is_some_and(|t| t.contains(&s.item)) => Some(s.item.clone()),
            _ => Some(kxadapter::ewf::library::free_item(root, &sec, &grp, taken.get(&key).map(|v| v.as_slice()).unwrap_or(&[]))),
        };
        if let Some(i) = &item {
            taken.entry(key).or_default().push(i.clone());
        }
        let target_id = item.as_ref().map(|i| format!("{sec}{grp}{i}")).unwrap_or_default();
        let row = ImportRow { id: s.id.clone(), name: s.name.clone(), kind: s.kind.clone(), target_id, conflict, same, known, action };
        out.push((row, item.map(|i| (sec.clone(), grp.clone(), i))));
    }
    out
}

/// Preview: what would go where and where there are conflicts. Writes nothing.
pub fn import_preview(w: &mut Workspace, source: &ImportSource, target: &ImportTarget) -> Result<ImportPlan, String> {
    if !target.group.trim().is_empty() && !valid_group(target.group.trim()) {
        return Err(format!("Gruppe „{}“: ein bis drei Grossbuchstaben oder Ziffern.", target.group.trim()));
    }
    let src = read_source(w, source)?;
    if src.symbols.is_empty() {
        return Err(if src.unreadable.is_empty() { "Die Quelle enthält keine Symbole.".into() } else { format!("Keine lesbaren Symbole ({} Dateien unlesbar).", src.unreadable.len()) });
    }
    let (root, new, sector) = target_of(target, &src)?;
    let rows = plan_rows(w, &src, &root, new, target, &sector, &[]).into_iter().map(|r| r.0).collect();
    Ok(ImportPlan { rows, library_name: lib_name(&root), library: root.display().to_string(), new_library: new, sector, unreadable: src.unreadable })
}

/// Writes the symbols after the preview; `choices` override the proposed action per symbol.
pub fn import_apply(w: &mut Workspace, source: &ImportSource, target: &ImportTarget, choices: &[ImportChoice]) -> Result<ImportResult, String> {
    let src = read_source(w, source)?;
    let (root, new, sector) = target_of(target, &src)?;
    let rows = plan_rows(w, &src, &root, new, target, &sector, choices);
    let mut written = Vec::new();
    let mut skipped = 0;
    for ((row, place), s) in rows.into_iter().zip(src.symbols.iter()) {
        let Some((sec, grp, item)) = place else {
            skipped += 1;
            continue;
        };
        let sec_name = if new && sec == s.sector.0 && !s.sector.1.is_empty() { s.sector.1.clone() } else { sector.1.clone() };
        let grp_name = if target.group.trim().is_empty() {
            if s.group.1.is_empty() {
                grp.clone()
            } else {
                s.group.1.clone()
            }
        } else if target.group_name.trim().is_empty() {
            grp.clone()
        } else {
            target.group_name.trim().to_string()
        };
        let id = kxadapter::ewf::library::put_symbol_file(&root, (&sec, &sec_name), (&grp, &grp_name), &item, &s.bytes).map_err(|e| format!("{} nicht schreibbar: {e}", row.id))?;
        written.push((row.id, id));
    }
    if !written.is_empty() {
        // a library with definitions keeps them current; a symbol the model has no place for stays a symbol file
        let ids: Vec<String> = written.iter().map(|(_, id)| id.clone()).collect();
        let _ = kxadapter::ewf::library::sync(&root, &ids, false);
        refresh_library(w, &root);
    }
    let name = lib_name(&root);
    let renamed = written.iter().filter(|(a, b)| a != b).count();
    let mut message = format!("{} Symbole nach {name} übernommen", written.len());
    if renamed > 0 {
        message.push_str(&format!(", {renamed} mit neuer Nummer"));
    }
    if skipped > 0 {
        message.push_str(&format!(", {skipped} übersprungen"));
    }
    message.push('.');
    Ok(ImportResult { library: root.display().to_string(), written, skipped, message })
}
