//! Prinzipschema als Befehle: Aggregat aus dem Katalog, Rohr, Datenpunkte am Symbol, Katalog (Daten für die Oberfläche)
//! und der Abgleich Prinzip ↔ Stromlauf ↔ Katalog. Fachlogik aus `msedit` (shell/structui.rs, shell/catalogui.rs,
//! panels/chantextui.rs, panels/reconcileui.rs, sheet/mediaui.rs) und `msproject` (`plant`, `reconcile`, `princlabel`,
//! `dpmarks`, `media`, `pipearrow`). Parameter kommen als Text in `arg`: `schlüssel=wert` getrennt durch `;`.
//!
//! Das Anlagenmodell liegt in der Projektdatei (`Workspace::kp`, `<Name>.schemagpt.json`) und wird nach jeder Änderung
//! sofort gespeichert. Der Rückgängig-Speicher des Kerns kennt nur das Schema: ein Befehl, der Schema und Modell ändert,
//! legt einen Schritt an, der das Schema zurücknimmt; das Modell bleibt dabei stehen (der Abgleich zeigt dann „Ansicht
//! fehlt“). Ein Befehl, der nur das Modell ändert, legt keinen Schritt an. Schlägt ein Befehl fehl, werden Schema und Modell
//! zurückgesetzt.
//!
//! Der Katalog liegt im Firmenordner (`<Firma>/Katalog`, `msproject::firma::default_dir`); `katalog=<Ordner>` im `arg`
//! überschreibt das, ebenso `firma=<Ordner>` für die Medientabelle.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::{all_pages, out};
use crate::plant::io::{ensure_kp, invalidate, save_kp};
use crate::workspace::Workspace;
use mscatalog::{AggregateType, Author, Catalog, ParamDef, Product};
use msformat::session::chantext::{parse_aks, AksRule};
use msformat::session::Session;
use msproject::plant::{self, plant_key, PlantModel};
use msproject::{dpmarks, princlabel, rename};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) type P = [f64; 2];

// ------------------------------------------------------------------ Katalog

/// Katalogordner: `<Firma>/Katalog`.
pub fn catalog_dir() -> PathBuf {
    crate::base::settings::catalog_dir()
}

pub(crate) fn open_catalog(katalog: Option<&str>) -> (PathBuf, Catalog) {
    let dir = katalog.map(str::trim).filter(|k| !k.is_empty()).map(PathBuf::from).unwrap_or_else(catalog_dir);
    let cat = Catalog::open(&dir);
    (dir, cat)
}

/// Der Katalog für die Oberfläche: alle Aggregattypen und Produkte mit ihren Daten (Parameter, Soll-Datenpunkte,
/// Anschlussbild). Die Typen sind `Serialize`, die Oberfläche zeigt Liste, Suche und „Als Aggregat einfügen“ daraus.
#[derive(Serialize, Clone, Debug)]
pub struct CatalogOverview {
    pub dir: String,
    /// der Ordner ist da (sonst ist der Katalog leer, `Startkatalog anlegen` bietet sich an)
    pub exists: bool,
    /// Zeitpunkt der lokalen Kopie, wenn der Ordner nicht erreichbar war (schreibgeschützt)
    pub offline: Option<String>,
    pub types: Vec<AggregateType>,
    pub products: Vec<Product>,
    /// Dateien, die sich nicht lesen liessen
    pub problems: Vec<String>,
}

/// Liest den Katalog (`None` = Katalogordner der Firma).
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

/// Ein Aggregattyp, den der Dialog „Aggregat“ anbietet: aus dem Katalog, sonst aus der eingebauten Liste (ohne Typbindung).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AggregateChoice {
    pub code: String,
    pub name: String,
    /// Katalogeintrag (`None` = eingebaute Liste)
    pub type_id: Option<String>,
    pub version: u32,
    pub params: Vec<ParamDef>,
    /// Prinzip-Symbol des Typs (Bibliotheks-Kennung), falls der Katalog eins nennt
    pub symbol: Option<String>,
}

fn rank(code: &str) -> usize {
    mscatalog::seed::default_types().iter().position(|t| t.code == code).unwrap_or(usize::MAX)
}

/// Typen für neue Aggregate: die freigegebenen des Katalogs (ohne Freigabe die Entwürfe), in der gewohnten Reihenfolge
/// (Pumpe, Ventilator, Klappe …); gibt es keinen Katalog, die eingebauten 18 Codes. Zweiter Wert: aus dem Katalog.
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
        let b = mscatalog::seed::default_types().into_iter().map(|t| AggregateChoice { code: t.code, name: t.name, type_id: None, version: 0, params: Vec::new(), symbol: None }).collect();
        return (b, false);
    }
    (v, true)
}

