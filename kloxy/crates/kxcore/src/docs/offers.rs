//! Offers of the open project for the window «Offerten»: quantities counted in the schematic and prices from the
//! article master while the offer is a draft, frozen when it is sent, and a sent offer compared with the schematic as
//! it is now. Each change is one undo step with the project file.

use crate::commands::CommandOut;
use crate::docs::articles::default_paths;
use crate::out::out;
use crate::workspace::Workspace;
use kxdocs::lists::Sources;
use kxdocs::offers::{self as of, PositionDiff};
use kxproject::{parse_value, Count, Counted, Edit, Id, Linked, Money, Object, ObjectId, Offer, OfferPosition, OfferStatus, Party, Plant, Price, Project, Quantity, Rate, Totals, ValueType};
use serde::{Deserialize, Serialize};

/// An offer in the list of the window.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct OfferRow {
    pub id: ObjectId,
    /// `2026-014 V2`
    pub name: String,
    pub customer: String,
    pub status: OfferStatus,
    pub status_label: &'static str,
    pub date: String,
}

/// The offers of the open project and what a position can refer to.
#[derive(Serialize, Clone, Debug, Default)]
pub struct OffersOut {
    pub has_project: bool,
    pub offers: Vec<OfferRow>,
    /// the parties of the project: id and `role: company`
    pub parties: Vec<(ObjectId, String)>,
    /// the plants of the project: id and `=code name`
    pub plants: Vec<(ObjectId, String)>,
    /// what a quantity can count: code and German name
    pub counted: Vec<(Counted, &'static str)>,
    pub orders: Vec<crate::docs::orders::OrderRow>,
    /// what an order's status can be: code and German name
    pub order_statuses: Vec<(kxproject::OrderStatus, &'static str)>,
}

/// A position as the window shows and edits it.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PositionIn {
    pub number: String,
    pub text: String,
    pub unit: String,
    pub plant: Option<ObjectId>,
    /// counted in the model; else `quantity` is typed
    pub counted: bool,
    pub quantity: f64,
    pub what: Counted,
    pub count_plant: Option<ObjectId>,
    pub count_article: String,
    /// from the article master; else `price` is typed
    pub from_article: bool,
    /// Rappen
    pub price: i64,
    pub article: String,
}

/// A position with its values now and as stated.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PositionView {
    #[serde(flatten)]
    pub input: PositionIn,
    /// the quantity the offer uses: stated, else the model's now
    pub quantity_used: f64,
    /// the unit price the offer uses: stated, else the master's now; `None` when the master has none
    pub price_used: Option<Money>,
    pub amount: Money,
    /// the quantity or price still follows the model or the master
    pub follows: bool,
}

/// One offer for the window.
#[derive(Serialize, Clone, Debug)]
pub struct OfferView {
    pub id: ObjectId,
    pub number: String,
    pub version: u32,
    /// `31.12.2026`, empty when none
    pub date: String,
    pub valid_until: String,
    pub customer: ObjectId,
    /// hundredths of a percent
    pub discount: u32,
    pub vat: u32,
    pub status: OfferStatus,
    pub status_label: &'static str,
    /// only a draft can change
    pub editable: bool,
    pub positions: Vec<PositionView>,
    pub totals: Totals,
    /// a sent or accepted offer against the schematic now
    pub diffs: Vec<PositionDiff>,
    /// what the difference amounts to, with VAT
    pub diff_total: Money,
    /// why values could not be read (a kloxy schematic, no project file)
    pub notes: Vec<String>,
    /// the order that came from this offer
    pub order: Option<ObjectId>,
}

/// The head of an offer as the window edits it.
#[derive(Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct OfferIn {
    pub number: String,
    pub date: String,
    pub valid_until: String,
    pub customer: Option<ObjectId>,
    pub discount: u32,
    pub vat: u32,
    pub positions: Vec<PositionIn>,
}

fn offer_id(id: ObjectId) -> Result<Id<Offer>, String> {
    match id {
        ObjectId::Offer(o) => Ok(o),
        _ => Err("Das ist keine Offerte.".into()),
    }
}

fn party_id(id: Option<ObjectId>) -> Result<Id<Party>, String> {
    match id {
        Some(ObjectId::Party(x)) => Ok(x),
        _ => Err("Die Offerte braucht einen Kunden unter den Beteiligten des Projekts.".into()),
    }
}

fn plant_id(id: Option<ObjectId>) -> Result<Option<Id<Plant>>, String> {
    match id {
        None => Ok(None),
        Some(ObjectId::Plant(x)) => Ok(Some(x)),
        Some(_) => Err("Das ist keine Anlage.".into()),
    }
}

