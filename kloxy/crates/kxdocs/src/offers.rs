//! Offers over the model: what a position counts is a list definition run on the schematic (the same rows the lists
//! show) and the project articles and data points of the project file, positions come from the devices and project
//! articles with an article, prices from the article master, and a sent offer is compared with the model as it is now.

use crate::articles::{articles_data, project_prices};
use crate::lists::engine::natural_cmp;
use crate::lists::Sources;
use kxmodel::articles::part_data;
use kxmodel::{Class, Devices, PlacementInfo, Role};
use kxproject::{line_amount, Count, Counted, Id, Money, Offer, OfferPosition, Plant, Price, Project, ProjectArticle, Quantity, Schematic};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

/// What the counts of an offer run over: the devices of every schematic of the project, the open one included, each
/// with its schematic in the project (`None`: not listed in one).
pub struct Schematics {
    pub devices: Vec<SchematicDevices>,
}

/// The devices of one schematic and its id in the project (`None`: not listed in one).
pub type SchematicDevices = (Option<Id<Schematic>>, Arc<Devices>);

fn code_of(plant: &str) -> &str {
    plant.trim().trim_start_matches('=')
}

/// The plant a device names with its code in a schematic: the project's plant when it knows the code there, else the
/// code. With codes unique per schematic the same code in two schematics is two plants.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
enum PlantKey {
    /// no plant: the whole project
    Project,
    Known(Id<Plant>),
    Code(String),
}

impl PlantKey {
    fn of(p: &Project, schematic: Option<Id<Schematic>>, code: &str) -> PlantKey {
        match p.plant_of(code, schematic) {
            Some(id) => PlantKey::Known(id),
            None => PlantKey::Code(code_of(code).to_string()),
        }
    }

    fn is(&self, plant: Option<Id<Plant>>) -> bool {
        plant.is_none_or(|id| *self == PlantKey::Known(id))
    }
}

/// The unit an article is offered in: that of its project articles when they are not counted in pieces (cable in `m`),
/// else pieces.
fn unit_of(p: &Project, article: &str) -> Option<String> {
    p.objects().articles.iter().map(|(_, a)| a).find(|a| a.article.trim() == article && !kxproject::in_pieces(&a.unit)).map(|a| a.unit_shown().to_string())
}

/// The project articles of `article` and `plant` (all when none).
fn project_articles<'p>(p: &'p Project, plant: Option<Id<Plant>>, article: &'p str) -> impl Iterator<Item = &'p ProjectArticle> + 'p {
    p.objects().articles.iter().map(|(_, a)| a).filter(move |a| a.article.trim() == article && plant.is_none_or(|id| a.plant == Some(id)))
}

/// The placements `what` counts in one schematic with the key that tells a device from the same device in another
/// schematic: one per device (main symbol with a tag) for devices, one per terminal for terminals. Cables are counted
/// from the register ([`cable_keys`]), drawn or not.
fn hits<'d>(p: &Project, schematic: Option<Id<Schematic>>, d: &'d Devices, what: Counted, plant: Option<Id<Plant>>, article: &str) -> Vec<(&'d PlacementInfo, (PlantKey, String, String))> {
    let article = article.trim();
    d.placements()
        .iter()
        .filter_map(|pl| {
            let dev = d.device_of(pl.id);
            let class = dev.map(|x| x.class).unwrap_or(pl.class);
            let wanted = match what {
                Counted::Devices => pl.role == Role::Main && !matches!(class, Class::Terminal | Class::Cable) && dev.is_some_and(|x| !x.tag.trim().is_empty()),
                Counted::Terminals => class == Class::Terminal && matches!(pl.role, Role::Main | Role::Part),
                Counted::Cables | Counted::Sheets | Counted::DataPoints => false,
            };
            if !wanted || !(article.is_empty() || pl.article.trim() == article) {
                return None;
            }
            let own_plant = PlantKey::of(p, schematic, dev.map(|x| x.plant.as_str()).unwrap_or_default());
            own_plant.is(plant).then(|| (pl, (own_plant, dev.map(|x| x.place.trim().to_string()).unwrap_or_default(), dev.map(|x| x.tag.trim().to_string()).unwrap_or_default())))
        })
        .collect()
}

