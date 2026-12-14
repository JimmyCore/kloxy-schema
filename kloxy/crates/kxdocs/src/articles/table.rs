//! The article table: rows from both sources, editing a cell, adding, deleting and exporting.

use super::*;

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

pub(super) fn item_of(cat: &Catalog, p: &Product) -> ArticleItem {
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

pub(super) fn item_of_ewf(a: &Article) -> ArticleItem {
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

pub(super) fn today() -> String {
    kxcatalog::store::now_iso().chars().take(10).collect()
}

pub(super) fn set_field(p: &mut Product, field: ArtField, value: &str) -> Result<(), String> {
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
pub(super) fn used_types(s: Option<&Session>, src: &ArtPaths) -> Used {
    s.and_then(|s| parts_overview(s, src).ok()).map(|ov| used_in(&ov)).unwrap_or_default()
}

/// How often the open project uses each type (lower case), from its parts.
pub type Used = std::collections::HashMap<String, usize>;

/// The use of each type in the parts of a project.
pub fn used_in(ov: &PartsOverview) -> Used {
    let mut m = Used::new();
    for c in &ov.cabinets {
        for p in &c.parts {
            *m.entry(p.typ.trim().to_lowercase()).or_insert(0) += p.qty;
        }
    }
    m
}

/// What [`article_delete`] would do: per catalog id the maker, type, use in the open project and action.
/// EWF article data cannot be deleted (they belong to the maker).
pub fn article_delete_check(s: Option<&Session>, src: &ArtPaths, ids: &[String]) -> Result<Vec<DeleteRow>, String> {
    article_delete_check_used(&used_types(s, src), src, ids)
}

/// [`article_delete_check`] with the use of the types in the open project given.
pub fn article_delete_check_used(used: &Used, src: &ArtPaths, ids: &[String]) -> Result<Vec<DeleteRow>, String> {
    if ids.is_empty() {
        return Err("Keine Artikel gewählt.".into());
    }
    let cat = catalog_of(src);
    if let Some(t) = cat.offline_since() {
        return Err(format!("Der Katalog ist nicht erreichbar (lokale Kopie vom {t}): löschen geht erst wieder, wenn er erreichbar ist."));
    }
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
    article_delete_used(&used_types(s, src), src, ids)
}

/// [`article_delete`] with the use of the types in the open project given.
pub fn article_delete_used(used: &Used, src: &ArtPaths, ids: &[String]) -> Result<DeleteOut, String> {
    let rows = article_delete_check_used(used, src, ids)?;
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

pub(super) const EXPORT_HEAD: [&str; 13] =
    ["Hersteller", "Typ", "Artikelnr.", "Bezeichnung", "Artikelgruppe", "Preis", "Preisstand", "Lieferant", "ETIM", "Bemerkung", "Aggregat", "Status", "Herkunft"];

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
    article_take_overview(&parts_overview(s, src)?, src)
}

/// [`article_take_project`] from the parts of a project already read.
pub fn article_take_overview(ov: &PartsOverview, src: &ArtPaths) -> Result<usize, String> {
    let mut cat = catalog_of(src);
    let arts = articles_data(src);
    let mut n = 0;
    for c in &ov.cabinets {
        for p in &c.parts {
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
