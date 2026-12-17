//! Net rails: storage folders of macros and own nets, the rail sets and `insert.net`.

use crate::base::settings::ELECTRICAL_RAIL_SETS;
use crate::commands::CommandOut;
use crate::out::{no, ok};
use crate::workspace::{Document, Workspace};
use kxmodel::edit::EditError;
use kxmodel::symbol::SymbolDefinition;
use kxsdk::api::wiring::kits::{goes_on, missing_rails, put_rails, rails_of, BreakSyms, Rail, RailSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// Folder of the company macros (`<company>/Makros`). The company folder is the standard folder (`kxsdk::api::standard::company::default_dir`).
pub fn macro_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Makros")
}

/// Folder of the own nets (`<company>/Netze`).
pub fn net_dir() -> PathBuf {
    crate::base::settings::company_dir().join("Netze")
}

/// All macro files of a folder (`.ewd` and `.kxd`), sorted by name.
pub fn ewd_files(dir: &Path) -> Vec<PathBuf> {
    let is_macro = |p: &PathBuf| p.extension().map(|e| e.eq_ignore_ascii_case("ewd") || e.eq_ignore_ascii_case(kxkxp::drawing::EXTENSION)).unwrap_or(false);
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|r| r.flatten().map(|e| e.path()).filter(is_macro).collect()).unwrap_or_default();
    v.sort();
    v
}

/// The macro file `name` names: an existing path counts, else the company macro of that name (`.ewd` or `.kxd`).
pub fn macro_file(name: &str) -> Option<PathBuf> {
    resolve_file(&macro_dir(), name)
}

/// File for a name: an existing path counts, else `<dir>/<name>.ewd`, else `<dir>/<name>.kxd`.
pub(super) fn resolve_file(dir: &Path, name: &str) -> Option<PathBuf> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let direct = Path::new(name);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let named = |ext: &str| if name.to_lowercase().ends_with(&format!(".{ext}")) { dir.join(name) } else { dir.join(format!("{name}.{ext}")) };
    [named("ewd"), named(kxkxp::drawing::EXTENSION)].into_iter().find(|p| p.is_file())
}

pub(super) fn safe_name(name: &str) -> String {
    name.trim().chars().map(|c| if "\\/:*?\"<>|".contains(c) { '_' } else { c }).collect()
}

impl Document {
    /// First terminal of a strip (`MKle_X`) and the following ones (`mKle_X`): the roles `klemme.erste` and `klemme.folgende`.
    pub(super) fn terminal_syms(&mut self) -> Option<(Rc<SymbolDefinition>, Rc<SymbolDefinition>)> {
        let (first, next) = self.terminal_infos()?;
        Some((self.book.symbol(&first.1)?, self.book.symbol(&next.1)?))
    }

    /// The break point symbols rails are drawn with.
    pub(super) fn rail_break_syms(&mut self) -> Result<BreakSyms, String> {
        let (back, onward) = self.break_symbols().ok_or("Keine Unterbrechungsstellen (Verweis < / >) in der Bibliothek gefunden.")?;
        Ok(BreakSyms { back: kxsdk::api::ops::symbol(&back), onward: kxsdk::api::ops::symbol(&onward) })
    }

    pub(super) fn page_rails(&self, page: i64) -> Vec<Rail> {
        self.model(page).map(|m| rails_of(&m)).unwrap_or_default()
    }

    /// Net and kits make no sense on a cabinet sheet (they would run through the picture).
    pub(super) fn rails_allowed(&self, page: i64) -> Result<(), String> {
        let m = self.model(page).ok_or("Kein Blatt gewählt.")?;
        if m.works().next().is_some() {
            return Err("Auf einem Schaltschrank-Blatt gibt es keine Netzschienen und Pakete – bitte ein Schema-Blatt wählen.".into());
        }
        if self.is_principle_sheet(page) {
            return Err("Auf einem Prinzip-Blatt gibt es keine Netzschienen und Pakete – bitte ein Elektro-Blatt wählen.".into());
        }
        Ok(())
    }
}

/// Rail sets for the selection: (name, potentials).
pub fn rail_sets() -> Vec<RailSet> {
    ELECTRICAL_RAIL_SETS.value()
}

fn rail_set_index(sets: &[RailSet], arg: &str) -> Option<usize> {
    let a = arg.trim();
    if let Ok(i) = a.parse::<usize>() {
        return (i < sets.len()).then_some(i);
    }
    let norm = |s: &str| s.to_lowercase().replace(' ', "");
    sets.iter().position(|s| norm(&s.name) == norm(a))
}

