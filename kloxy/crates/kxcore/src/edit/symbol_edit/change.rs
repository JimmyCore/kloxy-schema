//! Changing and deleting symbols, and the devices of the project that use them.

use super::*;
use kxmodel::edit::{Edit, EditError};

/// Input of "change symbol": only what is set changes.
#[derive(Deserialize, Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct EditInput {
    pub id: String,
    pub name: Option<String>,
    /// new group (code): the symbol then gets a new id, the old one goes away
    pub group: Option<String>,
    pub group_name: String,
    pub kind: Option<SymbolKind>,
    pub pins: Option<Vec<PinInput>>,
    pub library: String,
    /// new drawing (canvas); `None`: the drawing stays as it is
    pub draw: Option<Vec<DrawShape>>,
    /// article group (`K3L-10`); empty: none; `None`: stays
    pub typ: Option<String>,
    /// text fields; `None`: stay
    pub field_boxes: Option<Vec<DrawField>>,
}

pub(super) fn library_of_edit(library: &str) -> Result<(PathBuf, String), String> {
    let root = target_library(Some(library).filter(|l| !l.is_empty()));
    if !root.join("_index.txt").is_file() {
        return Err(format!("Die Bibliothek {} gibt es nicht.", root.display()));
    }
    let (sector, _) = sector_of(&root)?;
    Ok((root, sector))
}

/// Changes name, kind, pins and group of a symbol of the company library; the drawing stays as it is.
pub fn edit_symbol(w: &mut Workspace, input: &EditInput) -> Result<SavedSymbol, String> {
    let (root, sector, group, item, def) = prepare_edit(w, input)?;
    let findings = check_definition(&def, &standard_sizes());
    finish_edit(w, input, (root, sector, group, item), def, findings)
}

/// The changed symbol: library, sector, group, number and content.
pub(super) type Edited = (PathBuf, String, String, String, SymbolDefinition);

pub(super) fn prepare_edit(w: &mut Workspace, input: &EditInput) -> Result<Edited, String> {
    guard_library(w, &input.library)?;
    let (root, sector) = library_of_edit(&input.library)?;
    let id = input.id.trim();
    let (group, item) = split_id(&sector, id).ok_or_else(|| {
        format!("Symbol „{id}“ gehört nicht zum Sektor {sector} der Bibliothek: nur diese Symbole lassen sich ändern. Eine Kopie legt „Auswahl als Symbol speichern“ mit der Kennung als Vorlage an.")
    })?;
    let lib = Library::open(&root);
    let path = lib.find(id).ok_or_else(|| format!("Symbol {id} gibt es nicht in {}.", root.display()))?;
    let mut def = kxadapter::ewf::read_library_symbol(&path).map_err(|e| format!("Symbol {id} nicht lesbar: {e}"))?;
    if let Some(n) = &input.name {
        if n.trim().is_empty() {
            return Err("Der Name darf nicht leer sein.".into());
        }
        def.name = n.trim().to_string();
    }
    if let Some(k) = &input.kind {
        k.set(&mut def);
    }
    if let Some(d) = &input.draw {
        apply_draw(&mut def, d)?;
    }
    if let Some(p) = &input.pins {
        apply_pins(&mut def, p);
        let frame = def.frame;
        fit_frame(&mut def, frame);
    }
    if let Some(t) = &input.typ {
        def.article_group = norm_typ(t);
    }
    if let Some(b) = &input.field_boxes {
        apply_fields(&mut def, b)?;
    }
    Ok((root, sector, group, item, def))
}

/// Checks what "change" would save, without writing.
pub fn check_edit(w: &mut Workspace, input: &EditInput) -> Result<Vec<Finding>, String> {
    let (_, _, _, _, def) = prepare_edit(w, input)?;
    Ok(check_definition(&def, &standard_sizes()))
}