/// `pr.catalog` (Katalog öffnen): der Katalog selbst ist eine Oberflächenaktion; der Kern liefert die Daten
/// (`catalog_overview`, `aggregate_choices`) und diese Übersicht als Meldung. `arg`: `katalog=<Ordner>`, `suche=<Text>`
/// (Wörter in beliebiger Reihenfolge, Umlaute und Gross/Klein egal), `aktion=startkatalog` (legt den Ordner mit den 18
/// Aggregattypen als Entwurf an, nur wenn es noch keine Typen gibt). Ändert das Schema nicht.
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
        let hits = cat.search(&q, &mscatalog::SearchOptions::default());
        let list: Vec<String> = hits.iter().take(6).map(|h| h.title.clone()).collect();
        let more = if hits.len() > 6 { format!(" … und {} weitere", hits.len() - 6) } else { String::new() };
        return out(w, true, format!("{} Treffer für „{q}“: {}{more}.", hits.len(), if list.is_empty() { "keine".to_string() } else { list.join("; ") }), vec![]);
    }
    let released = cat.types.iter().filter(|t| t.meta.status == mscatalog::Status::Released).count();
    let drafts = cat.types.iter().filter(|t| t.meta.status == mscatalog::Status::Draft).count();
    let off = cat.offline_since().map(|t| format!(", lokale Kopie vom {t}, nur lesbar")).unwrap_or_default();
    let prob = if cat.problems.is_empty() { String::new() } else { format!(", {} Datei(en) nicht lesbar", cat.problems.len()) };
    out(w, true, format!("Katalog {}: {} Aggregattypen ({released} freigegeben, {drafts} Entwurf), {} Produkte{off}{prob}.", dir.display(), cat.types.len(), cat.products.len()), vec![])
}

// ------------------------------------------------------------------ Änderungen am Anlagenmodell

/// Was ein Befehl am Schema berührt hat.
pub(crate) enum Touch {
    Nothing,
    All,
    Pages(Vec<i64>),
}

/// Fehler eines Schritts. `dirty`: das Schema ist vielleicht schon angefasst (zurückrollen); sonst ist nichts geschehen
/// und der Rückgängig-Punkt wird einfach weggenommen. `String` und `&str` gelten als „nichts geschehen“.
pub(crate) struct Fail {
    pub(crate) msg: String,
    pub(crate) dirty: bool,
}

impl From<String> for Fail {
    fn from(msg: String) -> Fail {
        Fail { msg, dirty: false }
    }
}

impl From<&str> for Fail {
    fn from(msg: &str) -> Fail {
        Fail { msg: msg.to_string(), dirty: false }
    }
}

pub(crate) fn dirty(msg: impl Into<String>) -> Fail {
    Fail { msg: msg.into(), dirty: true }
}

