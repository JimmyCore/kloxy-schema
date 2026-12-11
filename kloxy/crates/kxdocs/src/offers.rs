//! Offers over the model: what a position counts is a list definition run on the schematic (the same rows the lists
//! show), positions come from the devices with an article, prices from the article master, and a sent offer is
//! compared with the model as it is now.

use crate::articles::price_map;
use crate::lists::data::records_of;
use crate::lists::{data_of, run, ListDef, Record, Sources};
use kxewf::session::Session;
use kxproject::{line_amount, Count, Counted, Id, Money, Offer, OfferPosition, Plant, Price, Project, Quantity};
use serde::Serialize;
use serde_json::json;

/// The list definition whose rows are what `what` counts, for the plant `plant` (code without `=`) and the article
/// `article` where given.
pub fn count_def(what: Counted, plant: Option<&str>, article: &str) -> ListDef {
    let mut filter = Vec::new();
    let (subject, group) = match what {
        Counted::Devices | Counted::Cables => {
            filter.push(json!({ "path": "role", "in": ["main"] }));
            filter.push(json!({ "path": "tag", "set": true }));
            if what == Counted::Cables {
                filter.push(json!({ "path": "class", "in": ["cable"] }));
            } else {
                filter.push(json!({ "path": "class", "not_in": ["terminal", "cable"] }));
            }
            ("device", json!([{ "field": "plant.code" }, { "field": "place.code" }, { "field": "tag" }]))
        }
        Counted::Terminals => ("terminal", json!([])),
        Counted::Sheets => ("sheet", json!([])),
        Counted::DataPoints => ("data_point", json!([])),
    };
    if let Some(code) = plant.filter(|c| !c.is_empty()) {
        if what != Counted::Terminals {
            filter.push(json!({ "path": "plant.code", "in": [code] }));
        }
    }
    if !article.trim().is_empty() && matches!(what, Counted::Devices | Counted::Cables | Counted::Terminals) {
        filter.push(json!({ "path": "article", "in": [article.trim()] }));
    }
    serde_json::from_value(json!({
        "id": "count", "title": "count", "subject": subject, "filter": filter, "group": group,
        "columns": [{ "header": "n", "value": "position" }]
    }))
    .expect("a count definition is valid")
}

/// The code of a plant of the project, without `=`.
fn plant_code(p: &Project, plant: Option<Id<Plant>>) -> Option<String> {
    plant.and_then(|id| p.objects().plants.get(id)).map(|x| x.code.clone())
}

/// How many of what `c` counts the schematic has now.
pub fn count(s: &mut Session, src: Sources, p: &Project, c: &Count) -> Result<f64, String> {
    count_in(&mut Vec::new(), s, src, p, c)
}

/// Like [`count`], reading the records of each subject once into `cache`.
fn count_in(cache: &mut Vec<(String, Vec<Record>)>, s: &mut Session, src: Sources, p: &Project, c: &Count) -> Result<f64, String> {
    let def = count_def(c.what, plant_code(p, c.plant).as_deref(), &c.article);
    let i = match cache.iter().position(|(k, _)| *k == def.subject) {
        Some(i) => i,
        None => {
            cache.push((def.subject.clone(), records_of(s, src, &def)?));
            cache.len() - 1
        }
    };
    Ok(run(&def, &cache[i].1).rows.len() as f64)
}

/// The price of an article in the master, in Rappen.
pub fn price_of(prices: &std::collections::HashMap<String, kxewf::session::cabinet::PriceEntry>, number: &str) -> Option<Money> {
    prices.get(number.trim()).and_then(|e| e.price).map(|chf| Money((chf * 100.0).round() as i64))
}