/// `insert.net`: net rails into the sheet (the sheet of the selection).
/// Argument: number or name of a rail set (the rail sets of the settings, empty = first) or `own:<name|path>` for an own net
/// from `<company>/Netze/<name>.ewd`.
pub fn insert_net(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let page = w.view.sel_page();
    if !w.doc.is_open() {
        return no(w, "Kein Schema geöffnet.");
    }
    let a = arg.map(str::trim).unwrap_or("");
    if let Some(name) = a.strip_prefix("own:") {
        return insert_own_net(w, page, name);
    }
    let sets = ELECTRICAL_RAIL_SETS.value_in(&w.doc);
    let set = if a.is_empty() {
        0
    } else if let Some(i) = rail_set_index(&sets, a) {
        i
    } else if let Some(f) = resolve_file(&net_dir(), a) {
        return insert_own_net(w, page, &f.to_string_lossy());
    } else {
        return no(w, format!("Netz „{a}“ gibt es nicht. Schienensätze: {}.", sets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(", ")));
    };
    let Some(set) = sets.get(set) else { return no(w, "Keine Schienensätze in den Einstellungen.") };
    insert_rail_set(w, page, set)
}

/// `insert.net` with a rail set: the rails and break points through the operations of the model, as one undo step.
fn insert_rail_set(w: &mut Workspace, page: i64, set: &RailSet) -> CommandOut {
    if let Err(e) = w.doc.rails_allowed(page) {
        return no(w, e);
    }
    let syms = match w.doc.rail_break_syms() {
        Ok(y) => y,
        Err(e) => return no(w, e),
    };
    let done = w.doc.edit(page, |s| {
        let missing = missing_rails(s, page, set);
        if !missing.is_empty() {
            put_rails(s, page, &missing, &syms).map_err(EditError::Refused)?;
        }
        Ok(missing)
    });
    match done {
        Ok(d) if d.value.is_empty() => no(w, format!("Netz {}: ist auf diesem Blatt schon da.", set.name)),
        Ok(d) => {
            let names: Vec<&str> = d.value.iter().map(|r| r.name.as_str()).collect();
            let onward = w.doc.kloxy.as_ref().is_some_and(|k| d.value.iter().all(|r| goes_on(k, page, &r.name)));
            let refs = if onward { "mit Verweisen auf die Nachbarblätter" } else { "ohne Weiterführung nach rechts: kein späteres Blatt hat dieses Netz" };
            ok(w, format!("Netz {}: {} eingefügt ({refs}).", set.name, names.join(" ")), w.doc.page_nums())
        }
        Err(e) => no(w, e.to_string()),
    }
}

/// Places an own net through the operations of the model as one undo step; the same rails twice on one sheet are refused
/// and taken back.
fn insert_own_net_drawing(w: &mut Workspace, page: i64, path: &Path, name: &str) -> CommandOut {
    let drawing = match super::macros::load_drawing(path) {
        Ok(d) => d,
        Err(e) => return no(w, format!("Netz „{name}“ konnte nicht geladen werden: {e}")),
    };
    let have = w.doc.page_rails(page);
    let done = w.doc.edit(page, |s| {
        let sheet = s.open_sheet(page).ok_or_else(|| EditError::Refused(format!("Das Blatt {page} gibt es nicht.")))?;
        let placed = kxsdk::api::wiring::drawing::place_drawing(s, sheet, &drawing, [0.0, 0.0]);
        // a break point of the net that names a rail the sheet has already
        let new: std::collections::HashSet<_> = placed.objects.iter().copied().collect();
        let named: Vec<String> = s
            .sheet(sheet)
            .map(|m| m.devices.iter().filter(|d| d.class.is_reference() && d.members.iter().any(|e| new.contains(e))).flat_map(|d| d.pins.iter().map(|p| p.name.clone())).collect())
            .unwrap_or_default();
        let twice: Vec<&str> = have.iter().filter(|r| named.contains(&r.name)).map(|r| r.name.as_str()).collect();
        if !twice.is_empty() {
            return Err(EditError::Refused(format!("Netz „{name}“: Das Blatt hat schon die Schienen {} – bitte auf einem Blatt ohne Netz einsetzen.", twice.join(" "))));
        }
        Ok(placed)
    });
    match done {
        Ok(d) => {
            w.select_ids(page, d.value.objects.iter().copied());
            let mut m = format!("Netz „{name}“ eingesetzt");
            if d.value.renewed > 0 {
                m.push_str(&format!(", {} Gerät(e) mit neuem Kennzeichen", d.value.renewed));
            }
            m.push('.');
            ok(w, m, w.doc.page_nums())
        }
        Err(e) => no(w, e.to_string()),
    }
}

/// Inserts an own net (saved net plant) at the place where it was drawn.
fn insert_own_net(w: &mut Workspace, page: i64, name_or_path: &str) -> CommandOut {
    if Path::new(name_or_path.trim()).is_absolute() || name_or_path.contains(['/', '\\']) || name_or_path.contains("..") {
        if let Err(e) = crate::docs::projdata::path_guard(w, name_or_path.trim()) {
            return no(w, e);
        }
    }
    if let Err(e) = w.doc.rails_allowed(page) {
        return no(w, e);
    }
    let Some(path) = resolve_file(&net_dir(), name_or_path) else { return no(w, format!("Eigenes Netz „{}“ nicht gefunden (Ordner {}).", name_or_path.trim(), net_dir().display())) };
    let name = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    insert_own_net_drawing(w, page, &path, &name)
}
