//! Device type editor beside the symbol editor: the types of the company catalog, their part symbols with the pins of
//! the library symbols, the completeness check, and saving with the version the editor started from.

use crate::edit::catalog_edit::author;
use crate::edit::symbol_draw::load_definition;
use crate::edit::symbol_edit::guard_library;
use crate::plant::principle::catalog_dir;
use crate::workspace::Workspace;
use kxcatalog::repository::Articles;
use kxcatalog::{ConnRole, Meta};
pub use kxcatalog::{DeviceType, PartSymbol};
use serde::Serialize;
use std::path::{Path, PathBuf};

fn root(dir: Option<&Path>) -> PathBuf {
    dir.filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(catalog_dir)
}

/// A device type in the editor's list.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DevTypeRow {
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub name: String,
    pub connections: usize,
    pub parts: usize,
    pub version: u32,
}

/// The device types of the catalog, by maker and type.
pub fn list_types(dir: Option<&Path>) -> Vec<DevTypeRow> {
    rows(&kxcatalog::store::company(&root(dir)))
}

fn rows(repo: &dyn kxcatalog::repository::DeviceTypeRepository) -> Vec<DevTypeRow> {
    repo.device_types()
        .iter()
        .map(|t| DevTypeRow {
            id: t.meta.id.clone(),
            maker: t.maker.clone(),
            typ: t.typ.clone(),
            name: t.name.clone(),
            connections: t.connections.len() + t.options.iter().map(|o| o.connections.len()).sum::<usize>(),
            parts: t.parts.len(),
            version: t.meta.version,
        })
        .collect()
}

/// A device type of the catalog by id.
pub fn load_type(dir: Option<&Path>, id: &str) -> Result<DeviceType, String> {
    let repo: &dyn kxcatalog::repository::DeviceTypeRepository = &kxcatalog::store::company(&root(dir));
    repo.device_type(id.trim()).cloned().ok_or_else(|| format!("Gerätetyp „{}“ gibt es nicht.", id.trim()))
}

/// A new, unsaved device type: id from maker and type designation.
pub fn new_type(maker: &str, typ: &str, name: &str) -> Result<DeviceType, String> {
    let (maker, typ) = (maker.trim(), typ.trim());
    if typ.is_empty() {
        return Err("Typ angeben.".into());
    }
    let id = kxcatalog::type_from::device_type_id(maker, typ);
    if !kxcatalog::model::valid_id(&id) {
        return Err(format!("Aus „{maker} {typ}“ lässt sich keine Kennung bilden."));
    }
    Ok(DeviceType { meta: Meta::new(&id), maker: maker.into(), typ: typ.into(), name: name.trim().into(), ..Default::default() })
}

/// A new, unsaved draft type from an article of the catalog (by id or type designation): its connection picture,
/// filled from its ETIM features through the company's assignment, gives the connections, all estimated.
pub fn from_article(dir: Option<&Path>, article: &str) -> Result<DeviceType, String> {
    let root = root(dir);
    let cat = kxcatalog::store::company(&root);
    let a = article.trim();
    let p = match cat.product(a) {
        Some(p) => p,
        None => {
            let mut matches = cat.products().iter().filter(|p| p.typ.trim().eq_ignore_ascii_case(a));
            let p = matches.next().ok_or_else(|| format!("Einen Artikel „{a}“ gibt es im Katalog nicht."))?;
            if matches.next().is_some() {
                return Err(format!("Der Typ „{a}“ ist mehrdeutig. Bitte die Artikelkennung angeben."));
            }
            p
        }
    };
    let mut p = p.clone();
    p.fill_from_etim(&kxcatalog::etim::EtimMap::load(&root));
    let t = kxcatalog::type_from::from_product(&p);
    if t.connections.is_empty() {
        return Err(format!("Der Artikel {} sagt nichts über seine Anschlüsse (kein Klemmenbild, keine Speisung, kein Signal).", p.typ));
    }
    Ok(t)
}

/// A part symbol as the editor shows it.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PartView {
    pub symbol: String,
    pub name: String,
    /// the symbol is in a library
    pub found: bool,
    /// pin names in the symbol's order
    pub pins: Vec<String>,
}

/// The part symbols of a type with their library pins, and what the completeness check finds.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypeView {
    pub parts: Vec<PartView>,
    pub findings: Vec<String>,
    /// the roles a connection can have, for the editor's choice
    pub roles: Vec<RoleRow>,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct RoleRow {
    pub key: ConnRole,
    pub label: &'static str,
}

/// Name and pin names of a library symbol, `None` when no library has it.
fn symbol_pins(w: &mut Workspace, id: &str, library: Option<&str>) -> Option<(String, Vec<String>)> {
    load_definition(w, id.trim(), library).ok().map(|s| (s.name, s.pins.into_iter().map(|p| p.name).collect()))
}

