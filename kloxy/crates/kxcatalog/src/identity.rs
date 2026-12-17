//! An article can be known under different local ids at two suppliers.
use crate::Product;

#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ArticleKey {
    pub gtin: String,
    pub maker: String,
    pub order_number: String,
}

#[derive(Debug, PartialEq)]
pub enum Resolution<'a> {
    Found(&'a Product),
    Missing,
    Ambiguous,
    Conflict,
}

fn same(a: &str, b: &str) -> bool {
    !a.trim().is_empty() && a.trim().eq_ignore_ascii_case(b.trim())
}

/// First occurrence of each portable key within a single supplier file.
#[derive(Default)]
pub struct ImportKeys {
    gtins: std::collections::BTreeMap<String, usize>,
    orders: std::collections::BTreeMap<(String, String), usize>,
}

impl ImportKeys {
    pub fn record(&mut self, key: &ArticleKey, row: usize) -> Result<(), usize> {
        let order = (key.maker.trim().to_ascii_lowercase(), key.order_number.trim().to_ascii_lowercase());
        let gtin = key.gtin.trim();
        if let Some(first) = self.gtins.get(gtin).or_else(|| self.orders.get(&order)) {
            return Err(*first);
        }
        if !gtin.is_empty() {
            self.gtins.insert(gtin.to_owned(), row);
        }
        if !order.0.is_empty() && !order.1.is_empty() {
            self.orders.insert(order, row);
        }
        Ok(())
    }
}

impl ArticleKey {
    pub fn is_empty(&self) -> bool {
        self.gtin.trim().is_empty() && (self.maker.trim().is_empty() || self.order_number.trim().is_empty())
    }

    pub fn matches(&self, product: &Product) -> bool {
        same(&self.gtin, &product.gtin) || (same(&self.maker, &product.maker) && same(&self.order_number, &product.order_number))
    }

    pub fn resolve<'a>(&self, products: &'a [Product]) -> Resolution<'a> {
        if self.is_empty() {
            return Resolution::Missing;
        }
        let mut found = None;
        for p in products {
            let gtin = same(&self.gtin, &p.gtin);
            let order = same(&self.maker, &p.maker) && same(&self.order_number, &p.order_number);
            if !gtin && !order {
                continue;
            }
            if !gtin && !self.gtin.trim().is_empty() && !p.gtin.trim().is_empty() {
                return Resolution::Conflict;
            }
            if !order && !self.order_number.trim().is_empty() && !p.order_number.trim().is_empty() && !self.maker.trim().is_empty() && !p.maker.trim().is_empty() {
                return Resolution::Conflict;
            }
            if found.replace(p).is_some() {
                return Resolution::Ambiguous;
            }
        }
        found.map_or(Resolution::Missing, Resolution::Found)
    }
}

impl Product {
    pub fn article_key(&self) -> ArticleKey {
        let key = ArticleKey { gtin: self.gtin.clone(), maker: self.maker.clone(), order_number: self.order_number.clone() };
        if key.is_empty() {
            ArticleKey::default()
        } else {
            key
        }
    }
}

impl<'a> Resolution<'a> {
    pub fn product(self) -> Option<&'a Product> {
        match self {
            Self::Found(product) => Some(product),
            _ => None,
        }
    }
}

/// Only legacy records without a portable key may fall back to the company article number.
pub fn resolve_number<'a>(products: &'a [Product], number: &str, key: &ArticleKey) -> Resolution<'a> {
    if !key.is_empty() {
        return key.resolve(products);
    }
    if number.trim().is_empty() {
        return Resolution::Missing;
    }
    let mut matches = products.iter().filter(|p| same(number, &p.article_no) || same(number, &p.meta.id));
    match (matches.next(), matches.next()) {
        (None, _) => Resolution::Missing,
        (Some(p), None) => Resolution::Found(p),
        _ => Resolution::Ambiguous,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(id: &str, maker: &str, gtin: &str) -> Product {
        Product { meta: crate::Meta::new(id), maker: maker.into(), typ: "Universal".into(), gtin: gtin.into(), order_number: "A-2".into(), ..Default::default() }
    }

    #[test]
    fn changing_source_preserves_identity_despite_different_local_ids() {
        let old = item("local", " ABB ", "00123456789012");
        let products = [item("other", "Other", "00000000000017"), item("remote", "abb", "00123456789012")];
        assert_eq!(old.article_key().resolve(&products), Resolution::Found(&products[1]));
        assert_eq!(item("local", "ABB", "").article_key().resolve(&products), Resolution::Found(&products[1]));
        assert_eq!(ArticleKey::default().resolve(&products), Resolution::Missing);
    }

    #[test]
    fn company_number_does_not_override_a_known_key() {
        let mut old = item("one", "ABB", "00123456789012");
        old.article_no = "P-12".into();
        let mut other = item("two", "Other", "00000000000017");
        other.article_no = old.article_no.clone();
        let key = old.article_key();
        assert_eq!(resolve_number(&[other.clone()], "P-12", &key), Resolution::Missing);
        assert_eq!(resolve_number(&[old, other], "P-12", &ArticleKey::default()), Resolution::Ambiguous);
    }

    #[test]
    fn duplicate_order_numbers_are_scoped_to_the_maker() {
        let mut keys = ImportKeys::default();
        assert_eq!(keys.record(&item("a", "ABB", "").article_key(), 2), Ok(()));
        assert_eq!(keys.record(&item("b", "Other", "").article_key(), 3), Ok(()));
        assert_eq!(keys.record(&item("c", "abb", "").article_key(), 4), Err(2));
    }

    #[test]
    fn inconsistent_and_duplicate_keys_are_never_resolved_by_position() {
        let key = item("old", "A", "00123456789012").article_key();
        let a = item("a", "A", "00123456789012");
        let b = item("b", "A", "00000000000017");
        assert_eq!(key.resolve(&[a.clone(), b]), Resolution::Conflict);
        assert_eq!(key.resolve(&[a.clone(), a]), Resolution::Ambiguous);
    }
}
