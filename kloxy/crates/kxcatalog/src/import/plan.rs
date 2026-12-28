//! The plan of an import: what would happen to each row.

use super::mapping::{Field, Mapping};
use super::table::{parse_number, Table};
use crate::identity::{ArticleKey, Resolution};
use crate::model::{valid_id, Meta, Product, Status};
use crate::repository::CatalogView;
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default)]
pub struct ImportOptions {
    pub mapping: Mapping,
    /// AKS code for rows that give none (or all rows, when there is no code column); without one such rows are
    /// electrical articles
    pub default_code: Option<String>,
    /// date of the price list (`2026-12-05`): new prices carry it
    pub price_date: Option<String>,
}

/// What would happen to one row.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub enum RowOutcome {
    New {
        row: usize,
        product: Product,
    },
    /// existing product, these fields change (`Preis`, `Lieferant` …)
    Changed {
        row: usize,
        product: Product,
        fields: Vec<String>,
    },
    Unchanged {
        row: usize,
        id: String,
    },
    Skipped {
        row: usize,
        reason: String,
    },
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub struct ImportPlan {
    pub outcomes: Vec<RowOutcome>,
}

impl ImportPlan {
    /// (new, changed, unchanged, skipped)
    pub fn counts(&self) -> (usize, usize, usize, usize) {
        let mut c = (0, 0, 0, 0);
        for o in &self.outcomes {
            match o {
                RowOutcome::New { .. } => c.0 += 1,
                RowOutcome::Changed { .. } => c.1 += 1,
                RowOutcome::Unchanged { .. } => c.2 += 1,
                RowOutcome::Skipped { .. } => c.3 += 1,
            }
        }
        c
    }
}

/// `Grundfos`, `Magna3 32-80` → `prod.grundfos-magna3-32-80`
pub fn product_id(maker: &str, typ: &str) -> String {
    entry_id("prod", maker, typ)
}

pub(crate) fn entry_id(prefix: &str, maker: &str, typ: &str) -> String {
    let slug = |s: &str| {
        let mut out = String::new();
        for c in s.to_lowercase().chars() {
            match c {
                'ä' => out.push_str("ae"),
                'ö' => out.push_str("oe"),
                'ü' => out.push_str("ue"),
                'ß' => out.push_str("ss"),
                c if c.is_ascii_alphanumeric() => out.push(c),
                _ if !out.ends_with('-') && !out.is_empty() => out.push('-'),
                _ => {}
            }
        }
        out.trim_end_matches('-').to_string()
    };
    // an article without maker (company list): the type alone
    let maker = slug(maker);
    let typ = slug(typ);
    if maker.is_empty() && typ.is_empty() {
        return String::new();
    }
    let base = if maker.is_empty() { format!("{prefix}.{typ}") } else { format!("{prefix}.{maker}-{typ}") };
    crate::model::available_id(&base, |_| false)
}

/// The product a row means: same id, else (row without maker) the only product of that type, else a product of that
/// type that has no maker yet (from the company list) and gets one now.
fn existing<'c>(cat: &'c dyn CatalogView, id: &str, maker: &str, typ: &str) -> Option<&'c Product> {
    if let Some(p) = cat.product(id) {
        return Some(p);
    }
    let same: Vec<&Product> = cat.products().iter().filter(|p| p.typ.trim().eq_ignore_ascii_case(typ)).collect();
    if maker.is_empty() {
        return if same.len() == 1 { Some(same[0]) } else { None };
    }
    same.into_iter().find(|p| p.maker.trim().is_empty())
}