pub(super) fn finish_edit(w: &mut Workspace, input: &EditInput, at: (PathBuf, String, String, String), def: SymbolDefinition, findings: Vec<Finding>) -> Result<SavedSymbol, String> {
    let (root, sector, group, item) = at;
    let id = input.id.trim();
    let new_group = input.group.as_deref().map(|g| g.trim().to_uppercase()).filter(|g| !g.is_empty() && *g != group);
    let gname = |code: &str| {
        groups_of(&root, &sector).into_iter().find(|g| g.0 == code).map(|g| g.1).unwrap_or_else(|| {
            if input.group_name.trim().is_empty() {
                "Eigene Symbole".to_string()
            } else {
                input.group_name.trim().to_string()
            }
        })
    };
    match new_group {
        None => {
            let n = gname(&group);
            let id2 = write_symbol(w, &root, &group, &n, Some(&item), &def)?;
            Ok(SavedSymbol { message: format!("Symbol {id2} „{}“ geändert.", def.name), id: id2, name: def.name, library: root.display().to_string(), findings })
        }
        Some(g) => {
            if !valid_group(&g) {
                return Err(format!("Gruppe „{g}“: bis zu drei Grossbuchstaben oder Ziffern."));
            }
            let n = gname(&g);
            let id2 = write_symbol(w, &root, &g, &n, None, &def)?;
            if let Err(error) = remove_with_ports(w, &root, id, Some(&id2)) {
                if Library::open(&root).find(id).is_some() {
                    remove_files(w, &root, &id2).map_err(|cleanup| format!("{error} Kopie {id2} nicht entfernt: {cleanup}"))?;
                }
                return Err(error);
            }
            Ok(SavedSymbol {
                message: format!("Symbol {id} ist jetzt {id2} „{}“ (Gruppe {g}). Geräte mit der alten Kennung bitte tauschen.", def.name),
                id: id2,
                name: def.name,
                library: root.display().to_string(),
                findings,
            })
        }
    }
}

/// Takes the symbol `id` out of the library `root`: file, index and definition.
pub(super) fn remove_files(w: &mut Workspace, root: &Path, id: &str) -> Result<(), String> {
    let removed = kxadapter::ewf::library::remove_symbol(root, id);
    refresh_library(w, root);
    removed
}

/// Keep the original symbol until its port names have been saved.
fn remove_with_ports(w: &mut Workspace, root: &Path, id: &str, replacement: Option<&str>) -> Result<(), String> {
    let dir = root.parent().ok_or("Bibliotheksordner fehlt.")?;
    let mut table = PortTable::load_for_edit(dir).map_err(|e| format!("Anschlussnamen in ports.json nicht lesbar: {e}"))?;
    let Some(names) = table.symbols.remove(id) else { return remove_files(w, root, id) };
    if let Some(new) = replacement {
        if table.symbols.contains_key(new) {
            return Err(format!("Für Symbol {new} sind bereits Anschlussnamen vorhanden."));
        }
        table.symbols.insert(new.to_string(), names.clone());
    }
    table.save(dir).map_err(|e| format!("Anschlussnamen in ports.json nicht gespeichert: {e}"))?;
    if let Err(error) = remove_files(w, root, id) {
        if Library::open(root).find(id).is_some() {
            if let Some(new) = replacement {
                table.symbols.remove(new);
            }
            table.symbols.insert(id.to_string(), names);
            table.save(dir).map_err(|e| format!("{error} Anschlussnamen nicht wiederhergestellt: {e}"))?;
        }
        return Err(error);
    }
    Ok(())
}

/// How often the schematic uses the symbol (devices with this library id).
pub(super) fn used_in_project(w: &Workspace, id: &str) -> usize {
    w.doc.devices().placements().iter().filter(|p| p.symbol == id).count()
}

/// How many devices in the project show the library symbol `id`.
pub fn project_uses(w: &mut Workspace, id: &str) -> usize {
    devices_with(w, id).len()
}

/// A device of the project with a library symbol ("search in project" in the symbol explorer).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct SymUse {
    pub page: i64,
    /// device number (to jump to, `sym=`)
    pub sym: kxmodel::PlacementId,
    /// tag; empty for part symbols
    pub tag: String,
}

/// The devices of the project with the library symbol `id`, by page and place on the page.
pub fn project_devices(w: &mut Workspace, id: &str) -> Vec<SymUse> {
    devices_with(w, id).into_iter().map(|(page, _, sym, tag)| SymUse { page, sym, tag }).collect()
}

/// Devices of the project that use the library symbol `id`: (page, symbol on the page).
pub(super) fn devices_using(w: &mut Workspace, id: &str) -> Vec<(i64, kxmodel::ElementId)> {
    devices_with(w, id).into_iter().map(|(page, obj, _, _)| (page, obj)).collect()
}

