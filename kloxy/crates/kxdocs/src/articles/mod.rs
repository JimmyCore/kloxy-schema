//! The article master: the company catalog (`kxcatalog`) holds aggregates with their aggregate type and electrical
//! articles without one. Price with date, supplier, article number, name, group and note sit on the product. The EWF
//! article data (`Artikeldaten/*.txt`) stay a read source: they appear in the table and the search with their origin;
//! changing a cell takes the article into the catalog. The old company list of a former version is taken into the
//! catalog once, the file stays as a backup.
//!
//! Every function takes the resolved folders ([`ArtPaths`]); the core fills in the defaults from its settings.

use crate::evaluations::PartsOverview;
use kxcatalog::import::{self, ImportOptions, RowOutcome, Table};
use kxcatalog::pricelist;
use kxcatalog::repository::Articles;
use kxcatalog::{Author, Meta, Product, Status};
use kxmodel::articles::{load_articles, Article};
use kxmodel::ElementId;
use kxsdk::api::plant::article;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

mod device;
mod index;
pub use index::Index as ArticleIndex;
mod search;
mod table;

pub use device::*;
pub use search::*;
pub use table::*;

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

pub(super) type ArticleCache = Option<(PathBuf, std::time::SystemTime, Arc<Vec<Article>>)>;
pub(super) static ARTICLES: Mutex<ArticleCache> = Mutex::new(None);

/// Newest change time of the files in a folder (tells whether the article data must be read again).
pub(super) fn stamp(dir: &Path) -> std::time::SystemTime {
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

/// The company's old article list (in the company folder).
pub fn price_file(company: &Path) -> PathBuf {
    company.join(kxsdk::api::files::former::PRICE_LIST)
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
    let mut cat = kxcatalog::store::company(&root);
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
pub fn catalog_of(src: &ArtPaths) -> impl kxcatalog::repository::CompanyCatalog + use<> {
    let _ = migrate_company_list(src);
    kxcatalog::store::company(&src.catalog)
}

/// Prices, suppliers and article numbers of the article master by type (for the parts list). Deprecated ones do not count.
pub fn price_map(src: &ArtPaths) -> std::collections::HashMap<String, kxmodel::articles::PriceEntry> {
    prices_from(&catalog_of(src))
}

fn prices_from(cat: &dyn kxcatalog::repository::Articles) -> std::collections::HashMap<String, kxmodel::articles::PriceEntry> {
    let mut m = std::collections::HashMap::new();
    for p in cat.products().iter().filter(|p| p.meta.status != Status::Deprecated && !p.typ.trim().is_empty()) {
        // when two makers share a type, the released one wins
        let e = price_entry(p);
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

fn price_entry(p: &kxcatalog::Product) -> kxmodel::articles::PriceEntry {
    kxmodel::articles::PriceEntry {
        price: p.price,
        supplier: p.supplier.trim().to_string(),
        etim: p.etim.trim().to_string(),
        article_no: p.article_no.trim().to_string(),
        name: p.name.trim().to_string(),
        maker: p.maker.trim().to_string(),
    }
}

/// Keep the project label when a new supplier lists the article under a different number.
/// Ambiguous project labels cannot safely provide a price for a grouped offer.
pub fn project_prices(src: &ArtPaths, project: &kxproject::Project) -> std::collections::HashMap<String, kxmodel::articles::PriceEntry> {
    let cat = catalog_of(src);
    let mut prices = prices_from(&cat);
    let mut seen = std::collections::HashMap::new();
    for (_, a) in project.objects().articles.iter().filter(|(_, a)| !a.article_key.is_empty()) {
        let typ = a.article.trim();
        let product = cat.resolve_article(&a.article, &a.article_key).product().filter(|p| p.meta.status != Status::Deprecated);
        let id = product.map(|p| p.meta.id.as_str());
        let previous = seen.entry(typ).or_insert(id);
        if *previous != id {
            *previous = None;
        }
        if let Some(p) = product.filter(|_| previous.is_some()) {
            prices.insert(typ.to_owned(), price_entry(p));
        } else {
            prices.remove(typ);
        }
    }
    prices
}

/// A label bound to a portable key must never inherit another supplier's description or price.
pub(crate) fn legacy_articles<'a>(articles: &'a [Article], project: &kxproject::Project) -> std::collections::HashMap<&'a str, &'a Article> {
    let mut by_type: std::collections::HashMap<_, _> = articles.iter().map(|a| (a.typ.trim(), a)).collect();
    for (_, article) in project.objects().articles.iter().filter(|(_, a)| !a.article_key.is_empty()) {
        by_type.remove(article.article.trim());
    }
    by_type
}

#[cfg(test)]
mod tests {
    use super::*;
    use kxproject::{Edit, Object, Project, ProjectArticle};

    #[test]
    fn a_bound_label_never_uses_an_unrelated_legacy_description_or_price() {
        let mut project = Project::new();
        let mut row = ProjectArticle { article: "A".into(), quantity: 1.0, ..Default::default() };
        row.article_key.gtin = "00123456789012".into();
        project.apply(&Edit::Add(Object::ProjectArticle(row))).unwrap();
        let old = Article { typ: "A".into(), name: "Old".into(), maker: "Other".into(), group: String::new(), fields: vec![("Preis".into(), "99".into())] };
        let articles = [old];
        let legacy = legacy_articles(&articles, &project);
        let current = price_entry(&Product { name: "New".into(), maker: "Maker".into(), ..Default::default() });
        let part = kxmodel::articles::part_data("A", "", legacy.get("A").copied(), Some(&current));
        assert_eq!(part.name, "New");
        assert_eq!(part.maker, "Maker");
        assert_eq!(part.price, None);
    }
}
