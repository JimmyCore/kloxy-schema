//! Offers and orders. A quantity can come from the model and a price from the article master; when an offer is sent
//! both are frozen with it and never refreshed silently.

use crate::kinds::{Linked, ObjectId};
use crate::{Date, Id, Money, Party, Plant, Rate};

choice! {
    /// What a counted quantity counts in the schematics of the project.
    Counted {
        #[default]
        DataPoints = "data-points", "Datenpunkte";
        Devices = "devices", "Geräte";
        Terminals = "terminals", "Klemmen";
        Cables = "cables", "Kabel";
        Sheets = "sheets", "Blätter";
    }
}

/// A count in the model, optionally for one plant or one article.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Count {
    pub what: Counted,
    pub plant: Option<Id<Plant>>,
    /// article number; empty for all
    pub article: String,
}

/// The quantity of an offer position.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Quantity {
    /// typed by hand
    Manual(f64),
    /// counted in the model; `frozen` holds the count from the moment the offer was sent
    Counted { count: Count, frozen: Option<f64> },
}

impl Default for Quantity {
    fn default() -> Self {
        Quantity::Manual(0.0)
    }
}

impl Quantity {
    /// The quantity the offer states: by hand, or frozen. `None` while it still follows the model.
    pub fn stated(&self) -> Option<f64> {
        match self {
            Quantity::Manual(q) => Some(*q),
            Quantity::Counted { frozen, .. } => *frozen,
        }
    }
}

/// The unit price of an offer position.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Price {
    Manual(Money),
    /// from the article master; `frozen` holds the price from the moment the offer was sent
    Article {
        number: String,
        frozen: Option<Money>,
    },
}

impl Default for Price {
    fn default() -> Self {
        Price::Manual(Money(0))
    }
}

impl Price {
    /// The price the offer states. `None` while it still follows the article master.
    pub fn stated(&self) -> Option<Money> {
        match self {
            Price::Manual(p) => Some(*p),
            Price::Article { frozen, .. } => *frozen,
        }
    }
}

/// A position of an offer.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct OfferPosition {
    /// NPK or own position number
    pub number: String,
    pub text: String,
    /// `St`, `m`, `psch`
    pub unit: String,
    pub quantity: Quantity,
    pub price: Price,
    pub plant: Option<Id<Plant>>,
}

choice! {
    /// Where an offer stands. Only a draft can change; a sent offer can only be accepted or declined.
    OfferStatus {
        #[default]
        Draft = "draft", "Entwurf";
        Sent = "sent", "Versandt";
        Accepted = "accepted", "Angenommen";
        Declined = "declined", "Abgelehnt";
    }
}

impl OfferStatus {
    /// May an offer go from this status to `to`?
    pub fn may_become(self, to: OfferStatus) -> bool {
        use OfferStatus::*;
        self == to || matches!((self, to), (Draft, Sent) | (Sent, Accepted | Declined))
    }
}

/// An offer to a customer. A new version of a sent offer is a new offer with the same number.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Offer {
    pub number: String,
    pub version: u32,
    pub date: Option<Date>,
    pub valid_until: Option<Date>,
    pub customer: Id<Party>,
    pub positions: Vec<OfferPosition>,
    pub discount: Rate,
    /// the VAT rate of the offer, kept with it
    pub vat: Rate,
    pub status: OfferStatus,
}

/// The sums of an offer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
pub struct Totals {
    /// sum of the positions
    pub net: Money,
    pub discount: Money,
    pub vat: Money,
    /// net less discount plus VAT, rounded to 5 Rappen
    pub gross: Money,
}

/// `quantity × price`, rounded to the Rappen.
pub fn line_amount(quantity: f64, price: Money) -> Money {
    Money((quantity * price.0 as f64).round() as i64)
}

/// `amount × rate`, rounded to the Rappen.
fn part(amount: Money, rate: Rate) -> Money {
    Money((amount.0 as f64 * f64::from(rate.0) / 10_000.0).round() as i64)
}

impl Offer {
    /// The sums, with the quantity and price of each position in `values` (the stated ones, or the model's while they
    /// still follow it).
    pub fn totals(&self, values: &[(f64, Money)]) -> Totals {
        let net = Money(values.iter().take(self.positions.len()).map(|(q, pr)| line_amount(*q, *pr).0).sum());
        self.totals_of(net)
    }

    /// Discount, VAT and the rounded total of the net amount `net` under this offer's rates.
    pub fn totals_of(&self, net: Money) -> Totals {
        let discount = part(net, self.discount);
        let vat = part(Money(net.0 - discount.0), self.vat);
        let raw = net.0 - discount.0 + vat.0;
        Totals { net, discount, vat, gross: Money((raw as f64 / 5.0).round() as i64 * 5) }
    }