/// Reads the table and says what an import would do. Writes nothing.
pub fn plan(cat: &dyn CatalogView, table: &Table, opt: &ImportOptions) -> ImportPlan {
    let col = |f: Field| opt.mapping.fields.iter().find(|(_, v)| **v == f).map(|(i, _)| *i);
    let cell = |r: &[String], f: Field| col(f).and_then(|i| r.get(i)).map(|s| s.trim().to_string()).unwrap_or_default();
    let mut out = ImportPlan::default();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    let mut keys = crate::identity::ImportKeys::default();
    for (n, r) in table.rows.iter().enumerate() {
        let row = table.line(n); // as shown in a spreadsheet
        let skip = |reason: String| RowOutcome::Skipped { row, reason };
        let (maker, typ) = (cell(r, Field::Maker), cell(r, Field::Typ));
        if typ.is_empty() {
            out.outcomes.push(skip("Typ fehlt".into()));
            continue;
        }
        // without code: an electrical article (no aggregate type)
        let code = Some(cell(r, Field::AggregateCode).to_uppercase()).filter(|c| !c.is_empty()).or_else(|| opt.default_code.clone().map(|c| c.to_uppercase()).filter(|c| !c.is_empty()));
        let ty = match &code {
            None => None,
            Some(code) => match cat.type_for_code(code) {
                Some(t) => Some(t),
                None => {
                    out.outcomes.push(skip(format!("Aggregattyp „{code}“ gibt es im Katalog nicht")));
                    continue;
                }
            },
        };
        let ty_id = ty.map(|t| t.meta.id.clone()).unwrap_or_default();
        let key = ArticleKey { maker: maker.clone(), gtin: cell(r, Field::Gtin), order_number: cell(r, Field::OrderNumber) };
        if maker.is_empty() && !key.order_number.is_empty() {
            out.outcomes.push(skip("Hersteller zur Bestellnummer fehlt".into()));
            continue;
        }
        let old = match cat.resolve_article("", &key) {
            Resolution::Found(p) => Some(p),
            Resolution::Missing => {
                let candidate = existing(cat, &product_id(&maker, &typ), &maker, &typ);
                if !key.is_empty() && candidate.is_some_and(|p| !p.article_key().is_empty()) {
                    out.outcomes.push(skip("Abweichender Artikelschlüssel für denselben Typ".into()));
                    continue;
                }
                candidate
            }
            Resolution::Ambiguous | Resolution::Conflict => {
                out.outcomes.push(skip("Artikelschlüssel mehrdeutig oder widersprüchlich".into()));
                continue;
            }
        };
        let id = old.map(|p| p.meta.id.clone()).unwrap_or_else(|| product_id(&maker, &typ));
        if !valid_id(&id) {
            out.outcomes.push(skip(format!("aus „{maker} {typ}“ lässt sich keine Kennung bilden")));
            continue;
        }
        if let Some(first) = seen.get(&id) {
            out.outcomes.push(skip(format!("kommt schon in Zeile {first} vor")));
            continue;
        }
        let price_text = cell(r, Field::Price);
        let price = if price_text.is_empty() {
            None
        } else {
            match parse_number(&price_text) {
                Some(p) => Some(p),
                None => {
                    out.outcomes.push(skip(format!("Preis „{price_text}“ nicht lesbar")));
                    continue;
                }
            }
        };
        // technical data: columns chosen for a parameter, or named like one
        let mut data = BTreeMap::new();
        let mut bad = None;
        for (i, h) in table.headers.iter().enumerate() {
            let value = r.get(i).map(|s| s.trim()).unwrap_or("");
            if value.is_empty() {
                continue;
            }
            let Some(p) = ty.and_then(|ty| opt.mapping.param_of(i, h, ty)) else { continue };
            if p.choices.is_empty() {
                data.insert(p.key.clone(), value.to_string());
            } else if let Some(c) = p.choices.iter().find(|c| c.eq_ignore_ascii_case(value)) {
                data.insert(p.key.clone(), c.clone());
            } else {
                bad = Some(format!("{}: „{value}“ ist keine Auswahl ({})", p.label, p.choices.join(" / ")));
                break;
            }
        }
        if let Some(b) = bad {
            out.outcomes.push(skip(b));
            continue;
        }
        let (article_no, supplier, etim, datasheet) = (cell(r, Field::ArticleNo), cell(r, Field::Supplier), cell(r, Field::Etim), cell(r, Field::Datasheet));
        let (name, group, note) = (cell(r, Field::Name), cell(r, Field::Group), cell(r, Field::Note));
        let price_date = if price.is_some() { opt.price_date.clone().unwrap_or_default() } else { String::new() };
        if let Some(old) = old {
            let same_maker = maker.is_empty() || old.maker.trim().is_empty() || old.maker.trim().to_lowercase() == maker.to_lowercase();
            if !same_maker || old.typ.trim().to_lowercase() != typ.to_lowercase() {
                out.outcomes.push(skip(format!("Kennung {id} gehört schon zu „{} {}“", old.maker, old.typ)));
                continue;
            }
        }
        if let Err(first) = keys.record(&key, row) {
            out.outcomes.push(skip(format!("Artikelschlüssel kommt schon in Zeile {first} vor")));
            continue;
        }
        seen.insert(id.clone(), row);
        match old {
            None => {
                let mut meta = Meta::new(&id);
                meta.status = Status::Draft;
                out.outcomes.push(RowOutcome::New {
                    row,
                    product: Product {
                        meta,
                        maker,
                        typ,
                        gtin: key.gtin,
                        order_number: key.order_number,
                        aggregate_type: ty_id,
                        article_no,
                        supplier,
                        price,
                        etim,
                        datasheet,
                        data,
                        name,
                        group,
                        note,
                        price_date,
                        ..Default::default()
                    },
                });
            }
            Some(old) => {
                // empty cells keep what is there
                let mut p = old.clone();
                let mut fields: Vec<String> = Vec::new();
                let mut set = |name: &str, changed: bool| {
                    if changed {
                        fields.push(name.to_string());
                    }
                };
                // a code changes the type; no code keeps it
                if !ty_id.is_empty() && p.aggregate_type != ty_id {
                    set("Aggregattyp", true);
                    p.aggregate_type = ty_id.clone();
                }
                for (label, new, cur) in [
                    ("GTIN", &key.gtin, &mut p.gtin),
                    ("Herstellerbestellnummer", &key.order_number, &mut p.order_number),
                    ("Hersteller", &maker, &mut p.maker),
                    ("Artikelnummer", &article_no, &mut p.article_no),
                    ("Bezeichnung", &name, &mut p.name),
                    ("Artikelgruppe", &group, &mut p.group),
                    ("Lieferant", &supplier, &mut p.supplier),
                    ("ETIM", &etim, &mut p.etim),
                    ("Datenblatt", &datasheet, &mut p.datasheet),
                    ("Bemerkung", &note, &mut p.note),
                ] {
                    if !new.is_empty() && new != cur {
                        *cur = new.clone();
                        set(label, true);
                    }
                }
                if let Some(np) = price {
                    if p.price.map(|o| (o - np).abs() > 1e-9).unwrap_or(true) {
                        p.price = Some(np);
                        set("Preis", true);
                        if !price_date.is_empty() {
                            p.price_date = price_date.clone();
                        }
                    }
                }
                for (k, v) in data {
                    if p.data.get(&k) != Some(&v) {
                        let label = ty.and_then(|ty| ty.params.iter().find(|x| x.key == k)).map(|x| x.label.clone()).unwrap_or_else(|| k.clone());
                        p.data.insert(k, v);
                        set(&label, true);
                    }
                }
                if fields.is_empty() {
                    out.outcomes.push(RowOutcome::Unchanged { row, id });
                } else {
                    out.outcomes.push(RowOutcome::Changed { row, product: p, fields });
                }
            }
        }
    }
    out
}