/// Plant, place and tag of every cable with a tag in one schematic, drawn or not, of `plant` and `article` when given.
/// The article is the cable's own, else that of its cable symbol.
fn cable_keys(p: &Project, schematic: Option<Id<Schematic>>, d: &Devices, plant: Option<Id<Plant>>, article: &str) -> Vec<(PlantKey, String, String)> {
    let article = article.trim();
    let article_of = |c: &kxmodel::Cable| match c.attrs.article.as_ref().map(|a| a.value.trim().to_string()).filter(|a| !a.is_empty()) {
        Some(a) => a,
        None => d.placements_of_cable(c.id).find(|p| p.role == Role::Main).map(|p| p.article.trim().to_string()).unwrap_or_default(),
    };
    d.cables()
        .iter()
        .filter(|c| !c.tag.trim().is_empty() && (article.is_empty() || article_of(c) == article))
        .map(|c| (PlantKey::of(p, schematic, &c.plant), c.place.trim().to_string(), c.tag.trim().to_string()))
        .filter(|k| k.0.is(plant))
        .collect()
}

/// How many of what `c` counts the schematics and the project file have now. Devices of an article add its project
/// articles; an article offered in another unit than pieces (cable in `m`) counts only its project articles.
pub fn count(over: &Schematics, p: &Project, c: &Count) -> Result<f64, String> {
    let plant = c.plant;
    match c.what {
        Counted::Devices | Counted::Cables => {
            let article = c.article.trim();
            let listed: f64 = if article.is_empty() { 0.0 } else { project_articles(p, plant, article).map(|a| a.quantity).sum() };
            if !article.is_empty() && c.what == Counted::Devices && unit_of(p, article).is_some() {
                return Ok(listed);
            }
            // a device or cable in several schematics counts once
            let mut seen: HashSet<(PlantKey, String, String)> = HashSet::new();
            for (schematic, d) in &over.devices {
                match c.what {
                    Counted::Cables => seen.extend(cable_keys(p, *schematic, d, plant, article)),
                    _ => seen.extend(hits(p, *schematic, d, c.what, plant, article).into_iter().map(|(_, key)| key)),
                }
            }
            Ok(seen.len() as f64 + if c.what == Counted::Devices { listed } else { 0.0 })
        }
        Counted::Terminals => Ok(over.devices.iter().map(|(schematic, d)| hits(p, *schematic, d, c.what, plant, &c.article).len()).sum::<usize>() as f64),
        Counted::DataPoints => Ok(p.objects().data_points.iter().filter(|(_, x)| plant.is_none_or(|id| x.plant == id)).count() as f64),
        Counted::Sheets => Err("Blätter zählt dieses Schema nicht; es gelten nur die festgehaltenen Werte.".into()),
    }
}

/// The price of an article in the master, in Rappen.
pub fn price_of(prices: &std::collections::HashMap<String, kxmodel::articles::PriceEntry>, number: &str) -> Option<Money> {
    prices.get(number.trim()).and_then(|e| e.price).map(|chf| Money((chf * 100.0).round() as i64))
}