fn date_text(d: Option<kxproject::Date>) -> String {
    d.map(|d| d.to_string()).unwrap_or_default()
}

pub(crate) fn date_in(text: &str, p: &Project) -> Result<Option<kxproject::Date>, String> {
    match parse_value(&ValueType::Date, text, p)? {
        Some(kxproject::Value::Date(d)) => Ok(Some(d)),
        _ => Ok(None),
    }
}

fn position_in(x: &OfferPosition) -> PositionIn {
    let (counted, quantity, what, count_plant, count_article) = match &x.quantity {
        Quantity::Manual(q) => (false, *q, Counted::default(), None, String::new()),
        Quantity::Counted { count, frozen } => (true, frozen.unwrap_or(0.0), count.what, count.plant.map(ObjectId::from), count.article.clone()),
    };
    let (from_article, price, article) = match &x.price {
        Price::Manual(m) => (false, m.0, String::new()),
        Price::Article { number, frozen } => (true, frozen.map(|m| m.0).unwrap_or(0), number.clone()),
    };
    PositionIn {
        number: x.number.clone(),
        text: x.text.clone(),
        unit: x.unit.clone(),
        plant: x.plant.map(ObjectId::from),
        counted,
        quantity,
        what,
        count_plant,
        count_article,
        from_article,
        price,
        article,
    }
}

/// The position a draft holds for `x`; what was frozen stays frozen only on a sent offer, so a draft follows again.
fn position_out(x: &PositionIn) -> Result<OfferPosition, String> {
    let quantity = if x.counted {
        Quantity::Counted { count: Count { what: x.what, plant: plant_id(x.count_plant)?, article: x.count_article.trim().to_string() }, frozen: None }
    } else {
        Quantity::Manual(x.quantity)
    };
    let price = if x.from_article { Price::Article { number: x.article.trim().to_string(), frozen: None } } else { Price::Manual(Money(x.price)) };
    Ok(OfferPosition { number: x.number.trim().to_string(), text: x.text.trim().to_string(), unit: x.unit.trim().to_string(), quantity, price, plant: plant_id(x.plant)? })
}

/// `Rolle: Firma` of a party.
fn party_label(p: &Project, id: Id<Party>) -> String {
    let o = p.objects();
    o.parties.get(id).map(|x| format!("{}: {}", x.role.label(), o.companies.get(x.company).map(|c| c.name.as_str()).unwrap_or_default())).unwrap_or_default()
}

/// The next free offer number in the year of `today` (`2026-003`).
fn next_number(p: &Project, today: &str) -> String {
    let year = today.get(..4).unwrap_or("0000");
    let n = p.objects().offers.iter().filter_map(|(_, o)| o.number.strip_prefix(&format!("{year}-")).and_then(|n| n.parse::<u32>().ok())).max().unwrap_or(0);
    format!("{year}-{:03}", n + 1)
}

impl Workspace {
    /// The offers of the open project, newest number and version first.
    pub fn offers(&self) -> OffersOut {
        let Some(p) = self.doc.project.as_ref().map(|l| &l.project) else { return OffersOut::default() };
        let o = p.objects();
        let mut offers: Vec<OfferRow> = o
            .offers
            .iter()
            .map(|(id, x)| OfferRow { id: id.into(), name: x.name(), customer: party_label(p, x.customer), status: x.status, status_label: x.status.label(), date: date_text(x.date) })
            .collect();
        offers.sort_by(|a, b| b.name.cmp(&a.name));
        let parties = o.parties.iter().map(|(id, _)| (ObjectId::from(id), party_label(p, id))).collect();
        let plants = o.plants.iter().map(|(id, x)| (ObjectId::from(id), x.name())).collect();
        let orders = crate::docs::orders::order_rows(p);
        let order_statuses = kxproject::OrderStatus::ALL.iter().map(|s| (*s, s.label())).collect();
        OffersOut { has_project: true, offers, parties, plants, counted: Counted::ALL.iter().map(|c| (*c, c.label())).collect(), orders, order_statuses }
    }