/// The quantity and price of each position as the model and the article master give them now; a position typed by
/// hand gives its own. Counts run once per distinct count.
pub fn values_now(s: &mut Session, src: Sources, p: &Project, offer: &Offer) -> Result<Vec<(f64, Option<Money>)>, String> {
    let prices = price_map(src.articles);
    let mut counted: Vec<(Count, f64)> = Vec::new();
    let mut cache = Vec::new();
    let mut out = Vec::new();
    for pos in &offer.positions {
        let q = match &pos.quantity {
            Quantity::Manual(q) => *q,
            Quantity::Counted { count: c, .. } => match counted.iter().find(|(x, _)| x == c) {
                Some((_, n)) => *n,
                None => {
                    let n = count_in(&mut cache, s, src, p, c)?;
                    counted.push((c.clone(), n));
                    n
                }
            },
        };
        let pr = match &pos.price {
            Price::Manual(m) => Some(*m),
            Price::Article { number, .. } => price_of(&prices, number),
        };
        out.push((q, pr));
    }
    Ok(out)
}

/// Positions for the devices with an article: one per plant of the project and article, the quantity counted in
/// the model and the price from the article master. Devices of a plant the project does not know are left out and
/// named in the notes.
pub fn from_model(s: &mut Session, src: Sources, p: &Project) -> Result<(Vec<OfferPosition>, Vec<String>), String> {
    let def: ListDef = serde_json::from_value(json!({
        "id": "offer_model", "title": "offer", "subject": "device",
        "filter": [
            { "path": "role", "in": ["main"] }, { "path": "tag", "set": true },
            { "path": "class", "not_in": ["terminal", "cable"] }, { "path": "article", "set": true }
        ],
        "group": [{ "field": "plant.code" }, { "field": "article" }],
        "sort": [{ "value": { "field": "plant.code" }, "natural": true }, { "value": { "field": "article" }, "natural": true }],
        "columns": [
            { "header": "plant", "value": { "field": "plant.code" } },
            { "header": "article", "value": { "field": "article" } },
            { "header": "name", "value": { "first": ["article_data.name", "symbol"] } }
        ]
    }))
    .expect("the offer definition is valid");
    let rows = data_of(s, src, &def)?.rows;
    let mut out = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for r in rows {
        let [code, article, name] = [&r[0], &r[1], &r[2]].map(|x| x.trim().to_string());
        let plant = p.objects().plants.iter().find(|(_, x)| !code.is_empty() && x.code == code.trim_start_matches('=')).map(|(id, _)| id);
        if plant.is_none() && p.objects().plants.iter().next().is_some() {
            if !unknown.contains(&code) {
                unknown.push(code);
            }
            continue;
        }
        let count = Count { what: Counted::Devices, plant, article: article.clone() };
        let quantity = Quantity::Counted { count, frozen: None };
        let text = if name.is_empty() || name == article { article.clone() } else { format!("{name}, {article}") };
        out.push(OfferPosition { number: String::new(), text, unit: "St".into(), quantity, price: Price::Article { number: article, frozen: None }, plant });
    }
    let notes = if unknown.is_empty() {
        Vec::new()
    } else {
        let names: Vec<String> = unknown.iter().map(|c| if c.is_empty() { "(ohne Anlage)".to_string() } else { format!("={c}") }).collect();
        vec![format!("Geräte von Anlagen, die das Projekt nicht kennt, sind nicht offeriert: {}.", names.join(", "))]
    };
    Ok((out, notes))
}

/// A position of a sent offer against the model now.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PositionDiff {
    /// index of the position in the offer
    pub index: usize,
    pub stated_quantity: f64,
    pub quantity_now: f64,
    pub stated_price: Money,
    /// `None`: the article master has no price any more
    pub price_now: Option<Money>,
    /// amount now less amount stated
    pub delta: Money,
}

/// The positions whose quantity or price differs from what the offer states, with the difference in amount: the basis
/// of a change order. A position typed by hand never differs.
pub fn compare(offer: &Offer, now: &[(f64, Option<Money>)]) -> Vec<PositionDiff> {
    offer
        .positions
        .iter()
        .zip(now)
        .enumerate()
        .filter_map(|(index, (pos, (q, pr)))| {
            let (sq, sp) = (pos.quantity.stated()?, pos.price.stated()?);
            let price_now = *pr;
            let delta = Money(line_amount(*q, price_now.unwrap_or(sp)).0 - line_amount(sq, sp).0);
            (sq != *q || price_now != Some(sp)).then_some(PositionDiff { index, stated_quantity: sq, quantity_now: *q, stated_price: sp, price_now, delta })
        })
        .collect()
}
