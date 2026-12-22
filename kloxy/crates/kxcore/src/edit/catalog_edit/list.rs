//! The list of types and products for the maintain-catalog window.

use super::access::dir_or_default;
use kxcatalog::model::{Product, Status};
use kxcatalog::repository::CompanyCatalog;
use kxcatalog::{HitKind, SearchOptions};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// An aggregate type in the list (read only; types are released or deprecated here, not rebuilt).
#[derive(Serialize, Clone, Debug)]
pub struct TypeRow {
    pub id: String,
    pub code: String,
    pub name: String,
    pub status: Status,
    pub version: u32,
    /// Number of products of this type
    pub products: usize,
    /// Parameters of the type (key, label): the "technical data" fields of a product
    pub params: Vec<kxcatalog::ParamDef>,
}

/// A product with all fields the dialog shows and edits.
#[derive(Serialize, Clone, Debug)]
pub struct ProductRow {
    pub evidence: Vec<kxcatalog::equipment::evidence::Record>,
    pub id: String,
    pub maker: String,
    pub typ: String,
    pub aggregate_type: String,
    /// `PU Pumpe`
    pub type_label: String,
    pub article_no: String,
    pub gtin: String,
    pub order_number: String,
    pub supplier: String,
    pub price: Option<f64>,
    pub etim: String,
    pub datasheet: String,
    pub status: Status,
    pub version: u32,
    pub data: BTreeMap<String, String>,
    pub signal: String,
    pub supply: String,
    pub va: Option<f64>,
    pub range: String,
    /// Schematic symbol of the article (`ETR016`)
    pub symbol: String,
    /// `1:+24 V, 2:GND`
    pub terminals: String,
    /// Number of ETIM features from manufacturer data
    pub features: usize,
    pub changed_at: String,
    pub changed_by: String,
}

fn product_row(cat: &dyn kxcatalog::repository::CatalogView, p: &Product) -> ProductRow {
    let c = p.connection.clone().unwrap_or_default();
    let type_label = cat.aggregate_type(&p.aggregate_type).map(|t| format!("{} {}", t.code, t.name)).unwrap_or_else(|| p.aggregate_type.clone());
    ProductRow {
        evidence: p.evidence.clone(),
        id: p.meta.id.clone(),
        maker: p.maker.clone(),
        typ: p.typ.clone(),
        aggregate_type: p.aggregate_type.clone(),
        type_label,
        article_no: p.article_no.clone(),
        gtin: p.gtin.clone(),
        order_number: p.order_number.clone(),
        supplier: p.supplier.clone(),
        price: p.price,
        etim: p.etim.clone(),
        datasheet: p.datasheet.clone(),
        status: p.meta.status,
        version: p.meta.version,
        data: p.data.clone(),
        signal: c.signal.clone(),
        supply: c.supply.clone(),
        va: c.va,
        range: c.range.clone(),
        symbol: c.symbol.clone(),
        terminals: c.terminals_text(),
        features: p.features.len(),
        changed_at: p.meta.changed_at.clone(),
        changed_by: p.meta.changed_by.clone(),
    }
}

/// The catalog for the "maintain catalog" window.
#[derive(Serialize, Clone, Debug)]
pub struct CatalogList {
    pub dir: String,
    /// the folder exists
    pub exists: bool,
    pub types: Vec<TypeRow>,
    pub products: Vec<ProductRow>,
    /// all products of the catalog (without search and filter)
    pub total_products: usize,
    /// files that could not be read
    pub problems: Vec<String>,
}

/// Types and products matching `query` (words in any order, umlauts and case ignored; empty = everything).
/// `type_id`: only products of this type. Deprecated ones only with `include_deprecated`.
pub fn list(dir: Option<&Path>, query: &str, type_id: Option<&str>, include_deprecated: bool) -> CatalogList {
    let root = dir_or_default(dir);
    let cat = kxcatalog::store::company(&root);
    list_from(&cat, &root, query, type_id, include_deprecated, cat.problems().to_vec())
}

pub(super) fn list_from(cat: &dyn kxcatalog::repository::CatalogView, root: &Path, query: &str, type_id: Option<&str>, include_deprecated: bool, problems: Vec<String>) -> CatalogList {
    let hits = kxcatalog::search::search(cat, query, &SearchOptions { include_deprecated, ..Default::default() });
    let mut types: Vec<TypeRow> = hits
        .iter()
        .filter(|h| h.kind == HitKind::Type)
        .filter_map(|h| cat.aggregate_type(&h.id))
        .map(|t| TypeRow {
            id: t.meta.id.clone(),
            code: t.code.clone(),
            name: t.name.clone(),
            status: t.meta.status,
            version: t.meta.version,
            products: cat.products().iter().filter(|p| p.aggregate_type == t.meta.id).count(),
            params: t.params.clone(),
        })
        .collect();
    types.sort_by(|a, b| (a.code.as_str(), a.id.as_str()).cmp(&(b.code.as_str(), b.id.as_str())));
    let mut products: Vec<ProductRow> = hits
        .iter()
        .filter(|h| h.kind == HitKind::Product)
        .filter_map(|h| cat.product(&h.id))
        .filter(|p| type_id.map(|t| t.is_empty() || p.aggregate_type == t).unwrap_or(true))
        .map(|p| product_row(cat, p))
        .collect();
    if query.trim().is_empty() {
        products.sort_by(|a, b| (kxcatalog::search::fold(&a.maker), kxcatalog::search::fold(&a.typ)).cmp(&(kxcatalog::search::fold(&b.maker), kxcatalog::search::fold(&b.typ))));
    }
    CatalogList { dir: root.display().to_string(), exists: root.is_dir(), types, products, total_products: cat.products().len(), problems }
}