    /// The model's quantity and the master's price of each position now; empty with a note where the schematic
    /// cannot be counted.
    fn offer_values(&mut self, offer: &Offer) -> (Vec<(f64, Option<Money>)>, Vec<String>) {
        let paths = default_paths();
        let stated = |offer: &Offer| offer.positions.iter().map(|x| (x.quantity.stated().unwrap_or(0.0), x.price.stated())).collect();
        if self.doc.project.is_none() {
            return (stated(offer), vec!["Das Schema gehört zu keinem Projekt: es gelten nur die festgehaltenen Werte.".into()]);
        }
        let (devices, mut notes) = self.doc.project_devices();
        let d = &mut self.doc;
        let Some(link) = d.project.as_ref() else { return (stated(offer), notes) };
        let src = Sources { plant: d.kp.as_ref(), articles: &paths, project: Some(&link.project), channels: None, schematic: None };
        let mut over = of::Schematics { devices, session: d.session.as_mut() };
        match of::values_now(&mut over, src, &link.project, offer) {
            Ok(v) => (v, notes),
            Err(e) => {
                notes.push(e);
                (stated(offer), notes)
            }
        }
    }

    /// One offer with its values, sums and, once sent, its differences to the schematic now.
    pub fn offer(&mut self, id: ObjectId) -> Result<OfferView, String> {
        let oid = offer_id(id)?;
        let offer = self.doc.project.as_ref().and_then(|l| l.project.objects().offers.get(oid).cloned()).ok_or("Diese Offerte gibt es nicht mehr.")?;
        let (now, notes) = self.offer_values(&offer);
        let used: Vec<(f64, Option<Money>)> = offer.positions.iter().zip(&now).map(|(x, (q, pr))| (x.quantity.stated().unwrap_or(*q), x.price.stated().or(*pr))).collect();
        let positions = offer
            .positions
            .iter()
            .zip(&used)
            .map(|(x, (q, pr))| PositionView {
                input: position_in(x),
                quantity_used: *q,
                price_used: *pr,
                amount: kxproject::line_amount(*q, pr.unwrap_or_default()),
                follows: x.quantity.stated().is_none() || x.price.stated().is_none(),
            })
            .collect();
        let totals = offer.totals(&used.iter().map(|(q, pr)| (*q, pr.unwrap_or_default())).collect::<Vec<_>>());
        let sent = offer.status != OfferStatus::Draft;
        let diffs = if sent { of::compare(&offer, &now) } else { Vec::new() };
        let diff_total = offer.totals_of(Money(diffs.iter().map(|d| d.delta.0).sum())).gross;
        Ok(OfferView {
            id,
            number: offer.number.clone(),
            version: offer.version,
            date: date_text(offer.date),
            valid_until: date_text(offer.valid_until),
            customer: offer.customer.into(),
            discount: offer.discount.0,
            vat: offer.vat.0,
            status: offer.status,
            status_label: offer.status.label(),
            editable: !sent,
            positions,
            totals,
            diffs,
            diff_total,
            notes,
            order: self.doc.project.as_ref().and_then(|l| crate::docs::orders::order_of_offer(&l.project, oid)).map(ObjectId::from),
        })
    }

