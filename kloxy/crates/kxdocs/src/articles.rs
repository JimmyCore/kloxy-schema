//! The article master: the company catalog (`kxcatalog`) holds aggregates with their aggregate type and electrical
//! articles without one. Price with date, supplier, article number, name, group and note sit on the product. The EWF
//! article data (`Artikeldaten/*.txt`) stay a read source: they appear in the table and the search with their origin;
//! changing a cell takes the article into the catalog. The old company list (`schemagpt-preise.csv`) is taken into the
//! catalog once, the file stays as a backup.
//!
//! Every function takes the resolved folders ([`ArtPaths`]); the core fills in the defaults from its settings.

use crate::evaluations::parts_overview;
use kxcatalog::import::{self, ImportOptions, RowOutcome, Table};
use kxcatalog::{Author, Catalog, Meta, Product, Status};
use kxewf::library::{load_articles, Article};
use kxewf::pricelist;
use kxewf::session::Session;
use kxmodel::{ElementId, PlacementId};
use kxsdk::plant::article;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// Where the articles come from, defaults resolved.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ArtPaths {
    /// EWF article data; `None`: no such folder
    pub articles: Option<PathBuf>,
    pub catalog: PathBuf,
    pub company: PathBuf,
}

/// Who saves (name in the change log of the catalog).
pub fn author() -> Author {
    Author(std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "kloxy.ai".into()))
}

/// Change date of a file as `YYYY-MM-DD` (today when it cannot be read).
pub fn file_date(file: &str) -> String {
    let t = std::fs::metadata(file).and_then(|m| m.modified()).unwrap_or_else(|_| std::time::SystemTime::now());
    let days = t.duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() / 86400).unwrap_or(0) as i64;
    // days since 1970 → date (Howard Hinnant, civil_from_days)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y:04}-{m:02}-{d:02}")
}

type ArticleCache = Option<(PathBuf, std::time::SystemTime, Arc<Vec<Article>>)>;
static ARTICLES: Mutex<ArticleCache> = Mutex::new(None);

/// Newest change time of the files in a folder (tells whether the article data must be read again).
fn stamp(dir: &Path) -> std::time::SystemTime {
    std::fs::read_dir(dir).map(|r| r.flatten().filter_map(|e| e.metadata().ok().and_then(|m| m.modified().ok())).max().unwrap_or(std::time::UNIX_EPOCH)).unwrap_or(std::time::UNIX_EPOCH)
}