/// Devices with the library symbol `id`: (page, symbol on the page, device number, tag), by page and place on the page.
pub(super) fn devices_with(w: &mut Workspace, id: &str) -> Vec<(i64, kxmodel::ElementId, kxmodel::PlacementId, String)> {
    let pages = w.doc.page_nums();
    let devs = w.doc.devices();
    let mut out = Vec::new();
    for page in pages {
        let Some(m) = w.doc.model(page) else { continue };
        let mut found: Vec<_> =
            m.devices.iter().filter_map(|d| d.placement.filter(|k| devs.placement(*k).is_some_and(|x| x.symbol.trim().eq_ignore_ascii_case(id.trim()))).map(|k| (d.id, k, d.tag()))).collect();
        found.sort_by_key(|f| (m.pos_of(f.0), f.0));
        out.extend(found.into_iter().map(|(e, k, t)| (page, e, k, t)));
    }
    out
}

/// Switches all devices of the project with the symbol `old` to the symbol `new` (also `old == new`: the devices
/// get the changed drawing). Tags, texts, contacts and wires stay (`Edit::Swap`); one undo step for everything.
pub fn replace_in_project(w: &mut Workspace, old: &str, new: &str) -> Result<String, String> {
    let (old, new) = (old.trim(), new.trim());
    if !w.doc.is_open() {
        return Err("Kein Schema geöffnet.".into());
    }
    let info = w.doc.book.find(new).ok_or_else(|| format!("Symbol „{new}“ ist in keiner Bibliothek."))?;
    let sym = w.doc.book.symbol(&info.path).ok_or_else(|| format!("Symbol „{new}“ ist nicht lesbar."))?;
    let found = devices_using(w, old);
    if found.is_empty() {
        return Err(format!("Kein Gerät im Projekt benutzt {old}."));
    }
    let symbol = kxsdk::api::ops::symbol(&sym);
    let swapped = w.doc.edit(found[0].0, |s| {
        let (mut pages, mut failed) = (std::collections::BTreeSet::new(), Vec::new());
        for (page, device) in &found {
            match kxsdk::api::ops::apply(s, *page, |sheet| Edit::Swap { sheet, device: *device, symbol: symbol.clone() }) {
                Ok(_) => {
                    pages.insert(*page);
                }
                Err(e) => failed.push(format!("Blatt {page}: {e}")),
            }
        }
        if pages.is_empty() {
            return Err(EditError::Refused(format!("Kein Gerät liess sich umstellen. {}", failed.join("; "))));
        }
        Ok((pages, failed))
    });
    let (pages, failed) = swapped.map_err(|e| e.to_string())?.value;
    let done = found.len() - failed.len();
    w.view.clear_selection();
    let what = if old.eq_ignore_ascii_case(new) { format!("zeigen jetzt die geänderte Zeichnung von {new}") } else { format!("benutzen jetzt {new} statt {old}") };
    let mut msg = format!("{done} Geräte auf {} Blättern {what}.", pages.len());
    if !failed.is_empty() {
        msg.push_str(&format!(" Nicht umgestellt: {}.", failed.join("; ")));
    }
    Ok(msg)
}

/// Deletes a symbol of the company library. If the open schematic uses it, it is refused (`force` overrides).
pub fn delete_symbol(w: &mut Workspace, id: &str, library: &str, force: bool) -> Result<String, String> {
    guard_library(w, library)?;
    let (root, sector) = library_of_edit(library)?;
    let id = id.trim();
    split_id(&sector, id).ok_or_else(|| format!("Symbol „{id}“ gehört nicht zum Sektor {sector} der Bibliothek: nur diese Symbole lassen sich löschen."))?;
    if Library::open(&root).find(id).is_none() {
        return Err(format!("Symbol {id} gibt es nicht in {}.", root.display()));
    }
    let used = used_in_project(w, id);
    if used > 0 && !force {
        return Err(format!("Symbol {id} wird im offenen Schema benutzt ({used} Geräte). Erst die Geräte mit „Symbol tauschen“ umstellen."));
    }
    remove_with_ports(w, &root, id, None)?;
    Ok(format!("Symbol {id} ist aus der Bibliothek gelöscht."))
}
