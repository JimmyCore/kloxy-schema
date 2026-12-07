//! Artikel als Kernfunktionen.
//!
//! * **Artikelstamm**: der Firmenkatalog (`mscatalog`) ist der Artikelstamm der Firma: Aggregate mit Aggregattyp und
//!   Elektroartikel ohne (Schütz, Klemme). Preis mit Stand, Lieferant, Artikelnummer, Bezeichnung, Artikelgruppe und
//!   Bemerkung stehen am Produkt. Die Artikeldaten von EWF (`Artikeldaten/*.txt`) bleiben Lesequelle: Sie erscheinen in
//!   der Tabelle und in der Suche mit ihrer Herkunft; wer eine Zelle ändert, übernimmt den Artikel in den Katalog.
//! * **Firmenliste**: die alte `schemagpt-preise.csv` wird beim ersten Lesen einmal in den Katalog übernommen (Merker
//!   `firmenliste-uebernommen.txt` im Katalog); die Datei bleibt als Sicherung liegen.
//! * **Einlesen** (CSV, Excel, BMEcat) geht über den Import des Katalogs (`catalog_edit::import_preview`/`import_apply`):
//!   ein Leser für alles. Ausgeben als CSV, Excel oder BMEcat.
//! * **Gerät**: `dev.type` (Artikeltyp aus Artikeldaten und Katalog wählen), `dev.article` (Produkt des Katalogs zuweisen:
//!   Typ und Anschlussbezeichnungen) und `dev.aux` (Hilfskontaktblock einem anderen Schütz zuordnen). Jeder Befehl ist ein
//!   Rückgängig-Schritt und wirkt auf das gewählte Gerät.
//! * **Symbolsuche** (Plan S8.5): `find_articles` findet Artikel nach Typ, Artikelnummer, Hersteller, Bezeichnung und
//!   Gruppe (dieselbe Logik wie die Typwahl), je mit dem Symbol, das `tool.place.article` an den Zeiger hängt.

use crate::base::args::{bare, get, parse_args};
use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use mscatalog::import::{self, ImportOptions, RowOutcome, Table};
use mscatalog::{Catalog, Meta, Product, Status};
use msformat::library::{load_articles, symbol_article_group, Article};
use msformat::pricelist;
use msproject::articleconn;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

// ================================================================== Quellen

/// Wo die Artikel herkommen. Alles `None`: die Vorgaben (Artikeldaten neben den Bibliotheken, Firmenordner,
/// Firmenkatalog). Die Tests geben Temp-Ordner an.
#[derive(Clone, Debug, Default)]
pub struct ArtSources {
    pub articles_dir: Option<PathBuf>,
    pub company_dir: Option<PathBuf>,
    pub catalog_dir: Option<PathBuf>,
}

impl ArtSources {
    fn articles(&self) -> Option<PathBuf> {
        self.articles_dir
            .clone()
            .or_else(crate::base::settings::articles_dir)
            .or_else(|| crate::base::symbols::library_paths().first().and_then(|l| l.parent()).map(|p| p.join("Artikeldaten")))
            .filter(|p| p.is_dir())
    }

    fn catalog(&self) -> PathBuf {
        self.catalog_dir.clone().unwrap_or_else(crate::plant::principle::catalog_dir)
    }

    fn company(&self) -> PathBuf {
        self.company_dir.clone().filter(|d| !d.as_os_str().is_empty()).unwrap_or_else(crate::docs::projdata::company_dir)
    }
}

type ArticleCache = Option<(PathBuf, std::time::SystemTime, Arc<Vec<Article>>)>;
static ARTICLES: Mutex<ArticleCache> = Mutex::new(None);

/// Neueste Änderungszeit der Dateien eines Ordners (Merkmal, ob die Artikeldaten neu gelesen werden müssen).
fn stamp(dir: &Path) -> std::time::SystemTime {
    std::fs::read_dir(dir).map(|r| r.flatten().filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok())).max().unwrap_or(std::time::UNIX_EPOCH)).unwrap_or(std::time::UNIX_EPOCH)
}

/// Artikeldaten der Hersteller (`Artikeldaten/*.txt`), zwischengespeichert bis sich eine Datei ändert.
pub fn articles_data(src: &ArtSources) -> Arc<Vec<Article>> {
    let Some(dir) = src.articles() else { return Arc::new(vec![]) };
    let st = stamp(&dir);
    if let Ok(g) = ARTICLES.lock() {
        if let Some((d, s, v)) = g.as_ref() {
            if *d == dir && *s == st {
                return v.clone();
            }
        }
    }
    let v = Arc::new(load_articles(&dir));
    if let Ok(mut g) = ARTICLES.lock() {
        *g = Some((dir, st, v.clone()));
    }
    v
}

// ================================================================== Firmenliste → Katalog (einmal)

/// Die alte Artikelliste der Firma (`schemagpt-preise.csv` im Firmenordner).
pub fn price_file(dir: Option<&Path>) -> PathBuf {
    dir.filter(|d| !d.as_os_str().is_empty()).map(Path::to_path_buf).unwrap_or_else(crate::docs::projdata::company_dir).join("schemagpt-preise.csv")
}

/// Merker im Katalog: die Firmenliste ist übernommen.
pub const MIGRATED: &str = "firmenliste-uebernommen.txt";