/// Manufacturers' article data (`Artikeldaten/*.txt`), cached until a file changes.
pub fn articles_data(src: &ArtPaths) -> Arc<Vec<Article>> {
    let Some(dir) = src.articles.clone() else { return Arc::new(vec![]) };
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

// ================================================================== company list → catalog (once)

/// The company's old article list (`schemagpt-preise.csv` in the company folder).
pub fn price_file(company: &Path) -> PathBuf {
    company.join("schemagpt-preise.csv")
}

/// Marker in the catalog: the company list has been taken over.
pub const MIGRATED: &str = "firmenliste-uebernommen.txt";

/// Takes the old company list into the catalog once: each row becomes a product (released; without aggregate type
/// where the list names none), existing products of the same type are completed. Read with the reader of the
/// catalog import (separators, quotes, line breaks in cells, UTF-8/UTF-16/Windows-1252). The file
/// stays. `Ok(None)`: nothing to do (already taken over or no list).
pub fn migrate_company_list(src: &ArtPaths) -> Result<Option<String>, String> {
    let root = src.catalog.clone();
    let file = price_file(&src.company);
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
    // a list without a type column is broken: take nothing, mark nothing, the file stays as it is
    if !mapping.fields.values().any(|f| *f == import::Field::Typ) {
        return Err(format!("Firmenliste {} nicht lesbar: keine Spalte „Typ“ (Spalten: {}).", file.display(), table.headers.join(", ")));
    }
    let mut cat = Catalog::open(&root);
    let date = file_date(&file.display().to_string());
    let mut plan = import::plan(&cat, &table, &ImportOptions { mapping, default_code: None, price_date: Some(date) });
    // the list is in use: new articles are released right away
    for o in plan.outcomes.iter_mut() {
        if let RowOutcome::New { product, .. } = o {
            product.meta.status = Status::Released;
            product.etim = pricelist::tidy_etim(&product.etim);
        }
    }
    let (_, _, unchanged, skipped) = plan.counts();
    let r = import::apply(&mut cat, &plan, &author(), "Firmenliste");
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

/// Opens the catalog; the company list is taken over first (errors there do not stop reading).
pub fn catalog_of(src: &ArtPaths) -> Catalog {
    let _ = migrate_company_list(src);
    Catalog::open(&src.catalog)
}

/// Prices, suppliers and article numbers of the article master by type (for the parts list). Deprecated ones do not count.
pub fn price_map(src: &ArtPaths) -> std::collections::HashMap<String, kxewf::session::cabinet::PriceEntry> {
    let cat = catalog_of(src);
    let mut m = std::collections::HashMap::new();
    for p in cat.products.iter().filter(|p| p.meta.status != Status::Deprecated && !p.typ.trim().is_empty()) {
        // when two makers share a type, the released one wins
        let e = kxewf::session::cabinet::PriceEntry {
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

// ================================================================== article table

/// Where a row comes from.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ArtOrigin {
    /// product of the catalog (article master)
    Katalog,
    /// EWF article data (read only; a change takes the article into the catalog)
    Artikeldaten,
}

/// One row of the article table.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ArticleItem {
    /// product id; for article data the type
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
    /// AKS code and name of the aggregate type, empty for electrical articles
    pub aggregate: String,
    /// version of the product (to save without overwriting others' changes)
    pub version: u32,
}

/// The article table.
#[derive(Serialize, Clone, Debug, Default)]
pub struct ArticleTable {
    pub items: Vec<ArticleItem>,
    /// catalog folder
    pub catalog: String,
    /// message of taking over the company list (only the first time)
    pub migrated: Option<String>,
    /// error while taking it over (the table still shows what is there)
    pub error: Option<String>,
    /// the catalog is only there as a local copy right now: nothing can change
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

/// All articles: the products of the catalog plus the article data whose type the catalog does not know. Sorted by
/// maker and type.
pub fn article_table(src: &ArtPaths) -> ArticleTable {
    let (migrated, error) = match migrate_company_list(src) {
        Ok(m) => (m, None),
        Err(e) => (None, Some(e)),
    };
    let cat = Catalog::open(&src.catalog);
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
    ArticleTable { items, catalog: src.catalog.display().to_string(), migrated, error, read_only: cat.offline_since().is_some() }
}

/// A field of a row that can be changed in the table.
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
    kxcatalog::store::now_iso().chars().take(10).collect()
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

/// Changes one field of an article. `origin` article data: the article is taken into the catalog (released).
/// `version`: the version the table showed (0 = any); if someone else saved meanwhile, that is an error.
pub fn article_set(src: &ArtPaths, origin: ArtOrigin, id: &str, version: u32, field: ArtField, value: &str) -> Result<ArticleItem, String> {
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
    cat.save_product(p.clone(), expected, &author(), &note).map_err(|e| e.to_string())?;
    let saved = cat.product(&p.meta.id).cloned().unwrap_or(p);
    Ok(item_of(&cat, &saved))
}

/// Adds a new article (released, without aggregate type).
pub fn article_add(src: &ArtPaths, maker: &str, typ: &str) -> Result<ArticleItem, String> {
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
    cat.save_product(p, None, &author(), "Artikel angelegt").map_err(|e| e.to_string())?;
    Ok(item_of(&cat, cat.product(&id).expect("eben gespeichert")))
}

/// What deleting does to an article of the catalog.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DeleteAction {
    /// the article's file is removed (recorded in the change log)
    Loeschen,
    /// used in the open project: deprecate instead of delete, so the parts list still finds it
    Abkuendigen,
}

/// An article before deleting.
#[derive(Serialize, Clone, Debug)]
pub struct DeleteRow {
    pub id: String,
    pub maker: String,
    pub typ: String,
    /// how often the type is used in the open project
    pub used: usize,
    pub action: DeleteAction,
}

#[derive(Serialize, Clone, Debug)]
pub struct DeleteOut {
    pub deleted: Vec<String>,
    pub deprecated: Vec<String>,
    pub message: String,
}

/// How often each type (lower case) occurs in the open project; empty without a project.
fn used_types(s: Option<&Session>, src: &ArtPaths) -> std::collections::HashMap<String, usize> {
    let mut m = std::collections::HashMap::new();
    if let Some(ov) = s.and_then(|s| parts_overview(s, src).ok()) {
        for c in ov.cabinets {
            for p in c.parts {
                *m.entry(p.typ.trim().to_lowercase()).or_insert(0) += p.qty;
            }
        }
    }
    m
}

/// What [`article_delete`] would do: per catalog id the maker, type, use in the open project and action.
/// EWF article data cannot be deleted (they belong to the maker).
pub fn article_delete_check(s: Option<&Session>, src: &ArtPaths, ids: &[String]) -> Result<Vec<DeleteRow>, String> {
    if ids.is_empty() {
        return Err("Keine Artikel gewählt.".into());
    }
    let cat = catalog_of(src);
    if let Some(t) = cat.offline_since() {
        return Err(format!("Der Katalog ist nicht erreichbar (lokale Kopie vom {t}): löschen geht erst wieder, wenn er erreichbar ist."));
    }
    let used = used_types(s, src);
    ids.iter()
        .map(|id| {
            let p = cat.product(id.trim()).ok_or_else(|| format!("Artikel „{id}“ steht nicht im Katalog (Artikeldaten von EWF lassen sich nicht löschen)."))?;
            let n = used.get(&p.typ.trim().to_lowercase()).copied().unwrap_or(0);
            Ok(DeleteRow { id: p.meta.id.clone(), maker: p.maker.clone(), typ: p.typ.clone(), used: n, action: if n > 0 { DeleteAction::Abkuendigen } else { DeleteAction::Loeschen } })
        })
        .collect()
}

/// Deletes catalog articles for good. One used in the open project is only deprecated (stays for the
/// parts list and old projects). Both are recorded in the catalog's change log.
pub fn article_delete(s: Option<&Session>, src: &ArtPaths, ids: &[String]) -> Result<DeleteOut, String> {
    let rows = article_delete_check(s, src, ids)?;
    let mut cat = catalog_of(src);
    let who = author();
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

/// Writes the articles (`ids`: only these catalog ids; empty = the whole catalog) as CSV (`.csv`, semicolon, UTF-8
/// with BOM), Excel (`.xlsx`) or BMEcat (`.xml`). The column titles are those the import knows: the file
/// can be read in again after editing. Returns the number of articles.
pub fn article_export(src: &ArtPaths, ids: &[String], to: &Path) -> Result<usize, String> {
    let cat = catalog_of(src);
    let products: Vec<&Product> = cat.products.iter().filter(|p| ids.is_empty() || ids.contains(&p.meta.id)).collect();
    let ext = to.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if let Some(parent) = to.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("Ordner {} nicht anlegbar: {e}", parent.display()))?;
    }
    if ext == "xml" {
        let company = src.company.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "Firma".into());
        std::fs::write(to, kxcatalog::bmecat_write::write(&products, &company)).map_err(|e| format!("{}: {e}", to.display()))?;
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
            let sheet = kxcatalog::xlsx::Sheet { name: "Artikel".into(), rows };
            std::fs::write(to, kxcatalog::xlsx_write::write(&[sheet])).map_err(|e| format!("{}: {e}", to.display()))?;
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

/// Types used in the project that the catalog does not know yet go into the catalog as new articles (with what the
/// article data know: name, maker, group, price, supplier, ETIM). Returns the number of new articles.
pub fn article_take_project(s: &Session, src: &ArtPaths) -> Result<usize, String> {
    let ov = parts_overview(s, src)?;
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
            cat.save_product(np, None, &author(), "Typ aus dem Projekt").map_err(|e| e.to_string())?;
            n += 1;
        }
    }
    Ok(n)
}

/// A type to choose.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypeCand {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    /// `artikeldaten` (EWF) or `katalog` (article master)
    pub source: &'static str,
    pub price: Option<f64>,
}

