//! Finding articles: scored matches and type candidates for a device.

use super::*;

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
    pub reason: &'static str,
    pub order: String,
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
    pub reason: &'static str,
    pub order: String,
    pub cand: TypeCand,
    pub article_no: String,
    /// symbol the product names (catalog only)
    pub symbol: String,
    pub score: u32,
    pub ambiguous: bool,
    pub approximate: bool,
    pub needs_mapping: bool,
}

/// Ranking is shared with the agent. The desktop omits withdrawn entries
/// and refuses to arm a placement for an approximate suggestion.
pub fn article_matches(query: &str, only_group: Option<&str>, src: &ArtPaths) -> Vec<ArtMatch> {
    let table = article_table(src);
    ArticleIndex::new(&table)
        .query(query)
        .into_iter()
        .filter_map(|found| {
            let a = found.item;
            if a.status == Status::Deprecated || a.typ.trim().is_empty() || only_group.is_some_and(|want| !a.group.trim().eq_ignore_ascii_case(want.trim())) {
                return None;
            }
            let name = if a.name.is_empty() { format!("{} {}", a.maker, a.typ).trim().to_string() } else { a.name.clone() };
            let source = if a.origin == ArtOrigin::Katalog { "katalog" } else { "artikeldaten" };
            Some(ArtMatch {
                reason: found.reason,
                order: found.order().into(),
                cand: TypeCand { typ: a.typ.clone(), name, maker: a.maker.clone(), group: a.group.clone(), source, price: a.price },
                article_no: a.article_no.clone(),
                symbol: a.search.symbol.clone(),
                needs_mapping: a.search.evidence,
                ambiguous: found.ambiguous,
                approximate: found.approximate,
                score: found.score,
            })
        })
        .collect()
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

/// Types to choose for a device, sorted by type: catalog and article data, all words of the search in type, name, maker,
/// group or article number. `only_group`: only articles of this group, from both sources.
pub fn type_candidates(query: &str, only_group: Option<&str>, limit: usize, src: &ArtPaths) -> Vec<TypeCand> {
    let mut v: Vec<TypeCand> = article_matches(query, only_group, src).into_iter().filter(|m| !m.ambiguous && !m.needs_mapping && !m.approximate).map(|m| m.cand).collect();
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