/// The quantity and price of each position as the model and the article master give them now; a position typed by
/// hand gives its own. Counts run once per distinct count.
pub fn values_now(over: &Schematics, src: Sources, p: &Project, offer: &Offer) -> Result<Vec<(f64, Option<Money>)>, String> {
    let prices = project_prices(src.articles, p);
    let mut counted: Vec<(Count, f64)> = Vec::new();
    let mut out = Vec::new();
    for pos in &offer.positions {
        let q = match &pos.quantity {
            Quantity::Manual(q) => *q,
            Quantity::Counted { count: c, .. } => match counted.iter().find(|(x, _)| x == c) {
                Some((_, n)) => *n,
                None => {
                    let n = count(over, p, c)?;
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

/// Positions for the devices and project articles with an article: one per plant of the project and article, the
/// quantity counted in the schematics and the project file, in the unit of the article, and the price from the article
/// master. Devices of a plant the project does not know are left out and named in the notes, as are devices of an
/// article the project offers in another unit than pieces.
pub fn from_model(over: &Schematics, src: Sources, p: &Project) -> Result<(Vec<OfferPosition>, Vec<String>), String> {
    // per plant and article: what the article is called
    let mut seen: HashSet<(PlantKey, String, String)> = HashSet::new();
    let mut groups: BTreeMap<(PlantKey, String), String> = BTreeMap::new();
    let mut metered: Vec<String> = Vec::new();
    for (schematic, d) in &over.devices {
        for (placement, key) in hits(p, *schematic, d, Counted::Devices, None, "") {
            let article = placement.article.trim();
            if article.is_empty() || !seen.insert(key.clone()) {
                continue;
            }
            if unit_of(p, article).is_some() {
                if !metered.iter().any(|a| a == article) {
                    metered.push(article.to_string());
                }
                continue;
            }
            groups.entry((key.0.clone(), article.to_string())).or_insert_with(|| placement.name.trim().to_string());
        }
    }
    // an article listed without a plant is one position over the whole project, so nothing counts twice
    for (_, a) in p.objects().articles.iter().filter(|(_, a)| !a.article.trim().is_empty()) {
        let article = a.article.trim().to_string();
        match a.plant {
            None => {
                let name = groups.iter().find(|(k, _)| k.1 == article).map(|(_, n)| n.clone()).unwrap_or_else(|| a.text.trim().to_string());
                groups.retain(|k, _| k.1 != article);
                groups.insert((PlantKey::Project, article), name);
            }
            Some(plant) if !groups.contains_key(&(PlantKey::Project, article.clone())) => {
                groups.entry((PlantKey::Known(plant), article)).or_insert_with(|| a.text.trim().to_string());
            }
            Some(_) => {}
        }
    }
    let arts = articles_data(src.articles);
    let by_typ: HashMap<&str, &kxmodel::articles::Article> = arts.iter().map(|a| (a.typ.trim(), a)).collect();
    let prices = project_prices(src.articles, p);
    let code = |k: &PlantKey| match k {
        PlantKey::Known(id) => p.objects().plants.get(*id).map(|x| x.code.clone()).unwrap_or_default(),
        PlantKey::Code(c) => c.clone(),
        PlantKey::Project => String::new(),
    };
    let mut ordered: Vec<_> = groups.into_iter().collect();
    ordered.sort_by(|a, b| natural_cmp(&code(&a.0 .0), &code(&b.0 .0)).then_with(|| natural_cmp(&a.0 .1, &b.0 .1)));
    let mut out = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let knows_plants = p.objects().plants.iter().next().is_some();
    for ((key, article), symbol) in ordered {
        let plant = match key {
            PlantKey::Known(id) => Some(id),
            PlantKey::Code(c) if knows_plants => {
                if !unknown.contains(&c) {
                    unknown.push(c);
                }
                continue;
            }
            PlantKey::Code(_) | PlantKey::Project => None,
        };
        let name = part_data(&article, &symbol, by_typ.get(article.as_str()).copied(), prices.get(&article)).name;
        let unit = unit_of(p, &article).unwrap_or_else(|| kxproject::PIECES.into());
        let count = Count { what: Counted::Devices, plant, article: article.clone() };
        let quantity = Quantity::Counted { count, frozen: None };
        let text = if name.is_empty() || name == article { article.clone() } else { format!("{name}, {article}") };
        out.push(OfferPosition { number: String::new(), text, unit, quantity, price: Price::Article { number: article, frozen: None }, plant });
    }
    let mut notes = Vec::new();
    if !unknown.is_empty() {
        let names: Vec<String> = unknown.iter().map(|c| if c.is_empty() { "(ohne Anlage)".to_string() } else { format!("={c}") }).collect();
        notes.push(format!("Geräte von Anlagen, die das Projekt nicht kennt, sind nicht offeriert: {}.", names.join(", ")));
    }
    if !metered.is_empty() {
        notes.push(format!("Gezeichnete Geräte mit Artikeln, die das Projekt nicht in Stück führt, sind nicht gezählt: {}.", metered.join(", ")));
    }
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