    /// States every quantity and price that still follows the model or the article master, as sending needs:
    /// `values` holds per position the model's quantity and the master's price. Refused with the positions that have
    /// no price.
    pub fn freeze(&mut self, values: &[(f64, Option<Money>)]) -> Result<(), String> {
        if values.len() != self.positions.len() {
            return Err("Die Werte passen nicht zu den Positionen.".into());
        }
        let missing: Vec<String> =
            self.positions.iter().zip(values).filter(|(p, v)| p.price.stated().is_none() && v.1.is_none()).map(|(p, _)| if p.number.is_empty() { p.text.clone() } else { p.number.clone() }).collect();
        if !missing.is_empty() {
            return Err(format!("Ohne Preis im Artikelstamm: {}. Preis von Hand setzen oder im Artikelstamm nachtragen.", missing.join(", ")));
        }
        for (p, (q, pr)) in self.positions.iter_mut().zip(values) {
            if let Quantity::Counted { frozen: f @ None, .. } = &mut p.quantity {
                *f = Some(*q);
            }
            if let Price::Article { frozen: f @ None, .. } = &mut p.price {
                *f = *pr;
            }
        }
        Ok(())
    }

    /// The next version of this offer: a draft with the same number whose counted quantities and article prices
    /// follow the model again.
    pub fn next_version(&self) -> Offer {
        let mut o = Offer { version: self.version + 1, status: OfferStatus::Draft, date: None, ..self.clone() };
        for p in &mut o.positions {
            if let Quantity::Counted { frozen, .. } = &mut p.quantity {
                *frozen = None;
            }
            if let Price::Article { frozen, .. } = &mut p.price {
                *frozen = None;
            }
        }
        o
    }

    /// Are all quantities and prices stated, as a sent offer needs them?
    pub fn is_frozen(&self) -> bool {
        self.positions.iter().all(|p| p.quantity.stated().is_some() && p.price.stated().is_some())
    }

    /// Does a position of this offer belong to `plant`?
    pub fn covers(&self, plant: Id<Plant>) -> bool {
        self.positions.iter().any(|p| p.plant == Some(plant))
    }
}

impl Linked for Offer {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.customer)];
        out.extend(self.positions.iter().filter_map(|p| p.plant).map(ObjectId::from));
        out
    }

    fn name(&self) -> String {
        format!("{} V{}", self.number, self.version)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.number.is_empty()).then(|| self.name())
    }
}

choice! {
    /// What kind of order.
    OrderKind {
        #[default]
        Contract = "contract", "Werkvertrag";
        TimeAndMaterial = "time-and-material", "Regie";
        ChangeOrder = "change-order", "Nachtrag";
    }
}

choice! {
    OrderStatus {
        #[default]
        Open = "open", "Offen";
        Running = "running", "In Arbeit";
        Done = "done", "Abgeschlossen";
        Cancelled = "cancelled", "Storniert";
    }
}

/// An order of a customer. It comes from an accepted offer or stands alone; a change order belongs to its order.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Order {
    pub number: String,
    pub kind: OrderKind,
    pub customer: Id<Party>,
    pub offer: Option<Id<Offer>>,
    /// the order a change order belongs to
    pub parent: Option<Id<Order>>,
    pub plants: Vec<Id<Plant>>,
    pub amount: Option<Money>,
    pub date: Option<Date>,
    pub status: OrderStatus,
}

impl Linked for Order {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.customer)];
        out.extend(self.offer.map(ObjectId::from));
        out.extend(self.parent.map(ObjectId::from));
        out.extend(self.plants.iter().map(|p| ObjectId::from(*p)));
        out
    }

    fn name(&self) -> String {
        self.number.clone()
    }

    fn unique_key(&self) -> Option<String> {
        (!self.number.is_empty()).then(|| self.number.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sent_offer_only_moves_on_to_accepted_or_declined() {
        use OfferStatus::*;
        assert!(Draft.may_become(Sent));
        assert!(Sent.may_become(Accepted));
        assert!(Sent.may_become(Declined));
        assert!(!Sent.may_become(Draft));
        assert!(!Accepted.may_become(Declined));
        assert!(!Draft.may_become(Accepted));
    }

    #[test]
    fn an_offer_is_frozen_when_every_value_is_stated() {
        let counted = Quantity::Counted { count: Count::default(), frozen: None };
        let mut o = Offer { positions: vec![OfferPosition { quantity: counted, ..Default::default() }], ..Default::default() };
        assert!(!o.is_frozen());
        o.positions[0].quantity = Quantity::Counted { count: Count::default(), frozen: Some(12.0) };
        assert!(o.is_frozen());
    }
}