/// Ein Schritt am Modell (und vielleicht am Schema): Rückgängig-Punkt, `f`, bei Fehler das Modell zurück (das Schema nur,
/// wenn `Fail::dirty`), ohne Schemaänderung den Punkt wieder weg. Das Modell wird danach gespeichert.
pub(crate) fn plant_edit(w: &mut Workspace, f: impl FnOnce(&mut Session, &mut PlantModel) -> Result<(String, Touch), Fail>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    if w.session.as_ref().map(|s| s.project().is_none()).unwrap_or(true) {
        return out(w, false, "Das braucht ein Projekt mit Blättern (Projektschema).", vec![]);
    }
    if !ensure_kp(w) {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let before = w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant.clone();
    w.checkpoint();
    // Beschriftungen und Datenpunkt-Marken hängen an Symbolen des Schemas: Rückgängig nimmt sie mit
    w.mark_side();
    let r = {
        let (Some(s), Some(kp)) = (w.session.as_mut(), w.kp.as_mut()) else { return out(w, false, "Kein Schema geöffnet.", vec![]) };
        f(s, &mut kp.plant)
    };
    match r {
        Err(e) => {
            // zuerst das Modell zurück: der Rollback schreibt den Sidecar, und dort darf der halbe Stand nicht landen
            w.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant = before.clone();
            if e.dirty {
                w.rollback();
            } else {
                w.drop_checkpoint();
            }
            w.kp.as_mut().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant = before;
            out(w, false, e.msg, vec![])
        }
        Ok((msg, touch)) => {
            let model_changed = w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant != before;
            let changed = match touch {
                Touch::Nothing => {
                    w.drop_checkpoint();
                    vec![]
                }
                Touch::All => {
                    w.touch_all();
                    all_pages(w)
                }
                Touch::Pages(p) => {
                    for n in &p {
                        w.touch(*n);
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

/// Blatt, auf das ein Befehl wirkt: `blatt=` aus dem `arg`, sonst `None`.
pub(crate) fn page_arg(w: &Workspace, args: &[(String, String)]) -> Result<Option<i64>, String> {
    match get(args, &["blatt", "seite", "page"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => Ok(None),
        Some(s) => {
            let n: i64 = s.parse().map_err(|_| format!("Blattnummer „{s}“ ist keine Zahl."))?;
            if w.session.as_ref().and_then(|x| x.doc(n)).is_none() {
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

// ------------------------------------------------------------------ Aggregat

/// Vorschlag für den Dialog „Aggregat“ auf einem Blatt: Anlage, nächste freie Nummer, Bezeichnung des Typs.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct AggregateDefaults {
    pub anl: String,
    pub num: String,
    pub name: String,
    /// Spalten des Blatts (für „Spalte“)
    pub columns: i64,
}

/// Anlage des Blatts, nächste freie Nummer für `code` (über das Modell, alle je vergebenen und die Spaltentitel der Anlage)
/// und die Anzahl Spalten. `None`, wenn es das Blatt nicht gibt.
pub fn aggregate_defaults(w: &Workspace, page: i64, code: &str, name: &str) -> Option<AggregateDefaults> {
    let s = w.session.as_ref()?;
    let anl = plant_key(&s.page_settings(page)?.anl);
    let tags = plant::schema_tags(s, &anl);
    let num = w.kp.as_ref().map(|k| k.plant.next_num(&anl, code, &tags)).unwrap_or_else(|| PlantModel::default().next_num(&anl, code, &tags));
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

/// `pr.aggregate` (Aggregat aus dem Katalog): legt ein Aggregat im Anlagenmodell an (Typ aus dem Katalog, nächste freie
/// Nummer, Parameter) und schreibt auf Wunsch den Spaltentitel `PU001 Pumpe` aufs Blatt, ein Firmenmakro darunter und ein
/// Prinzip-Symbol mit Beschriftung. Ohne `blatt` ändert sich nur das Modell.
///
/// `arg` (alles ausser `typ` optional):
/// * `typ=PU` (AKS-Code oder Katalog-Kennung `aggr.pu`), `name=Heizgruppenpumpe` (sonst Name des Typs)
/// * `anlage=H12` (sonst die Anlage des Blatts), `nummer=003` (sonst die nächste freie; belegte werden abgelehnt)
/// * `param.drive=fu` (oder `param=drive:fu`, mehrmals; nur Abweichungen vom Vorgabewert werden gespeichert)
/// * `produkt=<Katalog-Produkt>`, `katalog=<Ordner>`
/// * `blatt=24;spalte=2` (Spaltentitel), `makro=<Name|Pfad>` (Firmenmakro unter dem Titel)
/// * `symbol=<Kennung|auto>;x=..;y=..` (Prinzip-Symbol an der Stelle; `auto` = das Symbol des Katalogtyps) mit Textgruppe
///   (`aks=<AKS>`, sonst `<Anlage>.<Kennzeichen>`); `datenpunkte=ja` zeigt dazu die Soll-Datenpunkte als Kreise
///
/// Dialog: Typen und Parameter aus `aggregate_choices`, Vorschlag aus `aggregate_defaults`, Produkte aus `catalog_overview`.
pub fn aggregate(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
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
    // Anlage
    let page_anl = page.or(Some(w.sel_page)).and_then(|p| w.session.as_ref().and_then(|s| s.page_settings(p))).map(|p| plant_key(&p.anl)).unwrap_or_default();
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
    // Parameter: nur Abweichungen vom Vorgabewert, und nur erlaubte Werte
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
    // Produkt
    let product = get(&args, &["produkt", "product"]).map(str::trim).filter(|p| !p.is_empty()).map(str::to_string);
    if let Some(p) = &product {
        if from_catalog && cat.product(p).is_none() {
            return out(w, false, format!("Das Produkt „{p}“ gibt es im Katalog nicht."), vec![]);
        }
    }
    // Blatt und Spalte
    let column = match get(&args, &["spalte", "column"]).map(str::trim).filter(|s| !s.is_empty()) {
        None => 1,
        Some(s) => match s.parse::<i64>() {
            Ok(c) => c,
            Err(_) => return out(w, false, format!("Spalte „{s}“ ist keine Zahl."), vec![]),
        },
    };
    if let Some(p) = page {
        let n = w.session.as_ref().and_then(|s| s.columns(p)).map(|c| c.2).unwrap_or(0);
        if column < 1 || column > n {
            return out(w, false, format!("Blatt {p} hat {n} Spalten, Spalte {column} gibt es nicht."), vec![]);
        }
    }
    // Makro
    let macro_file = match get(&args, &["makro", "macro"]).map(str::trim).filter(|m| !m.is_empty()) {
        None => None,
        Some(m) => match user_macro(m) {
            Some(f) => Some(f),
            None => return out(w, false, format!("Makro „{m}“ nicht gefunden (Ordner {}).", crate::base::settings::company_dir().join("Makros").display()), vec![]),
        },
    };
    // Symbol (muss vor dem Schritt aus der Bibliothek geholt werden)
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
            let Some(info) = w.book.find(&id) else { return out(w, false, format!("Symbol „{id}“ gibt es in den Bibliotheken nicht."), vec![]) };
            let Some(file) = w.book.symbol(&info.path) else { return out(w, false, format!("Symbol „{id}“ lässt sich nicht lesen."), vec![]) };
            if !princlabel::is_principle_symbol(&file) {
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
        let tags = plant::schema_tags(s, &anl);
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
            // ab hier ist das Blatt angefasst: Fehler rollen es zurück
            let d = |e: String| dirty(e);
            parts.push(format!("Titel in Spalte {column} von Blatt {pg}"));
            if let Some(f) = &macro_file {
                let clip = Session::macro_clipboard(f).map_err(|e| d(format!("Makro konnte nicht geladen werden: {e}")))?;
                let (x0, dx, _) = s.columns(pg).ok_or_else(|| d("Das Blatt hat keine Spalten.".into()))?;
                let top = s.doc(pg).map(|dc| dc.header().frame[1] + dc.header().frame[3]).ok_or_else(|| d("Das Blatt ist nicht geladen.".into()))?;
                let tx = ((x0 + (column - 1) as f64 * dx + 20.0) / 10.0).round() * 10.0;
                let ty = ((top - 100.0) / 10.0).round() * 10.0;
                let r = s.paste(pg, &clip, tx - clip.bbox[0], ty - clip.bbox[3]).ok_or_else(|| d("Das Makro liess sich nicht einsetzen.".into()))?;
                s.retag_pasted(pg, r.clone());
                s.number_pasted_terminals(pg, r);
                parts.push("Makro eingesetzt".into());
            }
            if let Some((file, at, sname)) = &sym {
                let range = s.place_symbol(pg, file, *at, None).ok_or_else(|| d("Das Symbol liess sich nicht setzen.".into()))?;
                let sn = s
                    .doc(pg)
                    .and_then(|dc| range.clone().find(|i| dc.objects[*i].raw_kind() == "Symb").and_then(|i| dc.objects[i].raw_int("sym")))
                    .ok_or_else(|| d("Das Symbol hat keine Nummer.".into()))?;
                let aks = aks_arg.clone().unwrap_or_else(|| format!("{anl}.{tag}"));
                let chan = {
                    let pot = s.potentials().map_err(|e| d(e.to_string()))?;
                    s.channel_report_with(&pot, &AksRule::default())
                };
                let vals = princlabel::values_for(s, m, &chan, &[], &aks);
                let tpl = princlabel::clear_of_pipes(s, pg, sn, &princlabel::starter_template());
                let label = princlabel::create(s, pg, sn, &aks, &tpl, &vals).map_err(d)?;
                m.princ_labels.retain(|l| !(l.page == pg && l.sym == sn));
                m.princ_labels.push(label);
                parts.push(format!("{sname} mit Beschriftung {aks}"));
                if marks {
                    let want = dpmarks::wanted(m, &cat2, &aks);
                    let mk = dpmarks::create(s, pg, sn, &aks, &want).map_err(d)?;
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

// ------------------------------------------------------------------ Datenpunkte am Symbol

/// Soll-Datenpunkte (Kürzel, Text) des Aggregats mit dieser AKS, aus dem Katalogtyp und den Parametern des Aggregats.
pub fn datapoint_targets(w: &Workspace, aks: &str, katalog: Option<&Path>) -> Vec<(String, String)> {
    let (_, cat) = open_catalog(katalog.map(|p| p.to_str().unwrap_or("")));
    w.kp.as_ref().map(|k| dpmarks::wanted(&k.plant, &cat, aks)).unwrap_or_default()
}

/// `pr.datapoint` (Datenpunkt): zeigt die Soll-Datenpunkte eines Aggregats als kleine Kreise mit Kürzel (`B01`, `S01` …)
/// unter seinem Prinzip-Symbol, oder blendet sie aus. Die Kreise folgen dem Symbol und dem Aggregat (`dpmarks`, im Modell
/// vermerkt). Ein Rückgängig-Schritt für das Schema.
///
/// `arg`: `aktion=zeigen|ausblenden|umschalten` (Vorgabe `umschalten`); das Symbol aus der Auswahl auf dem Blatt der Auswahl
/// oder `blatt=24;symbol=<Symbolnummer>`; `aks=<AKS>` (sonst die der Textgruppe des Symbols), `katalog=<Ordner>`.
/// Das Symbol braucht eine Textgruppe mit AKS (oder `aks=`) und das Aggregat einen Katalogtyp mit Datenpunkten.
pub fn datapoint(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    if !w.is_open() {
        return out(w, false, "Kein Schema geöffnet.", vec![]);
    }
    let args = parse_args(arg);
    let act = get(&args, &["aktion", "action"]).or_else(|| bare(&args)).unwrap_or("umschalten").to_lowercase();
    if !matches!(act.as_str(), "zeigen" | "ausblenden" | "umschalten") {
        return out(w, false, format!("Unbekannte Aktion „{act}“ (zeigen, ausblenden, umschalten)."), vec![]);
    }
    let page = match page_arg(w, &args) {
        Ok(p) => p.unwrap_or(w.sel_page),
        Err(e) => return out(w, false, e, vec![]),
    };
    let sym = match get(&args, &["symbol", "sym"]).map(str::trim).filter(|s| !s.is_empty()) {
        Some(s) => match s.parse::<i64>() {
            Ok(n) => Some(n),
            Err(_) => return out(w, false, format!("Symbolnummer „{s}“ ist keine Zahl."), vec![]),
        },
        None => w.selection.iter().find_map(|i| w.session.as_ref().and_then(|s| s.sym_of_object(page, *i))),
    };
    let Some(sym) = sym else { return out(w, false, "Zuerst ein Symbol im Prinzipschema wählen.", vec![]) };
    if !ensure_kp(w) {
        return out(w, false, "Das braucht ein geöffnetes Schema.", vec![]);
    }
    let plant = &w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant;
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
            let n = dpmarks::remove(s, &old);
            Ok((format!("Datenpunkte {} ausgeblendet ({n} Objekte).", old.aks), Touch::Pages(vec![page])))
        });
    }
    if shown {
        return out(w, true, "Die Datenpunkte stehen schon am Symbol.", vec![]);
    }
    let Some(aks) = aks else { return out(w, false, "Das Symbol hat noch keine Beschriftung mit AKS (Aggregat zuweisen) – oder aks=… angeben.", vec![]) };
    let (_, cat) = open_catalog(get(&args, &["katalog", "dir"]));
    let want = dpmarks::wanted(&w.kp.as_ref().expect("Anlagenmodell vorhanden: ensure_kp weiter oben").plant, &cat, &aks);
    if want.is_empty() {
        return out(w, false, format!("Zu {aks} gibt es keine Soll-Datenpunkte: das Aggregat braucht einen Katalogtyp mit Datenpunkten."), vec![]);
    }
    plant_edit(w, move |s, m| {
        let mk = dpmarks::create(s, page, sym, &aks, &want).map_err(dirty)?;
        let n = mk.codes.len();
        m.dp_marks.push(mk);
        Ok((format!("Datenpunkte {aks} angezeigt ({n} Kreise). Sie folgen dem Symbol und dem Aggregat."), Touch::Pages(vec![page])))
    })
}

pub use crate::plant::pipecmd::*;
pub use crate::plant::recon::*;

/// AKS-Teile eines Texts wie `H12.PU001` (Hilfe für Oberflächen): Ebenen, oder leer wenn es keine AKS ist.
pub fn aks_levels(aks: &str) -> Vec<String> {
    parse_aks(aks, &AksRule::default()).map(|a| a.levels).unwrap_or_default()
}