/// Übernimmt die alte Firmenliste einmal in den Katalog: jede Zeile wird ein Produkt (freigegeben; ohne Aggregattyp,
/// wo die Liste keinen kennt), vorhandene Produkte desselben Typs werden ergänzt. Gelesen wird mit dem Leser des
/// Katalog-Imports (Trennzeichen, Anführungszeichen, Zeilenumbrüche in Zellen, UTF-8/UTF-16/Windows-1252). Die Datei
/// bleibt liegen. `Ok(None)`: nichts zu tun (schon übernommen oder keine Liste).
pub fn migrate_company_list(src: &ArtSources) -> Result<Option<String>, String> {
    let root = src.catalog();
    let file = price_file(Some(&src.company()));
    if root.join(MIGRATED).is_file() || !file.is_file() {
        return Ok(None);
    }
    let bytes = std::fs::read(&file).map_err(|e| format!("Firmenliste {} nicht lesbar: {e}", file.display()))?;
    let mut rows = import::parse_rows(&import::decode_text(&bytes));
    for r in rows.iter_mut() {
        for c in r.iter_mut() {
            *c = pricelist::unguard_cell(c);
        }
    }
    let header = import::guess_header(&rows);
    let table = Table::from_rows(rows, header);
    let mapping = import::auto_mapping(&table.headers);
    // eine Liste ohne Typ-Spalte ist kaputt: nichts übernehmen, nichts merken, die Datei bleibt, wie sie ist
    if !mapping.fields.values().any(|f| *f == import::Field::Typ) {
        return Err(format!("Firmenliste {} nicht lesbar: keine Spalte „Typ“ (Spalten: {}).", file.display(), table.headers.join(", ")));
    }
    let mut cat = Catalog::open(&root);
    let date = crate::edit::catalog_import::file_date(&file.display().to_string());
    let mut plan = import::plan(&cat, &table, &ImportOptions { mapping, default_code: None, price_date: Some(date) });
    // die Liste ist in Gebrauch: neue Artikel gleich freigegeben
    for o in plan.outcomes.iter_mut() {
        if let RowOutcome::New { product, .. } = o {
            product.meta.status = Status::Released;
            product.etim = pricelist::tidy_etim(&product.etim);
        }
    }
    let (_, _, unchanged, skipped) = plan.counts();
    let r = import::apply(&mut cat, &plan, &crate::edit::catalog_edit::author(), "Firmenliste");
    if !r.failed.is_empty() {
        return Err(format!("Firmenliste nicht ganz übernommen: {}", r.failed.iter().map(|(id, e)| format!("{id}: {e}")).collect::<Vec<_>>().join("; ")));
    }
    let msg = format!(
        "Firmenliste {} in den Katalog übernommen: {} neu, {} ergänzt, {} schon vorhanden, {} übersprungen. Die Datei bleibt als Sicherung liegen.",
        file.display(),
        r.added,
        r.updated,
        unchanged,
        skipped
    );
    std::fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    std::fs::write(root.join(MIGRATED), &msg).map_err(|e| format!("Merker nicht schreibbar: {e}"))?;
    Ok(Some(msg))
}

/// Katalog öffnen; die Firmenliste ist vorher übernommen (Fehler dabei hindern das Lesen nicht).
fn catalog_of(src: &ArtSources) -> Catalog {
    let _ = migrate_company_list(src);
    Catalog::open(&src.catalog())
}

/// Preise, Lieferanten und Artikelnummern des Artikelstamms nach Typ (für die Bauteilliste). Abgekündigte zählen nicht.
pub fn price_map(src: &ArtSources) -> std::collections::HashMap<String, msformat::session::cabinet::PriceEntry> {
    let cat = catalog_of(src);
    let mut m = std::collections::HashMap::new();
    for p in cat.products.iter().filter(|p| p.meta.status != Status::Deprecated && !p.typ.trim().is_empty()) {
        // bei gleichem Typ zweier Hersteller gilt der freigegebene
        let e = msformat::session::cabinet::PriceEntry {
            price: p.price,
            supplier: p.supplier.trim().to_string(),
            etim: p.etim.trim().to_string(),
            article_no: p.article_no.trim().to_string(),
            name: p.name.trim().to_string(),
            maker: p.maker.trim().to_string(),
        };
        let released = p.meta.status == Status::Released;
        m.entry(p.typ.trim().to_string())
            .and_modify(|x: &mut (bool, _)| {
                if released && !x.0 {
                    *x = (true, e.clone())
                }
            })
            .or_insert((released, e));
    }
    m.into_iter().map(|(k, (_, e))| (k, e)).collect()
}

// ================================================================== Artikeltabelle (Reiter „Artikel“)

/// Herkunft einer Zeile.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ArtOrigin {
    /// Produkt des Katalogs (Artikelstamm)
    Katalog,
    /// Artikeldaten von EWF (nur lesen; Ändern übernimmt den Artikel in den Katalog)
    Artikeldaten,
}

/// Eine Zeile der Artikeltabelle.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ArticleItem {
    /// Kennung des Produkts; bei Artikeldaten der Typ
    pub id: String,
    pub origin: ArtOrigin,
    pub maker: String,
    pub typ: String,
    pub article_no: String,
    pub name: String,
    pub group: String,
    pub price: Option<f64>,
    pub price_date: String,
    pub supplier: String,
    pub etim: String,
    pub note: String,
    pub status: Status,
    /// AKS-Code und Name des Aggregattyps, leer bei Elektroartikeln
    pub aggregate: String,
    /// Stand des Produkts (für das Speichern ohne Überschreiben fremder Änderungen)
    pub version: u32,
}

/// Die Artikeltabelle.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ArticleTable {
    pub items: Vec<ArticleItem>,
    /// Ordner des Katalogs
    pub catalog: String,
    /// Meldung der Übernahme der Firmenliste (nur beim ersten Mal)
    pub migrated: Option<String>,
    /// Fehler der Übernahme (die Tabelle zeigt trotzdem, was da ist)
    pub error: Option<String>,
    /// der Katalog ist gerade nur als lokale Kopie da: nichts änderbar
    pub read_only: bool,
}

fn item_of(cat: &Catalog, p: &Product) -> ArticleItem {
    ArticleItem {
        id: p.meta.id.clone(),
        origin: ArtOrigin::Katalog,
        maker: p.maker.clone(),
        typ: p.typ.clone(),
        article_no: p.article_no.clone(),
        name: p.name.clone(),
        group: p.group.clone(),
        price: p.price,
        price_date: p.price_date.clone(),
        supplier: p.supplier.clone(),
        etim: p.etim.clone(),
        note: p.note.clone(),
        status: p.meta.status,
        aggregate: cat.aggregate_type(&p.aggregate_type).map(|t| format!("{} {}", t.code, t.name)).unwrap_or_default(),
        version: p.meta.version,
    }
}

fn item_of_ewf(a: &Article) -> ArticleItem {
    let field = |k: &str| a.fields.iter().find(|(n, _)| n.eq_ignore_ascii_case(k)).map(|(_, v)| v.trim().to_string()).unwrap_or_default();
    ArticleItem {
        id: a.typ.clone(),
        origin: ArtOrigin::Artikeldaten,
        maker: a.maker.clone(),
        typ: a.typ.clone(),
        article_no: String::new(),
        name: a.name.clone(),
        group: a.group.clone(),
        price: import::parse_number(&field("Preis")),
        price_date: String::new(),
        supplier: field("Lieferant"),
        etim: field("ETIM"),
        note: String::new(),
        status: Status::Released,
        aggregate: String::new(),
        version: 0,
    }
}

