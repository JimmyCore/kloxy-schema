//! Catalog commands and data for the UI: folder, overview, unit type choices and `pr.catalog`.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxcatalog::repository::{AggregateTypes, Articles, CompanyCatalog};
use kxcatalog::{AggregateType, Author, Catalog, ParamDef, Product};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// Catalog folder: `<company>/Katalog`.
pub fn catalog_dir() -> PathBuf {
    crate::base::settings::catalog_dir()
}

pub(crate) fn open_catalog(katalog: Option<&str>) -> (PathBuf, impl CompanyCatalog + Send + Sync + use<>) {
    let dir = katalog.map(str::trim).filter(|k| !k.is_empty()).map(PathBuf::from).unwrap_or_else(catalog_dir);
    let cat = kxcatalog::store::company(&dir);
    (dir, cat)
}

/// The catalog for the UI: all unit types and products with their data (parameters, required data points,
/// connection picture). The types are `Serialize`, the UI shows list, search and "Als Aggregat einfügen" from them.
#[derive(Serialize, Clone, Debug)]
pub struct CatalogOverview {
    pub dir: String,
    /// the folder exists (else the catalog is empty, `Startkatalog anlegen` is offered)
    pub exists: bool,
    /// time of the local copy if the folder was not reachable (read only)
    pub offline: Option<String>,
    pub types: Vec<AggregateType>,
    pub products: Vec<Product>,
    /// files that could not be read
    pub problems: Vec<String>,
}

/// Reads the catalog (`None` = the company's catalog folder).
pub fn catalog_overview(dir: Option<&Path>) -> CatalogOverview {
    let (d, cat) = open_catalog(dir.map(|p| p.to_str().unwrap_or("")));
    CatalogOverview {
        exists: d.is_dir(),
        dir: d.display().to_string(),
        offline: cat.offline_since().map(str::to_string),
        types: cat.types().to_vec(),
        products: cat.products().to_vec(),
        problems: cat.problems().to_vec(),
    }
}

/// A unit type the dialog "Aggregat" offers: from the catalog, else from the built-in list (without type binding).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AggregateChoice {
    pub code: String,
    pub name: String,
    /// catalog entry (`None` = built-in list)
    pub type_id: Option<String>,
    pub version: u32,
    pub params: Vec<ParamDef>,
    /// principle symbol of the type (library id), if the catalog names one
    pub symbol: Option<String>,
}

fn rank(code: &str) -> usize {
    kxcatalog::seed::default_types().iter().position(|t| t.code == code).unwrap_or(usize::MAX)
}

/// Types for new units: the released ones of the catalog (without release the drafts), in the usual order
/// (pump, fan, damper …); without a catalog the 18 built-in codes. Second value: from the catalog.
pub fn aggregate_choices(dir: Option<&Path>) -> (Vec<AggregateChoice>, bool) {
    let (_, cat) = open_catalog(dir.map(|p| p.to_str().unwrap_or("")));
    choices_of(&cat)
}

pub(super) fn choices_of(cat: &dyn CompanyCatalog) -> (Vec<AggregateChoice>, bool) {
    let mut v: Vec<AggregateChoice> = cat
        .offered_types()
        .into_iter()
        .map(|t| AggregateChoice { code: t.code.clone(), name: t.name.clone(), type_id: Some(t.meta.id.clone()), version: t.meta.version, params: t.params.clone(), symbol: t.symbol.clone() })
        .collect();
    v.sort_by(|a, b| (rank(&a.code), a.code.as_str(), a.name.as_str()).cmp(&(rank(&b.code), b.code.as_str(), b.name.as_str())));
    if v.is_empty() {
        let b = kxcatalog::seed::default_types().into_iter().map(|t| AggregateChoice { code: t.code, name: t.name, type_id: None, version: 0, params: Vec::new(), symbol: None }).collect();
        return (b, false);
    }
    (v, true)
}

/// `pr.catalog` (open the catalog): the catalog itself is a UI action; the core delivers the data
/// (`catalog_overview`, `aggregate_choices`) and this overview as a message. `arg`: `katalog=<folder>`, `suche=<text>`
/// (words in any order, umlauts and case do not matter), `aktion=startkatalog` (creates the folder with the 18
/// unit types as drafts, only if there are no types yet). Does not change the schematic.
pub fn catalog(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    let (dir, cat) = open_catalog(get(&args, &["katalog", "dir", "ordner"]));
    let act = get(&args, &["aktion", "action"]).unwrap_or("").to_lowercase();
    if act == "startkatalog" {
        let who = Author(std::env::var("USERNAME").unwrap_or_else(|_| "kloxy.ai".into()));
        return match Catalog::init_with_seed(&dir, &who) {
            Ok(0) => out(w, true, format!("Der Katalog in {} hat schon Aggregattypen, nichts angelegt.", dir.display()), vec![]),
            Ok(n) => out(w, true, format!("Startkatalog angelegt: {n} Aggregattypen als Entwurf in {}.", dir.display()), vec![]),
            Err(e) => out(w, false, format!("Katalog konnte nicht angelegt werden: {e:?}"), vec![]),
        };
    }
    if !act.is_empty() {
        return out(w, false, format!("Unbekannte Aktion „{act}“ (startkatalog)."), vec![]);
    }
    if cat.types().is_empty() && cat.products().is_empty() {
        return out(w, true, format!("Kein Katalog in {}. „Startkatalog anlegen“ legt die 18 Aggregattypen als Entwurf an.", dir.display()), vec![]);
    }
    let q = get(&args, &["suche", "q", "filter"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    if !q.is_empty() {
        let hits = kxcatalog::search::search(&cat, &q, &kxcatalog::SearchOptions::default());
        let list: Vec<String> = hits.iter().take(6).map(|h| h.title.clone()).collect();
        let more = if hits.len() > 6 { format!(" … und {} weitere", hits.len() - 6) } else { String::new() };
        return out(w, true, format!("{} Treffer für „{q}“: {}{more}.", hits.len(), if list.is_empty() { "keine".to_string() } else { list.join("; ") }), vec![]);
    }
    let released = cat.types().iter().filter(|t| t.meta.status == kxcatalog::Status::Released).count();
    let drafts = cat.types().iter().filter(|t| t.meta.status == kxcatalog::Status::Draft).count();
    let off = cat.offline_since().map(|t| format!(", lokale Kopie vom {t}, nur lesbar")).unwrap_or_default();
    let prob = if cat.problems().is_empty() { String::new() } else { format!(", {} Datei(en) nicht lesbar", cat.problems().len()) };
    out(w, true, format!("Katalog {}: {} Aggregattypen ({released} freigegeben, {drafts} Entwurf), {} Produkte{off}{prob}.", dir.display(), cat.types().len(), cat.products().len()), vec![])
}
