//! Makros und eigene Netze der Firma verwalten: speichern (`insert.macro.save`), auflisten, löschen.
//!
//! Ein Makro ist die gewählte Auswahl als `.ewd` im Ordner `<Firma>/Makros`, ein eigenes Netz das Blatt ohne Formular
//! (oder die Auswahl) im Ordner `<Firma>/Netze`. Das Speichern selbst macht `insert::save_objects` (das Schema bleibt
//! unverändert, es gibt keinen Rückgängig-Schritt); eingefügt werden beide mit `insert.macro` und `insert.net`.
//! Jede Funktion nimmt die Ordner entgegen, die Tests schreiben nur in Temp-Ordner.

use crate::base::args::parse_args;
use crate::commands::CommandOut;
use crate::draw::insert::{ewd_files, macro_dir, net_dir, save_objects_with};
use crate::out::{no, ok};
use crate::workspace::Workspace;
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Ein gespeichertes Makro oder Netz.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct MacroInfo {
    /// Name ohne Endung
    pub name: String,
    /// `makro` oder `netz`
    pub kind: &'static str,
    pub file: String,
    pub bytes: u64,
}

fn list_in(dir: &Path, kind: &'static str) -> Vec<MacroInfo> {
    ewd_files(dir)
        .into_iter()
        .filter_map(|p| {
            let name = p.file_stem()?.to_string_lossy().to_string();
            let bytes = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
            Some(MacroInfo { name, kind, file: p.display().to_string(), bytes })
        })
        .collect()
}

/// Makros und Netze der Firma (`macros`, `nets`: Ordner; Vorgabe die Firmenordner).
pub fn macro_list(macros: Option<&Path>, nets: Option<&Path>) -> Vec<MacroInfo> {
    let mut v = list_in(&macros.map(Path::to_path_buf).unwrap_or_else(macro_dir), "makro");
    v.extend(list_in(&nets.map(Path::to_path_buf).unwrap_or_else(net_dir), "netz"));
    v
}

fn dir_of(kind: &str, macros: Option<&Path>, nets: Option<&Path>) -> Result<PathBuf, String> {
    match kind.trim().to_lowercase().as_str() {
        "makro" | "macro" | "" => Ok(macros.map(Path::to_path_buf).unwrap_or_else(macro_dir)),
        "netz" | "net" => Ok(nets.map(Path::to_path_buf).unwrap_or_else(net_dir)),
        other => Err(format!("Art „{other}“ gibt es nicht: makro oder netz.")),
    }
}

/// Makro oder Netz löschen. Nur Dateien, die in der Liste des Ordners stehen (kein Pfad im Namen).
pub fn macro_delete(kind: &str, name: &str, macros: Option<&Path>, nets: Option<&Path>) -> Result<String, String> {
    let dir = dir_of(kind, macros, nets)?;
    let name = name.trim();
    let hit = ewd_files(&dir).into_iter().find(|p| p.file_stem().map(|s| s.to_string_lossy() == name).unwrap_or(false)).ok_or_else(|| format!("„{name}“ gibt es nicht."))?;
    std::fs::remove_file(&hit).map_err(|e| format!("{}: {e}", hit.display()))?;
    Ok(format!("„{name}“ gelöscht."))
}

/// Auswahl als Makro (`kind` = `makro`) oder Blatt/Auswahl als Netz (`netz`) speichern. Das Schema bleibt unverändert.
pub fn macro_save(w: &mut Workspace, kind: &str, name: &str, macros: Option<&Path>, nets: Option<&Path>) -> CommandOut {
    macro_save_with(w, kind, name, macros, nets, false)
}

/// Wie [`macro_save`]; `overwrite`: ein gleichnamiges Makro oder Netz wird ersetzt (sonst abgelehnt).
pub fn macro_save_with(w: &mut Workspace, kind: &str, name: &str, macros: Option<&Path>, nets: Option<&Path>, overwrite: bool) -> CommandOut {
    let netz = matches!(kind.trim().to_lowercase().as_str(), "netz" | "net");
    match dir_of(kind, macros, nets) {
        Ok(dir) => save_objects_with(w, &dir, name, netz, overwrite),
        Err(e) => no(w, e),
    }
}

/// `insert.macro.save`: `name=<Name>;art=makro|netz` (Ordner: `ordner=<Pfad>`). Speichert die Auswahl, bei einem Netz ohne
/// Auswahl das ganze Blatt ohne Formular. `loeschen=<Name>` löscht ein Makro (mit `art=`).
pub fn command(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let get = |keys: &[&str]| args.iter().find(|(k, _)| keys.contains(&k.as_str())).map(|(_, v)| v.clone());
    let kind = get(&["art", "kind"]).unwrap_or_else(|| "makro".into());
    let folder = get(&["ordner", "dir"]).map(PathBuf::from);
    let (macros, nets) = match kind.trim().to_lowercase().as_str() {
        "netz" | "net" => (None, folder.as_deref()),
        _ => (folder.as_deref(), None),
    };
    let fail = |w: &Workspace, m: String| no(w, m);
    if let Some(name) = get(&["loeschen", "löschen", "delete"]) {
        return match macro_delete(&kind, &name, macros, nets) {
            Ok(m) => ok(w, m, vec![]),
            Err(e) => fail(w, e),
        };
    }
    let Some(name) = get(&["name"]).or_else(|| args.iter().find(|(k, _)| k.is_empty()).map(|(_, v)| v.clone())) else { return fail(w, "Kein Name angegeben (name=<Name>).".into()) };
    let overwrite = get(&["ueberschreiben", "überschreiben", "overwrite"]).map(|v| matches!(v.trim().to_lowercase().as_str(), "ja" | "j" | "1" | "true" | "yes")).unwrap_or(false);
    macro_save_with(w, &kind, &name, macros, nets, overwrite)
}