/// Alle Artikel: die Produkte des Katalogs, dazu die Artikeldaten, deren Typ der Katalog nicht kennt. Sortiert nach
/// Hersteller und Typ.
pub fn article_table(src: &ArtSources) -> ArticleTable {
    let (migrated, error) = match migrate_company_list(src) {
        Ok(m) => (m, None),
        Err(e) => (None, Some(e)),
    };
    let cat = Catalog::open(&src.catalog());
    let mut items: Vec<ArticleItem> = cat.products.iter().map(|p| item_of(&cat, p)).collect();
    let known: std::collections::HashSet<String> = cat.products.iter().map(|p| p.typ.trim().to_lowercase()).collect();
    let mut seen = std::collections::HashSet::new();
    for a in articles_data(src).iter() {
        let k = a.typ.trim().to_lowercase();
        if k.is_empty() || known.contains(&k) || !seen.insert(k) {
            continue;
        }
        items.push(item_of_ewf(a));
    }
    items.sort_by(|a, b| (a.maker.to_lowercase(), a.typ.to_lowercase()).cmp(&(b.maker.to_lowercase(), b.typ.to_lowercase())));
    ArticleTable { items, catalog: src.catalog().display().to_string(), migrated, error, read_only: cat.offline_since().is_some() }
}

/// Feld einer Zeile, das sich in der Tabelle ändern lässt.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ArtField {
    Maker,
    Typ,
    ArticleNo,
    Name,
    Group,
    Price,
    PriceDate,
    Supplier,
    Etim,
    Note,
    Status,
}

fn today() -> String {
    mscatalog::store::now_iso().chars().take(10).collect()
}

fn set_field(p: &mut Product, field: ArtField, value: &str) -> Result<(), String> {
    let v = value.trim().to_string();
    match field {
        ArtField::Maker => p.maker = v,
        ArtField::Typ => {
            if v.is_empty() {
                return Err("Der Typ darf nicht leer sein.".into());
            }
            p.typ = v
        }
        ArtField::ArticleNo => p.article_no = v,
        ArtField::Name => p.name = v,
        ArtField::Group => p.group = v,
        ArtField::Price => {
            let new = if v.is_empty() { None } else { Some(import::parse_number(&v).ok_or_else(|| format!("Preis „{v}“ nicht lesbar."))?) };
            if new.is_some_and(|x| x < 0.0) {
                return Err("Ein Preis ist nicht negativ.".into());
            }
            if new != p.price {
                p.price = new;
                p.price_date = if new.is_some() { today() } else { String::new() };
            }
        }
        ArtField::PriceDate => p.price_date = v,
        ArtField::Supplier => p.supplier = v,
        ArtField::Etim => {
            let e = pricelist::tidy_etim(&v);
            if let Some(m) = pricelist::check_etim(&e) {
                return Err(format!("ETIM „{v}“: {m}"));
            }
            p.etim = e
        }
        ArtField::Note => p.note = v,
        ArtField::Status => {
            p.meta.status = match v.to_lowercase().as_str() {
                "entwurf" | "draft" => Status::Draft,
                "freigegeben" | "released" => Status::Released,
                "abgekündigt" | "abgekuendigt" | "deprecated" => Status::Deprecated,
                _ => return Err(format!("Status „{v}“: Entwurf, freigegeben oder abgekündigt.")),
            }
        }
    }
    Ok(())
}

/// Ein Feld eines Artikels ändern. `origin` Artikeldaten: der Artikel wird dabei in den Katalog übernommen (freigegeben).
/// `version`: der Stand, den die Tabelle zeigte (0 = egal); hat jemand anders inzwischen gespeichert, ist das ein Fehler.
pub fn article_set(src: &ArtSources, origin: ArtOrigin, id: &str, version: u32, field: ArtField, value: &str) -> Result<ArticleItem, String> {
    let mut cat = catalog_of(src);
    let (mut p, expected) = match origin {
        ArtOrigin::Katalog => {
            let p = cat.product(id).cloned().ok_or_else(|| format!("Artikel „{id}“ gibt es im Katalog nicht."))?;
            if version > 0 && p.meta.version != version {
                return Err(format!("{} {} wurde inzwischen geändert. Tabelle neu laden.", p.maker, p.typ));
            }
            let v = p.meta.version;
            (p, Some(v))
        }
        ArtOrigin::Artikeldaten => {
            let arts = articles_data(src);
            let a = arts.iter().find(|a| a.typ.trim() == id.trim()).ok_or_else(|| format!("Artikel „{id}“ steht nicht in den Artikeldaten."))?;
            let it = item_of_ewf(a);
            let pid = import::product_id(&a.maker, &a.typ);
            if cat.product(&pid).is_some() {
                return Err(format!("{} {} steht schon im Katalog.", a.maker, a.typ));
            }
            let mut meta = Meta::new(&pid);
            meta.status = Status::Released;
            let p = Product { meta, maker: it.maker, typ: it.typ, name: it.name, group: it.group, price: it.price, supplier: it.supplier, etim: it.etim, ..Default::default() };
            (p, None)
        }
    };
    set_field(&mut p, field, value)?;
    if field == ArtField::Typ || field == ArtField::Maker {
        let clash = cat.products.iter().any(|o| o.meta.id != p.meta.id && o.typ.trim().eq_ignore_ascii_case(p.typ.trim()) && o.maker.trim().eq_ignore_ascii_case(p.maker.trim()));
        if clash {
            return Err(format!("{} {} gibt es schon.", p.maker, p.typ));
        }
    }
    let note = format!("Artikel: {field:?}");
    cat.save_product(p.clone(), expected, &crate::edit::catalog_edit::author(), &note).map_err(|e| e.to_string())?;
    let saved = cat.product(&p.meta.id).cloned().unwrap_or(p);
    Ok(item_of(&cat, &saved))
}

/// Einen neuen Artikel anlegen (freigegeben, ohne Aggregattyp).
pub fn article_add(src: &ArtSources, maker: &str, typ: &str) -> Result<ArticleItem, String> {
    let (maker, typ) = (maker.trim(), typ.trim());
    if typ.is_empty() {
        return Err("Typ fehlt.".into());
    }
    let mut cat = catalog_of(src);
    if cat.products.iter().any(|o| o.typ.trim().eq_ignore_ascii_case(typ) && o.maker.trim().eq_ignore_ascii_case(maker)) {
        return Err(format!("{maker} {typ} gibt es schon.").trim().to_string());
    }
    let mut id = import::product_id(maker, typ);
    let mut n = 2;
    while cat.product(&id).is_some() {
        id = format!("{}-{n}", import::product_id(maker, typ));
        n += 1;
    }
    let mut meta = Meta::new(&id);
    meta.status = Status::Released;
    let p = Product { meta, maker: maker.into(), typ: typ.into(), ..Default::default() };
    cat.save_product(p, None, &crate::edit::catalog_edit::author(), "Artikel angelegt").map_err(|e| e.to_string())?;
    Ok(item_of(&cat, cat.product(&id).expect("eben gespeichert")))
}