    /// A new draft offer to `customer`, numbered after the last of the year, with the VAT of the last offer (else
    /// 8.1 %). One undo step.
    pub fn offer_new(&mut self, customer: ObjectId) -> CommandOut {
        let today = kxmodel::form::today();
        self.project_change(|p| {
            let customer = party_id(Some(customer))?;
            let vat = p.objects().offers.iter().last().map(|(_, o)| o.vat).unwrap_or(Rate(810));
            let o = Offer { number: next_number(p, &today), version: 1, date: date_in(&today, p)?, customer, vat, ..Offer::default() };
            let name = o.name();
            let d = p.apply(&Edit::Add(Object::Offer(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Offerte {name} angelegt.")))
        })
    }

    /// Changes the head and the positions of a draft. One undo step.
    pub fn offer_set(&mut self, id: ObjectId, x: OfferIn) -> CommandOut {
        self.project_change(|p| {
            let oid = offer_id(id)?;
            let mut o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            if o.status != OfferStatus::Draft {
                return Err(format!("Offerte {} ist {} und eingefroren; für Änderungen eine neue Version anlegen.", o.name(), o.status.label().to_lowercase()));
            }
            o.number = x.number.trim().to_string();
            o.date = date_in(&x.date, p)?;
            o.valid_until = date_in(&x.valid_until, p)?;
            o.customer = party_id(x.customer)?;
            o.discount = Rate(x.discount);
            o.vat = Rate(x.vat);
            o.positions = x.positions.iter().map(position_out).collect::<Result<_, _>>()?;
            let name = o.name();
            let d = p.apply(&Edit::Set(id, Object::Offer(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Offerte {name} gespeichert.")))
        })
    }

    /// Adds to a draft a position per plant and article of the schematic that it does not have yet. One undo step.
    pub fn offer_from_model(&mut self, id: ObjectId) -> CommandOut {
        let oid = match offer_id(id) {
            Ok(o) => o,
            Err(e) => return out(self, false, e, vec![]),
        };
        let paths = default_paths();
        let (devices, side_notes) = self.doc.project_devices();
        let read = {
            let d = &mut self.doc;
            match d.project.as_ref() {
                Some(link) => {
                    of::from_model(&of::Schematics { devices, session: None }, Sources { plant: d.kp.as_ref(), articles: &paths, project: Some(&link.project), channels: None, schematic: None }, &link.project)
                }
                None => Err("Positionen aus dem Modell gibt es nur in einem Projekt.".into()),
            }
        };
        let (new, mut notes) = match read {
            Ok(x) => x,
            Err(e) => return out(self, false, e, vec![]),
        };
        notes.extend(side_notes);
        self.project_change(|p| {
            let mut o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            if o.status != OfferStatus::Draft {
                return Err(format!("Offerte {} ist eingefroren; für Änderungen eine neue Version anlegen.", o.name()));
            }
            let has = |x: &OfferPosition| {
                o.positions.iter().any(|y| y.plant == x.plant && matches!((&y.quantity, &x.quantity), (Quantity::Counted { count: a, .. }, Quantity::Counted { count: b, .. }) if a == b))
            };
            let add: Vec<OfferPosition> = new.into_iter().filter(|x| !has(x)).collect();
            let n = add.len();
            o.positions.extend(add);
            let mut message = format!("{n} Positionen aus dem Modell ergänzt.");
            for note in &notes {
                message.push(' ');
                message.push_str(note);
            }
            if n == 0 {
                return Ok((Vec::new(), message));
            }
            let d = p.apply(&Edit::Set(id, Object::Offer(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], message))
        })
    }

    /// Sends a draft: every quantity and price that follows the model or the master is frozen. One undo step.
    pub fn offer_send(&mut self, id: ObjectId) -> CommandOut {
        let oid = match offer_id(id) {
            Ok(o) => o,
            Err(e) => return out(self, false, e, vec![]),
        };
        let Some(offer) = self.doc.project.as_ref().and_then(|l| l.project.objects().offers.get(oid).cloned()) else { return out(self, false, "Diese Offerte gibt es nicht mehr.", vec![]) };
        let (now, notes) = self.offer_values(&offer);
        if let Some(n) = notes.first() {
            return out(self, false, n.clone(), vec![]);
        }
        let today = kxmodel::form::today();
        self.project_change(|p| {
            let mut o = offer;
            if o.status != OfferStatus::Draft {
                return Err(format!("Offerte {} ist schon {}.", o.name(), o.status.label().to_lowercase()));
            }
            if o.positions.is_empty() {
                return Err("Eine Offerte ohne Positionen kann nicht versandt werden.".into());
            }
            o.freeze(&now)?;
            o.status = OfferStatus::Sent;
            if o.date.is_none() {
                o.date = date_in(&today, p)?;
            }
            let name = o.name();
            let d = p.apply(&Edit::Set(id, Object::Offer(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Offerte {name} versandt: Mengen und Preise sind festgehalten.")))
        })
    }

    /// Marks a sent offer accepted or declined. One undo step.
    pub fn offer_decide(&mut self, id: ObjectId, accepted: bool) -> CommandOut {
        self.project_change(|p| {
            let oid = offer_id(id)?;
            let mut o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            o.status = if accepted { OfferStatus::Accepted } else { OfferStatus::Declined };
            let (name, label) = (o.name(), o.status.label());
            let d = p.apply(&Edit::Set(id, Object::Offer(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Offerte {name}: {label}.")))
        })
    }

    /// A new version of a sent offer as a draft whose counted quantities and article prices follow the model again.
    /// One undo step.
    pub fn offer_new_version(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let oid = offer_id(id)?;
            let o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            let last = p.objects().offers.iter().filter(|(_, x)| x.number == o.number).map(|(_, x)| x.version).max().unwrap_or(o.version);
            let next = Offer { version: last, ..o }.next_version();
            let name = next.name();
            let d = p.apply(&Edit::Add(Object::Offer(next))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Offerte {name} als Entwurf angelegt.")))
        })
    }

    /// Removes an offer nothing refers to (an order that came from it keeps it). One undo step.
    pub fn offer_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let label = p.label(id);
            let d = p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("«{}» entfernt.", label.trim())))
        })
    }
}
