//! Finding articles: scored matches and type candidates for a device.

use super::*;
use kxcatalog::repository::Articles;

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
    pub ambiguous: bool,
    pub needs_mapping: bool,
}

/// How well a search word (lower case) matches an article, 0: not at all. Whole type before type start, article number,
/// maker, word start in name or group, anywhere.
pub(super) fn art_score(w: &str, typ: &str, no: &str, maker: &str, name: &str, group: &str) -> u32 {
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
    let data = articles_data(src);
    let key = |typ: &str| typ.trim().to_ascii_lowercase();
    let mut counts = std::collections::HashMap::new();
    for p in cat.products() {
        let count = counts.entry(key(&p.typ)).or_insert(0usize);
        if p.meta.status != Status::Deprecated {
            *count += 1;
        }
    }
    let mut legacy = std::collections::HashMap::new();
    for a in data.iter() {
        *legacy.entry(key(&a.typ)).or_insert(0usize) += 1;
    }
    let mut v: Vec<ArtMatch> = Vec::new();
    for p in cat.products().iter().filter(|p| p.meta.status != Status::Deprecated && !p.typ.trim().is_empty()) {
        if !in_group(&p.group) {
            continue;
        }
        let Some(sc) = score(&p.typ, &p.article_no, &p.maker, &p.name, &p.group) else { continue };
        let name = if p.name.is_empty() { format!("{} {}", p.maker, p.typ).trim().to_string() } else { p.name.clone() };
        let symbol = p.connection.as_ref().map(|c| c.symbol.trim().to_string()).unwrap_or_default();
        v.push(ArtMatch {
            cand: TypeCand { typ: p.typ.clone(), name, maker: p.maker.clone(), group: p.group.clone(), source: "katalog", price: p.price },
            article_no: p.article_no.clone(),
            symbol,
            needs_mapping: !p.evidence.is_empty(),
            ambiguous: counts[&key(&p.typ)] > 1,
            score: sc,
        });
    }
    for a in data.iter() {
        if !in_group(&a.group) || counts.contains_key(&key(&a.typ)) || a.typ.trim().is_empty() {
            continue;
        }
        let Some(sc) = score(&a.typ, "", &a.maker, &a.name, &a.group) else { continue };
        v.push(ArtMatch {
            cand: TypeCand { typ: a.typ.clone(), name: a.name.clone(), maker: a.maker.clone(), group: a.group.clone(), source: "artikeldaten", price: None },
            article_no: String::new(),
            symbol: String::new(),
            needs_mapping: false,
            ambiguous: legacy[&key(&a.typ)] > 1,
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

/// Types to choose for a device, sorted by type: catalog and article data, all words of the search in type, name, maker,
/// group or article number. `only_group`: only articles of this group, from both sources.
pub fn type_candidates(query: &str, only_group: Option<&str>, limit: usize, src: &ArtPaths) -> Vec<TypeCand> {
    let mut v: Vec<TypeCand> = article_matches(query, only_group, src).into_iter().filter(|m| !m.ambiguous && !m.needs_mapping).map(|m| m.cand).collect();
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