/// Was „Löschen“ mit einem Artikel des Katalogs tut.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DeleteAction {
    /// die Datei des Artikels wird entfernt (steht im Änderungsprotokoll)
    Loeschen,
    /// im offenen Projekt verwendet: abkündigen statt löschen, damit die Bauteilliste ihn weiter findet
    Abkuendigen,
}

/// Ein Artikel vor dem Löschen.
#[derive(Serialize, Clone, Debug)]
pub struct DeleteRow {
    pub id: String,
    pub maker: String,
    pub typ: String,
    /// so oft steckt der Typ im offenen Projekt
    pub used: usize,
    pub action: DeleteAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct DeleteOut {
    pub deleted: Vec<String>,
    pub deprecated: Vec<String>,
    pub message: String,
}

/// Wie oft jeder Typ im offenen Projekt vorkommt (klein geschrieben); ohne Projekt leer.
fn used_types(w: Option<&Workspace>, src: &ArtSources) -> std::collections::HashMap<String, usize> {
    let mut m = std::collections::HashMap::new();
    if let Some(ov) = w.and_then(|w| w.parts_overview(src).ok()) {
        for c in ov.cabinets {
            for p in c.parts {
                *m.entry(p.typ.trim().to_lowercase()).or_insert(0) += p.qty;
            }
        }
    }
    m
}

/// Was [`article_delete`] täte: je Kennung des Katalogs Hersteller, Typ, Verwendung im offenen Projekt und Handlung.
/// Artikeldaten von EWF lassen sich nicht löschen (sie gehören dem Hersteller).
pub fn article_delete_check(w: Option<&Workspace>, src: &ArtSources, ids: &[String]) -> Result<Vec<DeleteRow>, String> {
    if ids.is_empty() {
        return Err("Keine Artikel gewählt.".into());
    }
    let cat = catalog_of(src);
    if let Some(t) = cat.offline_since() {
        return Err(format!("Der Katalog ist nicht erreichbar (lokale Kopie vom {t}): löschen geht erst wieder, wenn er erreichbar ist."));
    }
    let used = used_types(w, src);
    ids.iter()
        .map(|id| {
            let p = cat.product(id.trim()).ok_or_else(|| format!("Artikel „{id}“ steht nicht im Katalog (Artikeldaten von EWF lassen sich nicht löschen)."))?;
            let n = used.get(&p.typ.trim().to_lowercase()).copied().unwrap_or(0);
            Ok(DeleteRow { id: p.meta.id.clone(), maker: p.maker.clone(), typ: p.typ.clone(), used: n, action: if n > 0 { DeleteAction::Abkuendigen } else { DeleteAction::Loeschen } })
        })
        .collect()
}

/// Löscht Artikel des Katalogs endgültig. Wer im offenen Projekt verwendet wird, wird nur abgekündigt (bleibt für die
/// Bauteilliste und alte Projekte). Beides steht im Änderungsprotokoll des Katalogs.
pub fn article_delete(w: Option<&Workspace>, src: &ArtSources, ids: &[String]) -> Result<DeleteOut, String> {
    let rows = article_delete_check(w, src, ids)?;
    let mut cat = catalog_of(src);
    let who = crate::edit::catalog_edit::author();
    let (mut deleted, mut deprecated) = (Vec::new(), Vec::new());
    for r in &rows {
        let Some(p) = cat.product(&r.id).cloned() else { continue };
        let name = format!("{} {}", p.maker, p.typ).trim().to_string();
        match r.action {
            DeleteAction::Loeschen => {
                cat.remove_product(&r.id, Some(p.meta.version), &who, "Artikel gelöscht").map_err(|e| format!("{name}: {e}"))?;
                deleted.push(name);
            }
            DeleteAction::Abkuendigen => {
                if p.meta.status != Status::Deprecated {
                    let mut q = p.clone();
                    q.meta.status = Status::Deprecated;
                    cat.save_product(q, Some(p.meta.version), &who, "Status: abgekündigt (im Projekt verwendet, statt löschen)").map_err(|e| format!("{name}: {e}"))?;
                }
                deprecated.push(name);
            }
        }
    }
    let mut parts = Vec::new();
    match deleted.len() {
        0 => {}
        1 => parts.push(format!("{} gelöscht", deleted[0])),
        n => parts.push(format!("{n} Artikel gelöscht")),
    }
    match deprecated.len() {
        0 => {}
        1 => parts.push(format!("{} abgekündigt, weil im Projekt verwendet", deprecated[0])),
        n => parts.push(format!("{n} abgekündigt, weil im Projekt verwendet")),
    }
    let message = format!("{}.", parts.join(", "));
    Ok(DeleteOut { deleted, deprecated, message })
}

const EXPORT_HEAD: [&str; 13] = ["Hersteller", "Typ", "Artikelnr.", "Bezeichnung", "Artikelgruppe", "Preis", "Preisstand", "Lieferant", "ETIM", "Bemerkung", "Aggregat", "Status", "Herkunft"];

/// Die Artikel (`ids`: nur diese Kennungen des Katalogs; leer = alle des Katalogs) als CSV (`.csv`, Semikolon, UTF-8
/// mit BOM), Excel (`.xlsx`) oder BMEcat (`.xml`) schreiben. Die Spaltentitel sind die, die der Import erkennt: die Datei
/// lässt sich nach der Bearbeitung wieder einlesen. Liefert die Zahl der Artikel.
pub fn article_export(src: &ArtSources, ids: &[String], to: &Path) -> Result<usize, String> {
    let cat = catalog_of(src);
    let products: Vec<&Product> = cat.products.iter().filter(|p| ids.is_empty() || ids.contains(&p.meta.id)).collect();
    let ext = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if let Some(parent) = to.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", parent.display()))?;
    }
    if ext == "xml" {
        let company = src.company().file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Firma".into());
        std::fs::write(to, mscatalog::bmecat_write::write(&products, &company)).map_err(|e| format!("{}: {e}", to.display()))?;
        return Ok(products.len());
    }
    let mut rows: Vec<Vec<String>> = vec![EXPORT_HEAD.iter().map(|s| s.to_string()).collect()];
    for p in &products {
        let code = cat.aggregate_type(&p.aggregate_type).map(|t| t.code.clone()).unwrap_or_default();
        rows.push(vec![
            p.maker.clone(),
            p.typ.clone(),
            p.article_no.clone(),
            p.name.clone(),
            p.group.clone(),
            p.price.map(|v| format!("{v:.2}")).unwrap_or_default(),
            p.price_date.clone(),
            p.supplier.clone(),
            p.etim.clone(),
            p.note.clone(),
            code,
            p.meta.status.label().to_string(),
            "Katalog".into(),
        ]);
    }
    match ext.as_str() {
        "xlsx" => {
            let sheet = mscatalog::xlsx::Sheet { name: "Artikel".into(), rows };
            std::fs::write(to, mscatalog::xlsx_write::write(&[sheet])).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        "csv" | "txt" | "" => {
            let mut text = String::from("\u{feff}");
            for r in &rows {
                text.push_str(&r.iter().map(|c| pricelist::csv_field(c)).collect::<Vec<_>>().join(";"));
                text.push_str("\r\n");
            }
            std::fs::write(to, text).map_err(|e| format!("{}: {e}", to.display()))?;
        }
        other => return Err(format!("Format „.{other}“ kenne ich nicht: .csv, .xlsx oder .xml (BMEcat).")),
    }
    Ok(products.len())
}

/// Typen, die im Projekt vorkommen und der Katalog noch nicht kennt, als neue Artikel in den Katalog (mit dem, was die
/// Artikeldaten wissen: Bezeichnung, Hersteller, Gruppe, Preis, Lieferant, ETIM). Liefert die Zahl der neuen Artikel.
pub fn article_take_project(w: &Workspace, src: &ArtSources) -> Result<usize, String> {
    let ov = w.parts_overview(src)?;
    let mut cat = catalog_of(src);
    let arts = articles_data(src);
    let mut n = 0;
    for c in ov.cabinets {
        for p in c.parts {
            let typ = p.typ.trim();
            if typ.is_empty() || cat.products.iter().any(|x| x.typ.trim().eq_ignore_ascii_case(typ)) {
                continue;
            }
            let id = import::product_id(&p.maker, typ);
            if cat.product(&id).is_some() {
                continue;
            }
            let mut meta = Meta::new(&id);
            meta.status = Status::Released;
            let group = arts.iter().find(|a| a.typ.trim() == typ).map(|a| a.group.clone()).unwrap_or_default();
            let np = Product {
                meta,
                maker: p.maker.trim().into(),
                typ: typ.into(),
                name: p.name.trim().into(),
                group,
                price: p.price,
                supplier: p.supplier.trim().into(),
                etim: pricelist::tidy_etim(&p.etim),
                ..Default::default()
            };
            cat.save_product(np, None, &crate::edit::catalog_edit::author(), "Typ aus dem Projekt").map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

// ================================================================== Gerät: Typ, Artikel, Hilfskontakt

/// Das gewählte Gerät mit allem, was die Fenster brauchen.
#[derive(Serialize, Clone, Debug)]
pub struct DeviceDetail {
    pub page: i64,
    /// Gerätenummer
    pub sym: i64,
    /// Objekt des Symbols im Blatt
    pub obj: usize,
    pub tag: String,
    /// Art im Projekt (`MKon_K`, `mKon_K`, …)
    pub kind: String,
    pub typ: String,
    pub name: String,
    /// Artikelgruppe des Symbols (`K3L-10`), wenn es eine nennt
    pub group: Option<String>,
    /// Teilsymbol (Kleinbuchstabe in der Art): kann einem anderen Gerät zugeordnet werden
    pub aux: bool,
    /// Hauptgerät, zu dem es gehört (Teilsymbole)
    pub master: Option<i64>,
}

/// Ein Typ zur Auswahl.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypeCand {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    /// `artikeldaten` (EWF) oder `katalog` (Artikelstamm)
    pub source: &'static str,
    pub price: Option<f64>,
}

/// Ein Artikel als Treffer der Symbolsuche (Explorer, Einfg; Plan S8.5).
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ArtHit {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    pub article_no: String,
    /// `katalog` (Artikelstamm) oder `artikeldaten` (EWF)
    pub source: &'static str,
    pub price: Option<f64>,
    /// Symbol, das «Setzen» an den Zeiger hängt; leer: keines (`missing` sagt warum)
    pub symbol: String,
    pub missing: String,
}

/// Ein Artikel, auf den eine Suche passt.
struct ArtMatch {
    cand: TypeCand,
    article_no: String,
    /// Symbol, das das Produkt nennt (nur Katalog)
    symbol: String,
    score: u32,
}

/// Wie gut ein Suchwort (klein) zu einem Artikel passt, 0: gar nicht. Typ ganz vor Typ-Anfang, Artikelnummer,
/// Hersteller, Wortanfang in Bezeichnung oder Gruppe, irgendwo.
fn art_score(w: &str, typ: &str, no: &str, maker: &str, name: &str, group: &str) -> u32 {
    let (typ, no, maker, name, group) = (typ.to_lowercase(), no.to_lowercase(), maker.to_lowercase(), name.to_lowercase(), group.to_lowercase());
    let starts = |t: &str| t.split(|c: char| !c.is_alphanumeric()).any(|x| x.starts_with(w));
    if typ == w {
        100
    } else if typ.starts_with(w) {
        90
    } else if !no.is_empty() && no.starts_with(w) {
        85
    } else if maker == w {
        80
    } else if maker.starts_with(w) {
        70
    } else if starts(&typ) {
        65
    } else if starts(&name) {
        60
    } else if starts(&group) {
        50
    } else if format!("{typ} {name} {maker} {group} {no}").contains(w) {
        40
    } else {
        0
    }
}

/// Artikel, auf die alle Wörter der Suche passen: zuerst der Katalog (ohne abgekündigte; er übersteuert die
/// Artikeldaten), dann die Artikeldaten, deren Typ er nicht hat. `only_group`: nur Artikel dieser Artikelgruppe. Eine
/// Logik für die Typwahl am Gerät und die Symbolsuche.
fn article_matches(query: &str, only_group: Option<&str>, src: &ArtSources) -> Vec<ArtMatch> {
    let words: Vec<String> = query.to_lowercase().split_whitespace().map(String::from).collect();
    let score = |typ: &str, no: &str, maker: &str, name: &str, group: &str| -> Option<u32> {
        let mut sum = 0;
        for w in &words {
            let s = art_score(w, typ, no, maker, name, group);
            if s == 0 {
                return None;
            }
            sum += s;
        }
        Some(sum)
    };
    let in_group = |g: &str| only_group.map(|want| g.trim().eq_ignore_ascii_case(want.trim())).unwrap_or(true);
    let cat = catalog_of(src);
    let mut v: Vec<ArtMatch> = Vec::new();
    for p in cat.products.iter().filter(|p| p.meta.status != Status::Deprecated && !p.typ.trim().is_empty()) {
        if !in_group(&p.group) || v.iter().any(|m| m.cand.typ == p.typ) {
            continue;
        }
        let Some(sc) = score(&p.typ, &p.article_no, &p.maker, &p.name, &p.group) else { continue };
        let name = if p.name.is_empty() { format!("{} {}", p.maker, p.typ).trim().to_string() } else { p.name.clone() };
        let symbol = p.connection.as_ref().map(|c| c.symbol.trim().to_string()).unwrap_or_default();
        v.push(ArtMatch {
            cand: TypeCand { typ: p.typ.clone(), name, maker: p.maker.clone(), group: p.group.clone(), source: "katalog", price: p.price },
            article_no: p.article_no.clone(),
            symbol,
            score: sc,
        });
    }
    for a in articles_data(src).iter() {
        if !in_group(&a.group) || v.iter().any(|m| m.cand.typ == a.typ) {
            continue;
        }
        let Some(sc) = score(&a.typ, "", &a.maker, &a.name, &a.group) else { continue };
        v.push(ArtMatch {
            cand: TypeCand { typ: a.typ.clone(), name: a.name.clone(), maker: a.maker.clone(), group: a.group.clone(), source: "artikeldaten", price: None },
            article_no: String::new(),
            symbol: String::new(),
            score: sc,
        });
    }
    v
}

/// Ein Produkt des Katalogs zur Auswahl.
#[derive(Serialize, Clone, Debug)]
pub struct ProductChoice {
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub article_no: String,
    pub price: Option<f64>,
    pub released: bool,
    /// `Pt1000, 2 Anschlüsse`, leer ohne Anschlussbild
    pub summary: String,
}

/// Was das Zuweisen eines Produkts am Gerät ändern würde.
#[derive(Serialize, Clone, Debug)]
pub struct ArtPlan {
    pub rows: Vec<(String, String, String)>,
    /// Pin ab 1, jetzt, danach
    pub pins: Vec<(usize, String, String)>,
    pub warnings: Vec<String>,
}

/// Ein Kandidat für das Hauptgerät eines Hilfskontaktblocks.
#[derive(Serialize, Clone, Debug)]
pub struct MasterCand {
    pub sym: i64,
    pub tag: String,
    pub page: i64,
}

impl Workspace {
    /// Stimmt die Auswahl noch mit dem überein, was ein Dialog beim Öffnen sah (Blatt und Objekte)? Für Aufrufer ausserhalb
    /// der Befehle (Tauri `device_set_type` …): bei `false` den Aufruf ablehnen („Auswahl hat sich geändert“).
    pub fn selection_matches(&self, page: i64, obj: &[usize]) -> bool {
        let want: std::collections::BTreeSet<usize> = obj.iter().copied().collect();
        self.sel_page == page && self.selection.iter().copied().collect::<std::collections::BTreeSet<usize>>() == want
    }

    /// Gerät, das gerade gewählt ist (das erste der Auswahl, das ein Gerät ist).
    pub fn device_detail(&mut self) -> Option<DeviceDetail> {
        let page = self.sel_page;
        let sel = self.selection.clone();
        let (sym, obj, group_name) = {
            let s = self.session.as_ref()?;
            let doc = s.doc(page)?;
            let mut found = None;
            for i in sel {
                let Some((a, b)) = doc.group_of(i) else { continue };
                let Some(si) = (a..=b).find(|j| doc.objects[*j].raw_kind() == "Symb") else { continue };
                let Some(sym) = doc.objects[si].raw_int("sym").filter(|x| *x > 0) else { continue };
                let id = doc.objects[si].raw_int("ext").and_then(|e| doc.ext(e)).and_then(|x| x.get_str("symbol")).map(|x| x.trim().to_string());
                found = Some((sym, si, id));
                break;
            }
            found?
        };
        let group = group_name.and_then(|id| self.book.find(&id)).and_then(|info| self.book.symbol(&info.path)).and_then(|f| symbol_article_group(&f));
        let s = self.session.as_ref()?;
        let rec = s.project().and_then(|p| p.sym(sym));
        let kind = rec.and_then(|r| r.get_str("kind")).unwrap_or_default().trim().to_string();
        let name = rec.and_then(|r| r.get_str("name")).unwrap_or_default().trim().to_string();
        let typ = articleconn::typ_of(s, page, sym);
        let master = rec.and_then(msformat::session::xref::master_of);
        Some(DeviceDetail { page, sym, obj, tag: s.tag_of_sym(sym, page), aux: kind.starts_with('m'), kind, typ, name, group, master })
    }

    /// Typen zur Auswahl für das gewählte Gerät: die Artikeldaten der Hersteller und der Artikelstamm (Katalog). Alle
    /// Wörter der Suche müssen in Typ, Bezeichnung, Hersteller, Gruppe oder Artikelnummer vorkommen. `only_group`: nur
    /// Artikel dieser Artikelgruppe (die des Symbols), aus beiden Quellen.
    pub fn type_candidates(&mut self, query: &str, only_group: Option<&str>, limit: usize, src: &ArtSources) -> Vec<TypeCand> {
        let mut v: Vec<TypeCand> = article_matches(query, only_group, src).into_iter().map(|m| m.cand).collect();
        v.sort_by(|a, b| a.typ.to_lowercase().cmp(&b.typ.to_lowercase()));
        v.truncate(limit.max(1));
        v
    }

    /// Setzt den Artikeltyp des gewählten Geräts. Kennt der Katalog den Typ mit Anschlussbild, bekommen die Pins die
    /// Anschlussbezeichnungen des Artikels. Ein Rückgängig-Schritt.
    pub fn device_set_type(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let typ = typ.trim().to_string();
        if d.aux {
            // Teilsymbole tragen den Typ ihres Hauptgeräts mit: erlaubt, aber das Hauptgerät ist meist gemeint
        }
        self.checkpoint();
        let msg = self.type_apply(d.page, d.sym, d.obj, &typ, src);
        self.touch_all();
        Ok(msg)
    }

    /// Artikeltyp eines Geräts setzen, ohne eigenen Rückgängig-Schritt (Eigenschaften und Listen rufen dies). `obj`: ein
    /// Objekt der Gruppe. Kennt der Katalog den Typ mit Anschlussbild, bekommen die Pins die Anschlussbezeichnungen.
    pub(crate) fn type_apply(&mut self, page: i64, sym: i64, obj: usize, typ: &str, src: &ArtSources) -> String {
        let typ = typ.trim();
        let product = if typ.is_empty() { None } else { articleconn::find_product(&catalog_of(src), typ).cloned().filter(|p| p.connection.is_some()) };
        let Some(s) = self.session.as_mut() else { return String::new() };
        match product {
            Some(p) => articleconn::apply(s, page, sym, &p).text(typ),
            None => {
                s.set_device_type(page, obj, typ);
                if typ.is_empty() {
                    "Artikeltyp entfernt.".to_string()
                } else {
                    format!("Artikeltyp {typ} gesetzt.")
                }
            }
        }
    }

    /// Produkte des Katalogs zur Auswahl (Wörter der Suche in Hersteller, Typ, Artikelnummer; Entwürfe und Freigegebene).
    pub fn article_products(&self, query: &str, limit: usize, src: &ArtSources) -> Vec<ProductChoice> {
        let cat = catalog_of(src);
        articleconn::products_for(&cat, None, query)
            .into_iter()
            .take(limit.max(1))
            .map(|p| ProductChoice {
                id: p.meta.id.clone(),
                maker: p.maker.clone(),
                typ: p.typ.clone(),
                article_no: p.article_no.clone(),
                price: p.price,
                released: p.meta.status == Status::Released,
                summary: p.connection.as_ref().map(articleconn::summary).unwrap_or_default(),
            })
            .collect()
    }

    fn find_product(src: &ArtSources, id_or_typ: &str) -> Option<Product> {
        let cat = catalog_of(src);
        cat.product(id_or_typ.trim()).cloned().or_else(|| articleconn::find_product(&cat, id_or_typ).cloned())
    }

    /// Vorher/nachher, wenn das gewählte Gerät das Produkt bekäme.
    pub fn article_plan(&mut self, product: &str, src: &ArtSources) -> Result<ArtPlan, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let new = Self::find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
        let cat = catalog_of(src);
        let old = articleconn::find_product(&cat, &d.typ).cloned();
        let s = self.session.as_ref().expect("Schema offen: device_detail lieferte ein Gerät");
        let pins = articleconn::pin_texts(s, d.page, d.sym);
        let sign = articleconn::sign_of(s, d.sym);
        let p = articleconn::plan(old.as_ref(), &d.typ, &new, &pins, &sign, 0);
        Ok(ArtPlan { rows: p.rows.iter().map(|r| (r.what.to_string(), r.from.clone(), r.to.clone())).collect(), pins: p.pins, warnings: p.warnings })
    }

    /// Weist dem gewählten Gerät ein Produkt des Katalogs zu: Typ und Anschlussbezeichnungen. Ein Rückgängig-Schritt.
    pub fn device_assign_article(&mut self, product: &str, src: &ArtSources) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let p = Self::find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
        self.checkpoint();
        let a = articleconn::apply(self.session.as_mut().expect("Schema offen: device_detail lieferte ein Gerät"), d.page, d.sym, &p);
        if !a.found {
            self.rollback();
            return Err("Das Gerät wurde nicht gefunden.".into());
        }
        self.touch_all();
        Ok(a.text(p.typ.trim()))
    }
}

impl Workspace {
    /// Mögliche Hauptgeräte für das gewählte Teilsymbol (Hilfskontaktblock).
    pub fn aux_candidates(&mut self) -> Result<Vec<MasterCand>, String> {
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        if !d.aux {
            return Err(format!("{} ist kein Teilsymbol (Hilfskontaktblock, Kleinbuchstabe in der Art, z. B. mKon_K).", d.kind));
        }
        let s = self.session.as_ref().expect("Schema offen: device_detail lieferte ein Gerät");
        Ok(s.master_candidates(d.sym).into_iter().filter(|c| c.0 != d.sym).map(|(sym, tag, page)| MasterCand { sym, tag, page }).collect())
    }

