//! Offers over the model: what a position counts is a list definition run on the schematic (the same rows the lists
//! show), positions come from the devices with an article, prices from the article master, and a sent offer is
//! compared with the model as it is now.

use crate::articles::{articles_data, price_map};
use crate::lists::data::records_of;
use crate::lists::engine::natural_cmp;
use crate::lists::{run, ListDef, Record, Sources};
use kxewf::session::cabinet::part_data;
use kxewf::session::Session;
use kxmodel::{Class, Devices, PlacementInfo, Role};
use kxproject::{line_amount, Count, Counted, Id, Money, Offer, OfferPosition, Plant, Price, Project, Quantity};
use serde::Serialize;
use serde_json::json;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// What the counts of an offer run over: the devices of every schematic of the project, the open one included, and
/// the open EWF schematic for what only its lists know (sheets, data points).
pub struct Schematics<'a> {
    pub devices: Vec<Arc<Devices>>,
    pub session: Option<&'a mut Session>,
}

/// The list definition whose rows are what `what` counts in an EWF schematic, for sheets and data points.
fn count_def(what: Counted) -> ListDef {
    let subject = if what == Counted::Sheets { "sheet" } else { "data_point" };
    serde_json::from_value(json!({
        "id": "count", "title": "count", "subject": subject, "filter": [], "group": [],
        "columns": [{ "header": "n", "value": "position" }]
    }))
    .expect("a count definition is valid")
}

/// The code of a plant of the project, without `=`.
fn plant_code(p: &Project, plant: Option<Id<Plant>>) -> Option<String> {
    plant.and_then(|id| p.objects().plants.get(id)).map(|x| x.code.clone())
}

fn code_of(plant: &str) -> &str {
    plant.trim().trim_start_matches('=')
}

/// The placements `what` counts in one schematic with the key that tells a device from the same device in another
/// schematic: one per device (main symbol with a tag) for devices, one per terminal for terminals. Cables are counted
/// from the register ([`cable_keys`]), drawn or not.
fn hits<'d>(d: &'d Devices, what: Counted, plant: Option<&str>, article: &str) -> Vec<(&'d PlacementInfo, (String, String, String))> {
    let article = article.trim();
    let plant = plant.map(code_of).filter(|c| !c.is_empty());
    d.placements()
        .iter()
        .filter_map(|p| {
            let dev = d.device_of(p.id);
            let class = dev.map(|x| x.class).unwrap_or(p.class);
            let wanted = match what {
                Counted::Devices => p.role == Role::Main && !matches!(class, Class::Terminal | Class::Cable) && dev.is_some_and(|x| !x.tag.trim().is_empty()),
                Counted::Terminals => class == Class::Terminal && matches!(p.role, Role::Main | Role::Part),
                Counted::Cables | Counted::Sheets | Counted::DataPoints => false,
            };
            let own_plant = dev.map(|x| code_of(&x.plant).to_string()).unwrap_or_default();
            let ok = wanted && plant.is_none_or(|c| c == own_plant) && (article.is_empty() || p.article.trim() == article);
            ok.then(|| (p, (own_plant, dev.map(|x| x.place.trim().to_string()).unwrap_or_default(), dev.map(|x| x.tag.trim().to_string()).unwrap_or_default())))
        })
        .collect()
}

/// Plant, place and tag of every cable with a tag in one schematic, drawn or not, of `plant` and `article` when given.
/// The article is the cable's own, else that of its cable symbol.
fn cable_keys(d: &Devices, plant: Option<&str>, article: &str) -> Vec<(String, String, String)> {
    let (article, plant) = (article.trim(), plant.map(code_of).filter(|c| !c.is_empty()));
    let article_of = |c: &kxmodel::Cable| match c.attrs.article.as_ref().map(|a| a.value.trim().to_string()).filter(|a| !a.is_empty()) {
        Some(a) => a,
        None => d.placements_of_cable(c.id).find(|p| p.role == Role::Main).map(|p| p.article.trim().to_string()).unwrap_or_default(),
    };
    d.cables()
        .iter()
        .filter(|c| !c.tag.trim().is_empty() && plant.is_none_or(|p| p == code_of(&c.plant)) && (article.is_empty() || article_of(c) == article))
        .map(|c| (code_of(&c.plant).to_string(), c.place.trim().to_string(), c.tag.trim().to_string()))
        .collect()
}

