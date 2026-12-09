//! Principle diagram as commands: unit from the catalog, pipe, data points at the symbol, catalog (data for the UI)
//! and the reconciliation principle ↔ circuit diagram ↔ catalog. Domain logic in `kxplant::principle` and
//! `kxsdk` (`plant`, `reconcile`, `princlabel`,
//! `dpmarks`, `media`, `pipearrow`). Parameters come as text in `arg`: `key=value` separated by `;`.
//!
//! The plant model is in the project file (`Workspace::kp`, `<Name>.schemagpt.json`) and is saved right after every
//! change. The core's undo store knows only the schematic: a command that changes schematic and model
//! creates a step that takes back the schematic; the model stays (the reconciliation then shows "Ansicht
//! fehlt"). A command that only changes the model creates no step. If a command fails, schematic and model
//! are reset.
//!
//! The catalog is in the company folder (`<company>/Katalog`, `kxsdk::standard::company::default_dir`); `katalog=<folder>` in `arg`
//! overrides that, as does `firma=<folder>` for the media table.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxcatalog::{AggregateType, Author, Catalog, ParamDef, Product};
use kxewf::session::chantext::{parse_aks, AksRule};
use kxewf::session::Session;
use kxplant::principle::{dirty, Fail, Touch};
use kxsdk::plant::aggregates::{self, plant_key, PlantModel};
use kxsdk::{plant::rename, principle::label, principle::marks};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) type P = [f64; 2];

// ------------------------------------------------------------------ Catalog

/// Catalog folder: `<company>/Katalog`.
pub fn catalog_dir() -> PathBuf {
    crate::base::settings::catalog_dir()
}