    /// Ordnet den gewählten Hilfskontaktblock einem anderen Hauptgerät zu (Gerätenummer oder Kennzeichen). Block und
    /// zugeordnete Kontakte übernehmen dessen Kennzeichen. Ein Rückgängig-Schritt.
    pub fn device_assign_master(&mut self, master: &str) -> Result<String, String> {
        if self.proposal_open() {
            return Err("Erst den Vorschlag der KI übernehmen oder verwerfen.".into());
        }
        let d = self.device_detail().ok_or("Kein Gerät gewählt.")?;
        let cands = self.aux_candidates()?;
        let want = master.trim();
        let norm = |t: &str| t.trim().trim_start_matches(['-', '=', '+']).to_lowercase();
        let hit = match want.parse::<i64>() {
            Ok(n) => cands.iter().find(|c| c.sym == n),
            Err(_) => cands.iter().find(|c| norm(&c.tag) == norm(want)),
        }
        .ok_or_else(|| format!("„{want}“ ist kein passendes Hauptgerät (gleiche Familie nötig)."))?
        .clone();
        if d.master == Some(hit.sym) {
            return Ok(format!("{} gehört schon zu {}.", d.tag.trim(), hit.tag.trim()));
        }
        self.checkpoint();
        match self.session.as_mut().expect("Schema offen: device_detail lieferte ein Gerät").assign_master(d.sym, hit.sym) {
            Ok(()) => {
                self.touch_all();
                Ok(format!("{} gehört jetzt zu {}.", d.tag.trim(), hit.tag.trim()))
            }
            Err(e) => {
                self.rollback();
                Err(e)
            }
        }
    }
}

// ================================================================== Gerät setzen aus Artikel

impl Workspace {
    /// Symbol für einen Artikel: das, das der Katalog am Produkt nennt, sonst das erste Gerätesymbol der Bibliotheken mit
    /// derselben Artikelgruppe (Katalog oder Artikeldaten).
    pub fn article_symbol(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        let typ = typ.trim();
        let cat = catalog_of(src);
        let product = cat.products.iter().find(|p| p.typ.trim() == typ).or_else(|| cat.products.iter().find(|p| p.typ.trim().eq_ignore_ascii_case(typ)));
        let symbol = product.and_then(|p| p.connection.as_ref()).map(|c| c.symbol.trim().to_string()).unwrap_or_default();
        let group = product
            .map(|p| p.group.trim().to_string())
            .filter(|g| !g.is_empty())
            .or_else(|| articles_data(src).iter().find(|a| a.typ.trim() == typ).map(|a| a.group.trim().to_string()))
            .unwrap_or_default();
        if product.is_none() && group.is_empty() {
            return Err(format!("Artikel „{typ}“ gibt es weder im Artikelstamm noch in den Artikeldaten."));
        }
        self.symbol_for_article(typ, &symbol, &group)
    }

