//! Principle diagram as commands: unit from the catalog, data points at the symbol and the catalog (data for the UI).
//! Domain logic in `kxplant::principle` and `kxsdk` (`plant`, `principle::label`, `principle::marks`). The pipe commands
//! and the reconciliation principle <-> circuit diagram <-> catalog are in `pipecmd` and `recon`, re-exported here.
//! Parameters come as text in `arg`: `key=value` separated by `;`.
//!
//! The plant model is in the project file (`Workspace::kp`, `<Name>.kx.json`) and is saved right after every
//! change. Its state is part of the undo step on both stores (`Side` on EWF, `PlantStep` on kloxy): a command that
//! changes schematic and model, or the model alone, is one step that takes back both. Numbers handed out stay used.
//! If a command fails, schematic and model are reset.
//!
//! The catalog is in the company folder (`<company>/Katalog`, `kxsdk::standard::company::default_dir`); `katalog=<folder>` in `arg`
//! overrides that, as does `firma=<folder>` for the media table.

mod catalog;
mod datapoint;

pub(crate) use catalog::open_catalog;
pub use catalog::{aggregate_choices, catalog, catalog_dir, catalog_overview, AggregateChoice, CatalogOverview};
pub(crate) use datapoint::xy_pair;
pub use datapoint::{aks_levels, datapoint, datapoint_targets};

use catalog::choices_of;

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::plant::io::{invalidate, save_kp};
use crate::workspace::Workspace;
use kxmodel::edit::EditError;
use kxplant::principle::{dirty, Fail, Touch};
use kxsdk::plant::aggregates::{self, plant_key, PlantModel};
use kxsdk::plant::sheets;
use kxsdk::sync::SyncStore;
use kxsdk::{plant::rename, principle::label, principle::marks, principle::view};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) type P = [f64; 2];

// ------------------------------------------------------------------ Changes to the plant model