/// An article as a hit of the symbol search.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct ArtHit {
    pub typ: String,
    pub name: String,
    pub maker: String,
    pub group: String,
    pub article_no: String,
    /// `katalog` (article master) or `artikeldaten` (EWF)
    pub source: &'static str,
    pub price: Option<f64>,
    /// symbol that placing hangs on the pointer; empty: none (`missing` says why)
    pub symbol: String,
    pub missing: String,
}

/// An article a search matches.
pub struct ArtMatch {
    pub cand: TypeCand,
    pub article_no: String,
    /// symbol the product names (catalog only)
    pub symbol: String,
    pub score: u32,
}

/// How well a search word (lower case) matches an article, 0: not at all. Whole type before type start, article number,
/// maker, word start in name or group, anywhere.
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

/// Articles all words of the search match: the catalog first (without deprecated ones; it overrides the
/// article data), then the article data whose type it lacks. `only_group`: only articles of this group. One
/// logic for choosing a device type and for the symbol search.
pub fn article_matches(query: &str, only_group: Option<&str>, src: &ArtPaths) -> Vec<ArtMatch> {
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

/// A catalog product to choose.
#[derive(Serialize, Clone, Debug)]
pub struct ProductChoice {
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub article_no: String,
    pub price: Option<f64>,
    pub released: bool,
    /// `Pt1000, 2 Anschlüsse`, empty without a connection pattern
    pub summary: String,
}

/// What assigning a product to the device would change.
#[derive(Serialize, Clone, Debug)]
pub struct ArtPlan {
    pub rows: Vec<(String, String, String)>,
    /// pin from 1, now, after
    pub pins: Vec<(usize, String, String)>,
    pub warnings: Vec<String>,
}

/// Types to choose for a device, sorted by type: catalog and article data, all words of the search in type, name, maker,
/// group or article number. `only_group`: only articles of this group, from both sources.
pub fn type_candidates(query: &str, only_group: Option<&str>, limit: usize, src: &ArtPaths) -> Vec<TypeCand> {
    let mut v: Vec<TypeCand> = article_matches(query, only_group, src).into_iter().map(|m| m.cand).collect();
    v.sort_by(|a, b| a.typ.to_lowercase().cmp(&b.typ.to_lowercase()));
    v.truncate(limit.max(1));
    v
}

/// Articles for the symbol search, best first (catalog before article data at equal score); `max` 0: all.
pub fn best_matches(query: &str, max: usize, src: &ArtPaths) -> Vec<ArtMatch> {
    if query.trim().is_empty() {
        return vec![];
    }
    let mut ms = article_matches(query, None, src);
    ms.sort_by(|a, b| b.score.cmp(&a.score).then((a.cand.source != "katalog").cmp(&(b.cand.source != "katalog"))).then_with(|| a.cand.typ.to_lowercase().cmp(&b.cand.typ.to_lowercase())));
    ms.truncate(if max == 0 { ms.len() } else { max });
    ms
}

/// Catalog products to choose (words of the search in maker, type, article number; drafts and released ones).
pub fn article_products(query: &str, limit: usize, src: &ArtPaths) -> Vec<ProductChoice> {
    let cat = catalog_of(src);
    article::products_for(&cat, None, query)
        .into_iter()
        .take(limit.max(1))
        .map(|p| ProductChoice {
            id: p.meta.id.clone(),
            maker: p.maker.clone(),
            typ: p.typ.clone(),
            article_no: p.article_no.clone(),
            price: p.price,
            released: p.meta.status == Status::Released,
            summary: p.connection.as_ref().map(article::summary).unwrap_or_default(),
        })
        .collect()
}

/// A catalog product by id, else by type.
pub fn find_product(src: &ArtPaths, id_or_typ: &str) -> Option<Product> {
    let cat = catalog_of(src);
    cat.product(id_or_typ.trim()).cloned().or_else(|| article::find_product(&cat, id_or_typ).cloned())
}

/// Sets the article type of a device (`obj`: an object of its group). If the catalog knows the type with a connection
/// pattern, the pins get the terminal names of the article. Returns the message.
pub fn apply_type(s: &mut Session, page: i64, sym: PlacementId, obj: ElementId, typ: &str, src: &ArtPaths) -> String {
    let typ = typ.trim();
    let product = if typ.is_empty() { None } else { article::find_product(&catalog_of(src), typ).cloned().filter(|p| p.connection.is_some()) };
    match product {
        Some(p) => article::apply(s, page, sym, &p).text(typ),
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

/// Before and after, if the device `sym` (type `typ_now`) got `product`.
pub fn plan_for(s: &Session, page: i64, sym: PlacementId, typ_now: &str, product: &str, src: &ArtPaths) -> Result<ArtPlan, String> {
    let new = find_product(src, product).ok_or_else(|| format!("Produkt „{product}“ gibt es im Katalog nicht."))?;
    let cat = catalog_of(src);
    let old = article::find_product(&cat, typ_now).cloned();
    let pins = article::pin_texts(s, page, sym);
    let sign = article::sign_of(s, sym);
    let p = article::plan(old.as_ref(), typ_now, &new, &pins, &sign, 0);
    Ok(ArtPlan { rows: p.rows.iter().map(|r| (r.what.to_string(), r.from.clone(), r.to.clone())).collect(), pins: p.pins, warnings: p.warnings })
}

/// The symbol and article group an article names for placing it: the symbol of the catalog product (may be empty) and
/// its group, else the group in the article data.
pub fn symbol_and_group(typ: &str, src: &ArtPaths) -> Result<(String, String), String> {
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
    Ok((symbol, group))
}