    /// Symbol eines Artikels: das genannte, wenn es das gibt, sonst das erste Gerätesymbol seiner Artikelgruppe
    /// (`SymbolBook::symbol_of_group`, in der Reihenfolge der Bibliotheken).
    fn symbol_for_article(&mut self, typ: &str, symbol: &str, group: &str) -> Result<String, String> {
        if let Some(info) = Some(symbol.trim()).filter(|s| !s.is_empty()).and_then(|s| self.book.find(s)) {
            return Ok(info.id);
        }
        if group.trim().is_empty() {
            return Err(format!("Der Artikel {} nennt weder ein Symbol noch eine Artikelgruppe.", typ.trim()));
        }
        self.book.symbol_of_group(group).ok_or_else(|| format!("Kein Symbol der Artikelgruppe {} in den Bibliotheken.", group.trim()))
    }

    /// Artikel für die Symbolsuche (Plan S8.5): Katalog und Artikeldaten nach Typ, Artikelnummer, Hersteller,
    /// Bezeichnung und Gruppe ([`article_matches`]), die besten zuerst, je mit dem Symbol, das «Setzen» nimmt.
    pub fn find_articles(&mut self, query: &str, max: usize, src: &ArtSources) -> Vec<ArtHit> {
        if query.trim().is_empty() {
            return vec![];
        }
        let mut ms = article_matches(query, None, src);
        ms.sort_by(|a, b| b.score.cmp(&a.score).then((a.cand.source != "katalog").cmp(&(b.cand.source != "katalog"))).then_with(|| a.cand.typ.to_lowercase().cmp(&b.cand.typ.to_lowercase())));
        ms.truncate(if max == 0 { ms.len() } else { max });
        ms.into_iter()
            .map(|m| {
                let (symbol, missing) = match self.symbol_for_article(&m.cand.typ, &m.symbol, &m.cand.group) {
                    Ok(id) => (id, String::new()),
                    Err(e) => (String::new(), e),
                };
                ArtHit { typ: m.cand.typ, name: m.cand.name, maker: m.cand.maker, group: m.cand.group, article_no: m.article_no, source: m.cand.source, price: m.cand.price, symbol, missing }
            })
            .collect()
    }

