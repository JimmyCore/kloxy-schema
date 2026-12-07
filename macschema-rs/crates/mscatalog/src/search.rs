//! Searching the catalog (for the catalog tab and for pickers).
//!
//! * Several words = all of them must occur (any order, anywhere in the entry).
//! * Case and umlauts do not matter (`pumpe`, `Pumpe`, `bruhl`, `Brühl` find the same).
//! * Better matches first: AKS code exact, then start of a word, then somewhere inside.
//!   Released before draft before deprecated; deprecated ones are only returned on request.

use crate::model::{AggregateType, Product, Status};
use crate::store::Catalog;

#[derive(Clone, Debug, PartialEq)]
pub enum HitKind {
    Type,
    Product,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    /// entry id (`pu.kreiselpumpe`, `prod.grundfos-magna3`)
    pub id: String,
    /// first line in a result list
    pub title: String,
    /// second line (what else is useful to tell entries apart)
    pub detail: String,
    pub status: Status,
    /// the higher, the better (only to sort)
    pub score: u32,
}

#[derive(Clone, Debug, Default)]
pub struct SearchOptions {
    pub include_deprecated: bool,
    /// only entries for this AKS code (types of the code, products of types of the code)
    pub code: Option<String>,
    pub limit: Option<usize>,
}

/// Lower case, `ä→a ö→o ü→u é→e ß→ss`, so that typing without umlauts finds them.
pub fn fold(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        match c {
            'ä' | 'à' | 'á' | 'â' => o.push('a'),
            'ö' | 'ò' | 'ó' | 'ô' => o.push('o'),
            'ü' | 'ù' | 'ú' | 'û' => o.push('u'),
            'é' | 'è' | 'ê' | 'ë' => o.push('e'),
            'î' | 'ï' | 'í' | 'ì' => o.push('i'),
            'ç' => o.push('c'),
            'ß' => o.push_str("ss"),
            c => o.push(c),
        }
    }
    o
}

fn words(s: &str) -> Vec<String> {
    fold(s).split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(str::to_string).collect()
}

/// 0 = no match; otherwise the score of one query word against the words and the whole text of an entry.
fn word_score(q: &str, entry_words: &[String], haystack: &str) -> u32 {
    if entry_words.iter().any(|w| w == q) {
        30
    } else if entry_words.iter().any(|w| w.starts_with(q)) {
        20
    } else if haystack.contains(q) {
        10
    } else {
        0
    }
}

fn status_bonus(s: Status) -> u32 {
    match s {
        Status::Released => 6,
        Status::Draft => 3,
        Status::Deprecated => 0,
    }
}

fn type_text(t: &AggregateType) -> String {
    format!("{} {} {} {} {}", t.code, t.name, t.category, t.trades.join(" "), t.note)
}

fn product_text(p: &Product, ty: Option<&AggregateType>) -> String {
    let mut s = format!("{} {} {} {} {} {} {} {} {}", p.maker, p.typ, p.article_no, p.supplier, p.etim, p.aggregate_type, p.name, p.group, p.note);
    if let Some(t) = ty {
        s.push(' ');
        s.push_str(&t.code);
        s.push(' ');
        s.push_str(&t.name);
    }
    for (k, v) in &p.data {
        s.push(' ');
        s.push_str(k);
        s.push(' ');
        s.push_str(v);
    }
    s
}

impl Catalog {
    /// Types and products matching `query`, best first. An empty query lists everything (sorted).
    pub fn search(&self, query: &str, opt: &SearchOptions) -> Vec<Hit> {
        let qs = words(query);
        let mut out: Vec<Hit> = Vec::new();

        for t in &self.types {
            if t.meta.status == Status::Deprecated && !opt.include_deprecated {
                continue;
            }
            if opt.code.as_deref().is_some_and(|c| c != t.code) {
                continue;
            }
            let text = type_text(t);
            if let Some(score) = match_all(&qs, &text, Some(&t.code)) {
                out.push(Hit {
                    kind: HitKind::Type,
                    id: t.meta.id.clone(),
                    title: format!("{} {}", t.code, t.name),
                    detail: t.category.clone(),
                    status: t.meta.status,
                    score: score + status_bonus(t.meta.status) + 1,
                });
            }
        }

        for p in &self.products {
            if p.meta.status == Status::Deprecated && !opt.include_deprecated {
                continue;
            }
            let ty = self.aggregate_type(&p.aggregate_type);
            if let Some(c) = &opt.code {
                if ty.map(|t| &t.code) != Some(c) {
                    continue;
                }
            }
            let text = product_text(p, ty);
            if let Some(score) = match_all(&qs, &text, ty.map(|t| t.code.as_str())) {
                let mut detail = ty.map(|t| format!("{} {}", t.code, t.name)).unwrap_or_else(|| if p.aggregate_type.is_empty() { p.name.clone() } else { p.aggregate_type.clone() });
                if !p.article_no.is_empty() {
                    detail.push_str(&format!(", {}", p.article_no));
                }
                if let Some(price) = p.price {
                    detail.push_str(&format!(", {price:.2}"));
                }
                out.push(Hit {
                    kind: HitKind::Product,
                    id: p.meta.id.clone(),
                    title: format!("{} {}", p.maker, p.typ).trim().to_string(),
                    detail,
                    status: p.meta.status,
                    score: score + status_bonus(p.meta.status),
                });
            }
        }

        // best first; ties: types before products, then alphabetical (stable and predictable)
        out.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| (a.kind == HitKind::Product).cmp(&(b.kind == HitKind::Product))).then_with(|| fold(&a.title).cmp(&fold(&b.title))));
        if let Some(n) = opt.limit {
            out.truncate(n);
        }
        out
    }
}

/// `Some(score)` when every query word occurs; an empty query matches everything with score 0.
fn match_all(qs: &[String], text: &str, code: Option<&str>) -> Option<u32> {
    if qs.is_empty() {
        return Some(0);
    }
    let hay = fold(text);
    let ew = words(text);
    let mut total = 0;
    for q in qs {
        let mut s = word_score(q, &ew, &hay);
        if s == 0 {
            return None;
        }
        // the AKS code typed exactly ("pu") is the most likely wish
        if code.is_some_and(|c| fold(c) == *q) {
            s += 20;
        }
        total += s;
    }
    Some(total)
}