/// A step on the model (and maybe on the schematic), on either store: undo point, `f`, on error the model back (the
/// schematic only if `Fail::dirty`), without a schematic change the point is dropped again. On an EWF project the model
/// is saved into the sidecar afterwards; on a kloxy project it is part of the project and of the undo step.
pub(crate) fn plant_edit(w: &mut Workspace, f: impl FnOnce(&mut dyn SyncStore, &mut PlantModel) -> Result<(String, Touch), Fail>) -> CommandOut {
    if !w.doc.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.doc.kloxy.is_some() {
        return plant_edit_kloxy(w, f);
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
                    // a change of the model alone is a step of its own, as on a kloxy project
                    if !model_changed {
                        w.doc.drop_checkpoint();
                    }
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

/// [`plant_edit`] on a kloxy project: the model is copied out of the project, changed, and put back inside the one undo
/// step of the edit; a failed step is taken back whole.
fn plant_edit_kloxy(w: &mut Workspace, f: impl FnOnce(&mut dyn SyncStore, &mut PlantModel) -> Result<(String, Touch), Fail>) -> CommandOut {
    let page = w.view.sel_page();
    let mut done: Option<(String, Touch)> = None;
    let mut failed: Option<Fail> = None;
    let r = w.doc.edit_kloxy(page, false, |k| {
        let mut plant = k.plant().clone();
        match f(k, &mut plant) {
            Ok(v) => {
                k.set_plant(plant);
                done = Some(v);
                Ok(())
            }
            Err(e) => {
                let msg = e.msg.clone();
                failed = Some(e);
                Err(EditError::Refused(msg))
            }
        }
    });
    match (r, done) {
        (Ok(_), Some((msg, touch))) => {
            let changed = match touch {
                Touch::Nothing => vec![],
                Touch::All => w.doc.page_nums(),
                Touch::Pages(p) => p,
            };
            for n in &changed {
                w.doc.touch(*n);
            }
            invalidate(w);
            out(w, true, msg, changed)
        }
        (Err(e), _) => {
            let msg = failed.map(|f| f.msg).unwrap_or_else(|| e.to_string());
            out(w, false, msg, vec![])
        }
        (Ok(_), None) => out(w, false, "Nichts geändert.", vec![]),
    }
}

/// Page a command acts on: `blatt=` from `arg`, else `None`.
pub(crate) fn page_arg(w: &Workspace, args: &[(String, String)]) -> Result<Option<i64>, String> {
    match get(args, &["blatt", "seite", "page"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => {
            let n: i64 = s.parse().map_err(|_| format!("Blattnummer „{s}“ ist keine Zahl."))?;
            if w.doc.model(n).is_none() {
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
    let s = w.doc.store()?;
    let anl = plant_key(&sheets::plant_and_place(s, page)?.0);
    let tags = aggregates::schema_tags(s, &anl);
    let num = w.doc.plant_model().map(|p| p.next_num(&anl, code, &tags)).unwrap_or_else(|| PlantModel::default().next_num(&anl, code, &tags));
    Some(AggregateDefaults { anl, num, name: name.to_string(), columns: sheets::columns(s, page).map(|c| c.2).unwrap_or(0) })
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
    let page_anl = page.or(Some(w.view.sel_page())).and_then(|p| w.doc.store().and_then(|s| sheets::plant_and_place(s, p))).map(|p| plant_key(&p.0)).unwrap_or_default();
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
        let n = w.doc.store().and_then(|s| sheets::columns(s, p)).map(|c| c.2).unwrap_or(0);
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
    // the channel texts the label values need, read before the step
    let chan = match &sym {
        Some(_) => match w.doc.chan_report() {
            Ok(c) => Some(c),
            Err(e) => return out(w, false, e, vec![]),
        },
        None => None,
    };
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
            sheets::add_function_title(s, pg, column, &title).ok_or("Der Spaltentitel konnte nicht gesetzt werden.")?;
            pages.push(pg);
            // from here the page is touched: errors roll it back
            let d = |e: String| dirty(e);
            parts.push(format!("Titel in Spalte {column} von Blatt {pg}"));
            if let Some(f) = &macro_file {
                let drawing = crate::draw::insert::load_drawing(f).map_err(|e| d(format!("Makro konnte nicht geladen werden: {e}")))?;
                let bbox = drawing.bbox().ok_or_else(|| d("Das Makro ist leer.".into()))?;
                let (x0, dx, _) = sheets::columns(s, pg).ok_or_else(|| d("Das Blatt hat keine Spalten.".into()))?;
                let top = view::model(s, pg).map(|m| m.header.frame[1] + m.header.frame[3]).ok_or_else(|| d("Das Blatt ist nicht geladen.".into()))?;
                let tx = ((x0 + (column - 1) as f64 * dx + 20.0) / 10.0).round() * 10.0;
                let ty = ((top - 100.0) / 10.0).round() * 10.0;
                let sheet = s.sheet_of(pg).ok_or_else(|| d("Das Blatt ist nicht geladen.".into()))?;
                let placed = kxsdk::wiring::drawing::place_drawing(s, sheet, &drawing, [tx - bbox[0], ty - bbox[3]]);
                if placed.objects.is_empty() {
                    return Err(d("Das Makro liess sich nicht einsetzen.".into()));
                }
                parts.push("Makro eingesetzt".into());
            }
            if let Some((file, at, sname)) = &sym {
                let range = kxsdk::ops::place(s, pg, file, *at, None).map_err(|e| d(format!("Das Symbol liess sich nicht setzen: {e}")))?;
                let sn = range.first().and_then(|i| view::placement_of(s, pg, *i)).ok_or_else(|| d("Das Symbol hat keine Nummer.".into()))?;
                let aks = aks_arg.clone().unwrap_or_else(|| format!("{anl}.{tag}"));
                let chan = chan.as_ref().ok_or_else(|| d("Keine Kanaltexte.".into()))?;
                let vals = label::values_for(s, m, chan, &[], &aks);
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

pub use crate::plant::pipecmd::*;
pub use crate::plant::recon::*;