    /// «Gerät setzen aus Artikel»: das Symbol des Artikels hängt am Zeiger, jedes gesetzte Gerät bekommt Typ und
    /// Anschlussnamen des Artikels (im Schritt des Setzens).
    pub fn start_place_article(&mut self, typ: &str, src: &ArtSources) -> Result<String, String> {
        let id = self.article_symbol(typ, src)?;
        let m = self.start_place(&id)?;
        self.tool.place_typ = Some((typ.trim().to_string(), src.clone()));
        Ok(format!("{m}; Typ {}", typ.trim()))
    }

    /// Typ für ein eben gesetztes Gerät (Objekte `range` des Blatts). Meldung, oder `None` ohne Gerät.
    pub(crate) fn type_placed(&mut self, page: i64, range: std::ops::Range<usize>, typ: &str, src: &ArtSources) -> Option<String> {
        let m = self.session.as_ref()?.model(page)?;
        let d = m.devices.iter().find(|d| range.contains(&d.symbol) && d.sym.is_some())?;
        let (sym, obj) = (d.sym?, d.symbol);
        Some(self.type_apply(page, sym, obj, typ, src))
    }
}

// ================================================================== Befehle

fn src_of(args: &[(String, String)]) -> ArtSources {
    ArtSources { articles_dir: get(args, &["artikeldaten"]).map(PathBuf::from), company_dir: get(args, &["firma"]).map(PathBuf::from), catalog_dir: get(args, &["katalog"]).map(PathBuf::from) }
}

fn result(w: &mut Workspace, r: Result<String, String>) -> CommandOut {
    match r {
        Ok(m) => {
            let pages = w.session.as_ref().map(|s| s.page_list().into_iter().map(|p| p.0).collect()).unwrap_or_default();
            out(w, true, m, pages)
        }
        Err(e) => out(w, false, e, vec![]),
    }
}

/// `dev.type` (Artikeltyp setzen): `typ=<Typ>` oder nur der Typ. Wirkt auf das gewählte Gerät. Ein leerer Typ entfernt ihn.
pub fn dev_type(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    // Auswahl-Signatur (`seite=S;obj=1,2,3`, wie beim Inspektor): hat die Auswahl gewechselt, seit der Dialog sie sah, wird abgelehnt
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    let typ = get(&args, &["typ", "type"]).or_else(|| bare(&args)).unwrap_or("").to_string();
    let r = w.device_set_type(&typ, &src_of(&args));
    result(w, r)
}

/// `dev.article` (Artikel zuweisen): `produkt=<Kennung oder Typ>` aus dem Katalog; setzt Typ und Anschlussbezeichnungen
/// des gewählten Geräts.
pub fn dev_article(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    let Some(p) = get(&args, &["produkt", "product", "artikel", "typ"]).or_else(|| bare(&args)).filter(|p| !p.is_empty()) else {
        return out(w, false, "Welches Produkt? (produkt=<Kennung oder Typ>)", vec![]);
    };
    let p = p.to_string();
    let r = w.device_assign_article(&p, &src_of(&args));
    result(w, r)
}

/// `dev.aux` (Hilfskontakt zuordnen): `master=<Gerätenummer oder Kennzeichen>`; das gewählte Teilsymbol gehört danach zu
/// diesem Hauptgerät. Ohne Angabe nennt der Befehl die Kandidaten.
pub fn dev_aux(w: &mut Workspace, arg: Option<&str>) -> CommandOut {
    let args = parse_args(arg);
    if let Some(r) = crate::plant::inspector::stale(w, &args, true) {
        return r;
    }
    match get(&args, &["master", "hauptgeraet", "hauptgerät", "zu"]).or_else(|| bare(&args)).filter(|m| !m.is_empty()) {
        Some(m) => {
            let m = m.to_string();
            let r = w.device_assign_master(&m);
            result(w, r)
        }
        None => match w.aux_candidates() {
            Ok(c) if c.is_empty() => out(w, false, "Kein passendes Hauptgerät im Projekt.", vec![]),
            Ok(c) => {
                let list: Vec<String> = c.iter().take(10).map(|m| format!("{} (Blatt {})", m.tag.trim(), m.page)).collect();
                out(w, false, format!("Zu welchem Gerät? (master=<Kennzeichen>): {}.", list.join(", ")), vec![])
            }
            Err(e) => out(w, false, e, vec![]),
        },
    }
}