/// The view of a type being edited (saved or not): its part symbols read from the libraries and the check.
pub fn type_view(w: &mut Workspace, t: &DeviceType, library: Option<&str>) -> Result<TypeView, String> {
    guard_library(w, library.unwrap_or(""))?;
    let mut parts = Vec::new();
    for p in &t.parts {
        let (name, pins, found) = match symbol_pins(w, &p.symbol, library) {
            Some((n, pins)) => (n, pins, true),
            None => (String::new(), Vec::new(), false),
        };
        parts.push(PartView { symbol: p.symbol.clone(), name, found, pins });
    }
    let pins_of = |s: &str| parts.iter().find(|v| v.symbol == s && v.found).map(|v| v.pins.clone());
    let label = |i: usize| parts.get(i).map(|v| if v.name.is_empty() { v.symbol.clone() } else { v.name.clone() }).unwrap_or_default();
    let mut findings = hardware_findings(t);
    findings.extend(t.check_parts(pins_of).iter().map(|f| f.text(label)));
    let roles = ConnRole::ALL.iter().map(|&key| RoleRow { key, label: key.label() }).collect();
    Ok(TypeView { parts, findings, roles })
}

/// A part for library symbol `symbol`, its pins matched to the type's connections by name (estimated).
pub fn add_part(w: &mut Workspace, t: &DeviceType, symbol: &str, library: Option<&str>) -> Result<PartSymbol, String> {
    guard_library(w, library.unwrap_or(""))?;
    let (_, pins) = symbol_pins(w, symbol, library).ok_or_else(|| format!("Symbol {} ist in keiner Bibliothek.", symbol.trim()))?;
    Ok(t.match_by_name(symbol.trim(), &pins))
}

/// Saves a type: `created` for a new one (fails when the id exists), else against the version it was loaded with.
/// Returns the new version.
pub fn save_type(dir: Option<&Path>, mut t: DeviceType, created: bool) -> Result<u32, String> {
    t.typ = t.typ.trim().to_string();
    if t.typ.is_empty() {
        return Err("Typ angeben.".into());
    }
    if let Some(problem) = hardware_findings(&t).into_iter().next() {
        return Err(problem);
    }
    let cat: &mut dyn kxcatalog::repository::DeviceTypeRepository = &mut kxcatalog::store::company(&root(dir));
    if created && cat.device_type(&t.meta.id).is_some() {
        return Err(format!("Gerätetyp „{}“ gibt es schon.", t.meta.id));
    }
    let expected = (!created).then_some(t.meta.version);
    let note = if created { "angelegt (Gerätetyp)" } else { "geändert (Gerätetyp)" };
    cat.save_device_type(t, expected, &author(), note).map_err(|e| e.to_string())
}

fn check_names<'a>(findings: &mut Vec<String>, label: &str, names: impl Iterator<Item = &'a str>) {
    let mut seen = std::collections::BTreeSet::new();
    for (i, name) in names.enumerate() {
        let name = name.trim();
        if name.is_empty() {
            findings.push(format!("{label} {} braucht einen Namen.", i + 1));
        } else if !seen.insert(name.to_ascii_lowercase()) {
            findings.push(format!("{label} „{name}“ gibt es zweimal."));
        }
    }
}

/// Shared by the live editor and the save command. Referenced types may be created later.
fn hardware_findings(t: &DeviceType) -> Vec<String> {
    let mut out = Vec::new();
    // An option can override a base connection, but names within one variant must be unique.
    for pins in std::iter::once(&t.connections).chain(t.options.iter().map(|o| &o.connections)) {
        let mut seen = std::collections::BTreeSet::new();
        for pin in pins {
            let name = pin.name.trim();
            if name.is_empty() {
                out.push("Jeder Anschluss braucht einen Namen.".into());
            } else if !seen.insert(name) {
                out.push(format!("Anschluss {name} gibt es zweimal."));
            }
        }
    }
    check_names(&mut out, "Montageplatz", t.places.iter().map(|p| p.name.as_str()));
    for p in &t.places {
        if p.count == 0 {
            out.push(format!("Montageplatz „{}“ braucht mindestens einen Platz.", p.name));
        }
    }
    if let Some(m) = &t.mounts_on {
        if m.place.trim().is_empty() || m.carriers.is_empty() {
            out.push("Für ein Anbauteil Träger und Montageplatz angeben.".into());
        }
        check_names(&mut out, "Träger", m.carriers.iter().map(String::as_str));
    }
    check_names(&mut out, "Stecker", t.plugs.iter().map(|p| p.name.as_str()));
    for p in &t.plugs {
        if p.typ.trim().is_empty() {
            out.push(format!("Steckertyp für „{}“ angeben.", p.name));
        }
    }
    check_names(&mut out, "Steckplatz", t.slots.iter().map(|s| s.name.as_str()));
    for slot in &t.slots {
        check_names(&mut out, &format!("Steckplatz „{}“, Kartenart", slot.name), slot.takes.iter().map(String::as_str));
    }
    check_names(&mut out, "Busbudget", t.budgets.iter().map(|b| b.bus.as_str()));
    check_names(&mut out, "Buslast", t.bus_load.iter().map(|b| b.bus.as_str()));
    if !t.bus_load.is_empty() && t.card_kind.trim().is_empty() {
        out.push("Für eine Karte mit Buslast die Kartenart angeben.".into());
    }
    out
}