/// How many of what `c` counts the schematics have now.
pub fn count(over: &mut Schematics, src: Sources, p: &Project, c: &Count) -> Result<f64, String> {
    count_in(&mut Vec::new(), over, src, p, c)
}

/// Like [`count`], reading the records of each subject once into `cache`.
fn count_in(cache: &mut Vec<(String, Vec<Record>)>, over: &mut Schematics, src: Sources, p: &Project, c: &Count) -> Result<f64, String> {
    let plant = plant_code(p, c.plant);
    match c.what {
        Counted::Devices | Counted::Cables => {
            // a device or cable in several schematics counts once
            let mut seen: HashSet<(String, String, String)> = HashSet::new();
            for d in &over.devices {
                match c.what {
                    Counted::Cables => seen.extend(cable_keys(d, plant.as_deref(), &c.article)),
                    _ => seen.extend(hits(d, c.what, plant.as_deref(), &c.article).into_iter().map(|(_, key)| key)),
                }
            }
            Ok(seen.len() as f64)
        }
        Counted::Terminals => Ok(over.devices.iter().map(|d| hits(d, c.what, plant.as_deref(), &c.article).len()).sum::<usize>() as f64),
        Counted::Sheets | Counted::DataPoints => {
            let Some(s) = over.session.as_deref_mut() else {
                return Err("Blätter und Datenpunkte zählt das offene EWF-Schema; in diesem Schema gelten nur die festgehaltenen Werte.".into());
            };
            let def = count_def(c.what);
            let i = match cache.iter().position(|(k, _)| *k == def.subject) {
                Some(i) => i,
                None => {
                    cache.push((def.subject.clone(), records_of(s, src, &def)?));
                    cache.len() - 1
                }
            };
            Ok(run(&def, &cache[i].1).rows.len() as f64)
        }
    }
}

/// The price of an article in the master, in Rappen.
pub fn price_of(prices: &std::collections::HashMap<String, kxewf::session::cabinet::PriceEntry>, number: &str) -> Option<Money> {
    prices.get(number.trim()).and_then(|e| e.price).map(|chf| Money((chf * 100.0).round() as i64))
}

/// The quantity and price of each position as the model and the article master give them now; a position typed by
/// hand gives its own. Counts run once per distinct count.
pub fn values_now(over: &mut Schematics, src: Sources, p: &Project, offer: &Offer) -> Result<Vec<(f64, Option<Money>)>, String> {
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
                    let n = count_in(&mut cache, over, src, p, c)?;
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
/// the schematics and the price from the article master. Devices of a plant the project does not know are left out
/// and named in the notes.
pub fn from_model(over: &Schematics, src: Sources, p: &Project) -> Result<(Vec<OfferPosition>, Vec<String>), String> {
    // per plant and article: how many devices, and what the article is called
    let mut seen: HashSet<(String, String, String)> = HashSet::new();
    let mut groups: BTreeMap<(String, String), (usize, String)> = BTreeMap::new();
    for d in &over.devices {
        for (placement, key) in hits(d, Counted::Devices, None, "") {
            let article = placement.article.trim();
            if article.is_empty() || !seen.insert(key.clone()) {
                continue;
            }
            let entry = groups.entry((key.0.clone(), article.to_string())).or_insert((0, placement.name.trim().to_string()));
            entry.0 += 1;
        }
    }
    let arts = articles_data(src.articles);
    let by_typ: HashMap<&str, &kxewf::library::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let prices = price_map(src.articles);
    let mut ordered: Vec<_> = groups.into_iter().collect();
    ordered.sort_by(|a, b| natural_cmp(&a.0 .0, &b.0 .0).then_with(|| natural_cmp(&a.0 .1, &b.0 .1)));
    let mut out = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    for ((code, article), (_, symbol)) in ordered {
        let plant = p.objects().plants.iter().find(|(_, x)| !code.is_empty() && x.code == code).map(|(id, _)| id);
        if plant.is_none() && p.objects().plants.iter().next().is_some() {
            if !unknown.contains(&code) {
                unknown.push(code);
            }
            continue;
        }
        let name = part_data(&article, &symbol, by_typ.get(article.as_str()).copied(), prices.get(&article)).name;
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