pub(crate) fn open_catalog(katalog: Option<&str>) -> (PathBuf, Catalog) {
    let dir = katalog.map(str::trim).filter(|k| !k.is_empty()).map(PathBuf::from).unwrap_or_else(catalog_dir);
    let cat = Catalog::open(&dir);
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
        types: cat.types.clone(),
        products: cat.products.clone(),
        problems: cat.problems.clone(),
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

fn choices_of(cat: &Catalog) -> (Vec<AggregateChoice>, bool) {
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
    let (dir, mut cat) = open_catalog(get(&args, &["katalog", "dir", "ordner"]));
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
    cat.reload();
    if cat.types.is_empty() && cat.products.is_empty() {
        return out(w, true, format!("Kein Katalog in {}. „Startkatalog anlegen“ legt die 18 Aggregattypen als Entwurf an.", dir.display()), vec![]);
    }
    let q = get(&args, &["suche", "q", "filter"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    if !q.is_empty() {
        let hits = cat.search(&q, &kxcatalog::SearchOptions::default());
        let list: Vec<String> = hits.iter().take(6).map(|h| h.title.clone()).collect();
        let more = if hits.len() > 6 { format!(" … und {} weitere", hits.len() - 6) } else { String::new() };
        return out(w, true, format!("{} Treffer für „{q}“: {}{more}.", hits.len(), if list.is_empty() { "keine".to_string() } else { list.join("; ") }), vec![]);
    }
    let released = cat.types.iter().filter(|t| t.meta.status == kxcatalog::Status::Released).count();
    let drafts = cat.types.iter().filter(|t| t.meta.status == kxcatalog::Status::Draft).count();
    let off = cat.offline_since().map(|t| format!(", lokale Kopie vom {t}, nur lesbar")).unwrap_or_default();
    let prob = if cat.problems.is_empty() { String::new() } else { format!(", {} Datei(en) nicht lesbar", cat.problems.len()) };
    out(w, true, format!("Katalog {}: {} Aggregattypen ({released} freigegeben, {drafts} Entwurf), {} Produkte{off}{prob}.", dir.display(), cat.types.len(), cat.products.len()), vec![])
}

// ------------------------------------------------------------------ Changes to the plant model

/// A step on the model (and maybe on the schematic): undo point, `f`, on error the model back (the schematic only
/// if `Fail::dirty`), without a schematic change the point is dropped again. The model is saved afterwards.
pub(crate) fn plant_edit(w: &mut Workspace, f: impl FnOnce(&mut Session, &mut PlantModel) -> Result<(String, Touch), Fail>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.doc.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    if w.doc.ensure_kp().is_none() {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let before = w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant.clone();
    w.doc.checkpoint();
    // labels and data point marks hang on symbols of the schematic: undo takes them along
    w.doc.mark_side();
    let r = {
        let (Some(s), Some(kp)) = (w.doc.session.as_mut(), w.doc.kp.as_mut()) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
        f(s, &mut kp.plant)
    };
    match r {
        Err(e) => {
            // the model back first: the rollback writes the sidecar, and the half state must not land there
            w.doc.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant = before.clone();
            if e.dirty {
                w.rollback();
            } else {
                w.doc.drop_checkpoint();
            }
            w.doc.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant = before;
            out(w, false, e.msg, vec![])
        }
        Ok((msg, touch)) => {
            let model_changed = w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant != before;
            let changed = match touch {
                Touch::Nothing => {
                    w.doc.drop_checkpoint();
                    vec![]
                }
                Touch::All => {
                    w.doc.touch_all();
                    w.doc.page_nums()
                }
                Touch::Pages(p) => {
                    for n in &p {
                        w.doc.touch(*n);
                    }
                    p
                }
            };
            let mut msg = msg;
            if model_changed {
                if let Err(e) = save_kp(w) {
                    msg = format!("{msg} {e}");
                }
            }
            if model_changed || !changed.is_empty() {
                invalidate(w);
            }
            out(w, true, msg, changed)
        }
    }
}

/// Page a command acts on: `blatt=` from `arg`, else `None`.
pub(crate) fn page_arg(w: &Workspace, args: &[(String, String)]) -> Result<Option<i64>, String> {
    match get(args, &["blatt", "seite", "page"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => {
            let n: i64 = s.parse().map_err(|_| format!("Blattnummer „{s}“ ist keine Zahl."))?;
            if w.doc.session.as_ref().and_then(|x| x.doc(n)).is_none() {
                return Err(format!("Blatt {n} gibt es nicht."));
            }
            Ok(Some(n))
        }
    }
}

pub(crate) fn xy(args: &[(String, String)], keys: &[&str]) -> Result<Option<P>, String> {
    let Some(v) = get(args, keys).map(str::trim).filter(|s| !s.is_empty()) else { return Ok(None) };
    let p: Vec<f64> = v.split(',').filter_map(crate::base::num::parse_f64).collect();
    if p.len() == 2 && v.split(',').count() == 2 {
        Ok(Some([p[0], p[1]]))
    } else {
        Err(format!("Stelle „{v}“ verstehe ich nicht (erwartet: x,y in Punkten)."))
    }
}

// ------------------------------------------------------------------ Unit

/// Proposal for the dialog "Aggregat" on a page: plant, next free number, name of the type.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AggregateDefaults {
    pub anl: String,
    pub num: String,
    pub name: String,
    /// columns of the page (for "Spalte")
    pub columns: i64,
}

/// Plant of the page, next free number for `code` (through the model, all ever given and the column titles of the plant)
/// and the number of columns. `None` if the page does not exist.
pub fn aggregate_defaults(w: &Workspace, page: i64, code: &str, name: &str) -> Option<AggregateDefaults> {
    let s = w.doc.session.as_ref()?;
    let anl = plant_key(&s.page_settings(page)?.anl);
    let tags = aggregates::schema_tags(s, &anl);
    let num = w.doc.kp.as_ref().map(|k| k.plant.next_num(&anl, code, &tags)).unwrap_or_else(|| PlantModel::default().next_num(&anl, code, &tags));
    Some(AggregateDefaults { anl, num, name: name.to_string(), columns: s.columns(page).map(|c| c.2).unwrap_or(0) })
}

fn user_macro(name: &str) -> Option<PathBuf> {
    let direct = Path::new(name);
    if direct.is_file() {
        return Some(direct.to_path_buf());
    }
    let dir = crate::base::settings::company_dir().join("Makros");
    let f = if name.to_lowercase().ends_with(".ewd") { dir.join(name) } else { dir.join(format!("{name}.ewd")) };
    f.is_file().then_some(f)
}

/// `pr.aggregate` (unit from the catalog): creates a unit in the plant model (type from the catalog, next free
/// number, parameters) and on request writes the column title `PU001 Pumpe` on the page, a company macro below and a
/// principle symbol with label. Without `blatt` only the model changes.
///
/// `arg` (all optional except `typ`):
/// * `typ=PU` (AKS code or catalog id `aggr.pu`), `name=Heizgruppenpumpe` (else the type's name)
/// * `anlage=H12` (else the page's plant), `nummer=003` (else the next free one; taken ones are rejected)
/// * `param.drive=fu` (or `param=drive:fu`, several times; only deviations from the default are saved)
/// * `produkt=<catalog product>`, `katalog=<folder>`
/// * `blatt=24;spalte=2` (column title), `makro=<name|path>` (company macro below the title)
/// * `symbol=<id|auto>;x=..;y=..` (principle symbol at the spot; `auto` = the catalog type's symbol) with text group
///   (`aks=<AKS>`, else `<plant>.<tag>`); `datenpunkte=ja` also shows the required data points as circles
///
/// Dialog: types and parameters from `aggregate_choices`, proposal from `aggregate_defaults`, products from `catalog_overview`.
pub fn aggregate(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let page = match page_arg(w, &args) {
        Ok(p) => p,
        Err(e) => return out(w, false, e, vec![]),
    };
    let (_, cat) = open_catalog(get(&args, &["katalog", "dir"]));
    let (choices, from_catalog) = choices_of(&cat);
    let typ = get(&args, &["typ", "type", "code"]).or_else(|| bare(&args)).unwrap_or("").trim().to_string();
    if typ.is_empty() {
        return out(w, false, format!("Kein Typ angegeben (typ=PU). Angeboten: {}.", choices.iter().map(|c| c.code.as_str()).collect::<Vec<_>>().join(", ")), vec![]);
    }
    let Some(choice) = choices.iter().find(|c| c.code.eq_ignore_ascii_case(&typ) || c.type_id.as_deref().map(|i| i.eq_ignore_ascii_case(&typ)).unwrap_or(false)).cloned() else {
        return out(w, false, format!("Typ „{typ}“ gibt es nicht. Angeboten: {}.", choices.iter().map(|c| c.code.as_str()).collect::<Vec<_>>().join(", ")), vec![]);
    };
    if page.is_none() && get(&args, &["makro", "macro", "symbol", "sym"]).is_some() {
        return out(w, false, "Makro und Symbol brauchen ein Blatt (blatt=…).", vec![]);
    }
    // plant
    let page_anl = page.or(Some(w.view.sel_page())).and_then(|p| w.doc.session.as_ref().and_then(|s| s.page_settings(p))).map(|p| plant_key(&p.anl)).unwrap_or_default();
    let anl = get(&args, &["anlage", "anl"]).map(plant_key).filter(|a| !a.is_empty()).unwrap_or_else(|| page_anl.clone());
    if anl.is_empty() {
        return out(w, false, "Welche Anlage? Das Blatt hat keine Anlage (anlage=H12 angeben).", vec![]);
    }
    if let Some(page) = page.filter(|_| anl != page_anl) {
        return out(w, false, format!("Blatt {page} gehört zur Anlage ={page_anl}, nicht zu ={anl}: dort würde der Spaltentitel nicht zum Aggregat gefunden."), vec![]);
    }
    let name = get(&args, &["name", "bezeichnung"]).map(str::trim).filter(|n| !n.is_empty()).map(str::to_string).unwrap_or_else(|| choice.name.clone());
    let want_num = match get(&args, &["nummer", "num", "nr"]).map(str::trim).filter(|n| !n.is_empty()) {
        None => None,
        Some(n) => match rename::normalize_num(n) {
            Some(n) => Some(n),
            None => return out(w, false, format!("Nummer „{n}“ ist keine Zahl mit 1 bis 4 Ziffern."), vec![]),
        },
    };
    // parameters: only deviations from the default, and only allowed values
    let mut raw: Vec<(String, String)> = Vec::new();
    for (k, v) in &args {
        if let Some(key) = k.strip_prefix("param.").or_else(|| k.strip_prefix("p.")) {
            raw.push((key.to_string(), v.clone()));
        } else if k == "param" || k == "parameter" {
            match v.split_once(':') {
                Some((a, b)) => raw.push((a.trim().to_lowercase(), b.trim().to_string())),
                None => return out(w, false, format!("Parameter „{v}“: erwartet schlüssel:wert."), vec![]),
            }
        }
    }
    let mut params: BTreeMap<String, String> = BTreeMap::new();
    for (key, val) in raw {
        let Some(def) = choice.params.iter().find(|d| d.key.eq_ignore_ascii_case(&key)) else {
            let have = choice.params.iter().map(|d| d.key.as_str()).collect::<Vec<_>>().join(", ");
            return out(w, false, format!("Der Typ {} hat keinen Parameter „{key}“. Vorhanden: {}.", choice.code, if have.is_empty() { "keine" } else { &have }), vec![]);
        };
        if !def.choices.is_empty() && !def.choices.iter().any(|c| c == &val) {
            return out(w, false, format!("„{val}“ ist bei „{}“ nicht erlaubt (erlaubt: {}).", def.label, def.choices.join(", ")), vec![]);
        }
        if val.is_empty() || def.default.as_deref() == Some(val.as_str()) {
            continue;
        }
        params.insert(def.key.clone(), val);
    }
    // product
    let product = get(&args, &["produkt", "product"]).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
    if let Some(p) = &product {
        if from_catalog && cat.product(p).is_none() {
            return out(w, false, format!("Das Produkt „{p}“ gibt es im Katalog nicht."), vec![]);
        }
    }
    // page and column
    let column = match get(&args, &["spalte", "column"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => 1,
        Some(s) => match s.parse::<i64>() {
            Ok(c) => c,
            Err(_) => return out(w, false, format!("Spalte „{s}“ ist keine Zahl."), vec![]),
        },
    };
    if let Some(p) = page {
        let n = w.doc.session.as_ref().and_then(|s| s.columns(p)).map(|c| c.2).unwrap_or(0);
        if column < 1 || column > n {
            return out(w, false, format!("Blatt {p} hat {n} Spalten, Spalte {column} gibt es nicht."), vec![]);
        }
    }
    // macro
    let macro_file = match get(&args, &["makro", "macro"]).map(str::trim).filter(|m| !m.is_empty()) {
        None => None,
        Some(m) => match user_macro(m) {
            Some(f) => Some(f),
            None => return out(w, false, format!("Makro „{m}“ nicht gefunden (Ordner {}).", crate::base::settings::company_dir().join("Makros").display()), vec![]),
        },
    };
    // symbol (must be fetched from the library before the step)
    let sym = match get(&args, &["symbol", "sym"]).map(str::trim).filter(|m| !m.is_empty()) {
        None => None,
        Some(id) => {
            let id = if id.eq_ignore_ascii_case("auto") {
                match choice.symbol.clone() {
                    Some(i) => i,
                    None => return out(w, false, format!("Der Typ {} nennt im Katalog kein Prinzip-Symbol: symbol=<Kennung> angeben.", choice.code), vec![]),
                }
            } else {
                id.to_string()
            };
            let Some(info) = w.doc.book.find(&id) else { return out(w, false, format!("Symbol „{id}“ gibt es in den Bibliotheken nicht."), vec![]) };
            let Some(file) = w.doc.book.symbol(&info.path) else { return out(w, false, format!("Symbol „{id}“ lässt sich nicht lesen."), vec![]) };
            if !label::is_principle_symbol(&file) {
                return out(w, false, format!("„{id}“ ist kein Prinzip-Symbol (ohne Geräteart, mit Rohranschlüssen)."), vec![]);
            }
            let at = match xy_pair(&args) {
                Ok(Some(p)) => p,
                Ok(None) => return out(w, false, "Das Symbol braucht eine Stelle (x=…;y=…).", vec![]),
                Err(e) => return out(w, false, e, vec![]),
            };
            Some((file, at, info.name.clone()))
        }
    };
    let marks = get(&args, &["datenpunkte", "dp"]).map(crate::base::args::yes).unwrap_or(false);
    let aks_arg = get(&args, &["aks"]).map(str::trim).filter(|a| !a.is_empty()).map(str::to_string);
    let (type_id, version) = (choice.type_id.clone().unwrap_or_default(), choice.version);
    let code = choice.code.clone();
    let cat2 = cat.clone();
    plant_edit(w, move |s, m| {
        let tags = aggregates::schema_tags(s, &anl);
        let num = match &want_num {
            Some(n) => {
                let tag = format!("{code}{n}");
                if m.find_tag(&anl, &tag).is_some() || tags.contains(&tag) {
                    return Err(format!("{tag} gibt es in der Anlage ={anl} schon. Bitte eine andere Nummer wählen.").into());
                }
                n.clone()
            }
            None => m.next_num(&anl, &code, &tags),
        };
        let Some(id) = m.add_numbered(&anl, &code, &num, &name, &type_id, version, params.clone()) else { return Err(format!("{code}{num} gibt es in der Anlage ={anl} schon.").into()) };
        if let Some(a) = m.get_mut(id) {
            a.product_id = product.clone();
        }
        let tag = format!("{code}{num}");
        let title = format!("{tag} {name}").trim().to_string();
        let mut parts = vec![format!("Aggregat {title} in ={anl} angelegt")];
        let mut pages: Vec<i64> = Vec::new();
        if let Some(pg) = page {
            s.add_function_title(pg, column, &title).ok_or("Der Spaltentitel konnte nicht gesetzt werden.")?;
            pages.push(pg);
            // from here the page is touched: errors roll it back
            let d = |e: String| dirty(e);
            parts.push(format!("Titel in Spalte {column} von Blatt {pg}"));
            if let Some(f) = &macro_file {
                let clip = Session::macro_clipboard(f).map_err(|e| d(format!("Makro konnte nicht geladen werden: {e}")))?;
                let (x0, dx, _) = s.columns(pg).ok_or_else(|| d("Das Blatt hat keine Spalten.".into()))?;
                let top = s.doc(pg).map(|dc| dc.header().frame[1] + dc.header().frame[3]).ok_or_else(|| d("Das Blatt ist nicht geladen.".into()))?;
                let tx = ((x0 + (column - 1) as f64 * dx + 20.0) / 10.0).round() * 10.0;
                let ty = ((top - 100.0) / 10.0).round() * 10.0;
                let r = s.paste(pg, &clip, tx - clip.bbox[0], ty - clip.bbox[3]).ok_or_else(|| d("Das Makro liess sich nicht einsetzen.".into()))?;
                s.retag_pasted(pg, &r);
                s.number_pasted_terminals(pg, &r);
                parts.push("Makro eingesetzt".into());
            }
            if let Some((file, at, sname)) = &sym {
                let range = kxsdk::ops::place(s, pg, file, *at, None).map_err(|e| d(format!("Das Symbol liess sich nicht setzen: {e}")))?;
                let sn = range.first().and_then(|i| s.placement_of_object(pg, *i)).ok_or_else(|| d("Das Symbol hat keine Nummer.".into()))?;
                let aks = aks_arg.clone().unwrap_or_else(|| format!("{anl}.{tag}"));
                let chan = s.channel_report().map_err(|e| d(e.to_string()))?;
                let vals = label::values_for(s, m, &chan, &[], &aks);
                let tpl = label::clear_of_pipes(s, pg, sn, &label::starter_template());
                let label = label::create(s, pg, sn, &aks, &tpl, &vals).map_err(d)?;
                m.princ_labels.retain(|l| !(l.page == pg && l.sym == sn));
                m.princ_labels.push(label);
                parts.push(format!("{sname} mit Beschriftung {aks}"));
                if marks {
                    let want = marks::wanted(m, &cat2, &aks);
                    let mk = marks::create(s, pg, sn, &aks, &want).map_err(d)?;
                    parts.push(format!("{} Datenpunkte", mk.codes.len()));
                    m.dp_marks.push(mk);
                }
            }
        }
        let touch = if pages.is_empty() { Touch::Nothing } else { Touch::Pages(pages) };
        Ok((format!("{}.", parts.join("; ")), touch))
    })
}

pub(crate) fn xy_pair(args: &[(String, String)]) -> Result<Option<P>, String> {
    let (x, y) = (get(args, &["x"]), get(args, &["y"]));
    match (x, y) {
        (None, None) => xy(args, &["stelle", "at", "pos"]),
        (Some(x), Some(y)) => match (crate::base::num::parse_f64(x), crate::base::num::parse_f64(y)) {
            (Some(x), Some(y)) => Ok(Some([x, y])),
            _ => Err(format!("Stelle x={x};y={y} verstehe ich nicht (Zahlen in Punkten).")),
        },
        _ => Err("Stelle: x und y angeben.".into()),
    }
}

// ------------------------------------------------------------------ Data points at the symbol

/// Required data points (short code, text) of the unit with this AKS, from the catalog type and the unit's parameters.
pub fn datapoint_targets(w: &Workspace, aks: &str, katalog: Option<&Path>) -> Vec<(String, String)> {
    let (_, cat) = open_catalog(katalog.map(|p| p.to_str().unwrap_or("")));
    w.doc.kp.as_ref().map(|k| marks::wanted(&k.plant, &cat, aks)).unwrap_or_default()
}

/// `pr.datapoint` (data point): shows the required data points of a unit as small circles with short code (`B01`, `S01` …)
/// below its principle symbol, or hides them. The circles follow the symbol and the unit (`dpmarks`, noted in the
/// model). One undo step for the schematic.
///
/// `arg`: `aktion=zeigen|ausblenden|umschalten` (default `umschalten`); the symbol from the selection on the selection's page
/// or `blatt=24;symbol=<symbol number>`; `aks=<AKS>` (else the one of the symbol's text group), `katalog=<folder>`.
/// The symbol needs a text group with AKS (or `aks=`) and the unit a catalog type with data points.
pub fn datapoint(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let act = get(&args, &["aktion", "action"]).or_else(|| bare(&args)).unwrap_or("umschalten").to_lowercase();
    if !matches!(act.as_str(), "zeigen" | "ausblenden" | "umschalten") {
        return out(w, false, format!("Unbekannte Aktion „{act}“ (zeigen, ausblenden, umschalten)."), vec![]);
    }
    let page = match page_arg(w, &args) {
        Ok(p) => p.unwrap_or(w.view.sel_page()),
        Err(e) => return out(w, false, e, vec![]),
    };
    let sym = match get(&args, &["symbol", "sym"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => match s.parse::<kxmodel::PlacementId>() {
            Ok(n) => Some(n),
            Err(_) => return out(w, false, format!("Symbolnummer „{s}“ ist keine Zahl."), vec![]),
        },
        None => w.sel_ids().into_iter().find_map(|i| w.doc.session.as_ref().and_then(|s| s.placement_of_object(page, i))),
    };
    let Some(sym) = sym else { return out(w, false, "Zuerst ein Symbol im Prinzipschema wählen.", vec![]) };
    if w.doc.ensure_kp().is_none() {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let plant = &w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant;
    let shown = plant.dp_marks.iter().any(|d| d.page == page && d.sym == sym);
    let aks = get(&args, &["aks"])
        .map(str::trim)
        .filter(|a| !a.is_empty())
        .map(str::to_string)
        .or_else(|| plant.princ_labels.iter().find(|l| l.page == page && l.sym == sym).map(|l| l.aks.clone()).filter(|a| !a.is_empty()));
    let hide = act == "ausblenden" || (act == "umschalten" && shown);
    if hide {
        if !shown {
            return out(w, true, "Am Symbol stehen keine Datenpunkte.", vec![]);
        }
        return plant_edit(w, move |s, m| {
            let Some(i) = m.dp_marks.iter().position(|d| d.page == page && d.sym == sym) else { return Err("Keine Datenpunkte am Symbol.".into()) };
            let old = m.dp_marks.remove(i);
            let n = marks::remove(s, &old);
            Ok((format!("Datenpunkte {} ausgeblendet ({n} Objekte).", old.aks), Touch::Pages(vec![page])))
        });
    }
    if shown {
        return out(w, true, "Die Datenpunkte stehen schon am Symbol.", vec![]);
    }
    let Some(aks) = aks else { return out(w, false, "Das Symbol hat noch keine Beschriftung mit AKS (Aggregat zuweisen) – oder aks=… angeben.", vec![]) };
    let (_, cat) = open_catalog(get(&args, &["katalog", "dir"]));
    let want = marks::wanted(&w.doc.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant, &cat, &aks);
    if want.is_empty() {
        return out(w, false, format!("Zu {aks} gibt es keine Soll-Datenpunkte: das Aggregat braucht einen Katalogtyp mit Datenpunkten."), vec![]);
    }
    plant_edit(w, move |s, m| {
        let mk = marks::create(s, page, sym, &aks, &want).map_err(dirty)?;
        let n = mk.codes.len();
        m.dp_marks.push(mk);
        Ok((format!("Datenpunkte {aks} angezeigt ({n} Kreise). Sie folgen dem Symbol und dem Aggregat."), Touch::Pages(vec![page])))
    })
}

pub use crate::plant::pipecmd::*;
pub use crate::plant::recon::*;

/// AKS parts of a text like `H12.PU001` (help for UIs): levels, or empty if it is no AKS.
pub fn aks_levels(aks: &str) -> Vec<String> {
    parse_aks(aks, &AksRule::default()).map(|a| a.levels).unwrap_or_default()
}
