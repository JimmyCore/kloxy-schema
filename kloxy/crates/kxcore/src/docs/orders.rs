//! Orders of the open project: an accepted offer becomes an order in one step (its plants then count as ordered), what
//! the schematic changed since a sent offer becomes a change order, and the orders go to the ERP while its customers
//! come into the address book ([`kxproject::erp`], the Excel folder of the company as the first adapter).

use crate::commands::CommandOut;
use crate::docs::parties::BookOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxproject::erp::{self, Erp, ExcelErp};
use kxproject::{Edit, Id, Linked, Money, Object, ObjectId, Offer, OfferStatus, Order, OrderKind, OrderStatus, Project};
use serde::Serialize;

/// An order for the window «Offerten».
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct OrderRow {
    pub id: ObjectId,
    pub number: String,
    pub kind: OrderKind,
    pub kind_label: &'static str,
    /// the number of the order a change order belongs to
    pub parent: String,
    pub customer: String,
    /// the offer it comes from (`2026-014 V2`)
    pub offer: String,
    /// `=H12, =H13`
    pub plants: String,
    pub amount: Option<Money>,
    pub date: String,
    pub status: OrderStatus,
    pub status_label: &'static str,
}

/// The orders of the project, main orders by number with their change orders after them.
pub(crate) fn order_rows(p: &Project) -> Vec<OrderRow> {
    let o = p.objects();
    let mut rows: Vec<(String, OrderRow)> = o
        .orders
        .iter()
        .map(|(id, x)| {
            let parent = x.parent.and_then(|y| o.orders.get(y)).map(|y| y.number.clone()).unwrap_or_default();
            let row = OrderRow {
                id: id.into(),
                number: x.number.clone(),
                kind: x.kind,
                kind_label: x.kind.label(),
                parent: parent.clone(),
                customer: o.parties.get(x.customer).and_then(|y| o.companies.get(y.company)).map(|c| c.name.clone()).unwrap_or_default(),
                offer: x.offer.and_then(|y| o.offers.get(y)).map(|y| y.name()).unwrap_or_default(),
                plants: x.plants.iter().filter_map(|y| o.plants.get(*y)).map(|y| format!("={}", y.code)).collect::<Vec<_>>().join(", "),
                amount: x.amount,
                date: x.date.map(|d| d.to_string()).unwrap_or_default(),
                status: x.status,
                status_label: x.status.label(),
            };
            (if parent.is_empty() { format!("{} ", x.number) } else { format!("{parent} {}", x.number) }, row)
        })
        .collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    rows.into_iter().map(|(_, r)| r).collect()
}

/// The main order that came from `offer`, if any.
pub(crate) fn order_of_offer(p: &Project, offer: Id<Offer>) -> Option<Id<Order>> {
    p.objects().orders.iter().find(|(_, x)| x.offer == Some(offer) && x.kind != OrderKind::ChangeOrder).map(|(id, _)| id)
}

fn order_id(id: ObjectId) -> Result<Id<Order>, String> {
    match id {
        ObjectId::Order(o) => Ok(o),
        _ => Err("Das ist kein Auftrag.".into()),
    }
}

fn offer_id(id: ObjectId) -> Result<Id<Offer>, String> {
    match id {
        ObjectId::Offer(o) => Ok(o),
        _ => Err("Das ist keine Offerte.".into()),
    }
}

/// The plants an offer's positions belong to, each once.
fn plants_of(offer: &Offer) -> Vec<Id<kxproject::Plant>> {
    let mut out = Vec::new();
    for p in offer.positions.iter().filter_map(|x| x.plant) {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    out
}

fn today(p: &Project) -> Option<kxproject::Date> {
    match kxproject::parse_value(&kxproject::ValueType::Date, &kxmodel::form::today(), p) {
        Ok(Some(kxproject::Value::Date(d))) => Some(d),
        _ => None,
    }
}

impl Workspace {
    /// Makes an accepted offer an order: its number, customer, plants and total. One undo step.
    pub fn order_from_offer(&mut self, offer: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let oid = offer_id(offer)?;
            let o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            if o.status != OfferStatus::Accepted {
                return Err(format!("Offerte {} ist {}; nur eine angenommene Offerte wird zum Auftrag.", o.name(), o.status.label().to_lowercase()));
            }
            if let Some(existing) = order_of_offer(p, oid) {
                return Err(format!("Aus Offerte {} gibt es schon den Auftrag {}.", o.name(), p.label(existing.into())));
            }
            let stated: Vec<(f64, Money)> = o.positions.iter().map(|x| (x.quantity.stated().unwrap_or(0.0), x.price.stated().unwrap_or_default())).collect();
            let order = Order {
                number: o.number.clone(),
                kind: OrderKind::Contract,
                customer: o.customer,
                offer: Some(oid),
                parent: None,
                plants: plants_of(&o),
                amount: Some(o.totals(&stated).gross),
                date: today(p),
                status: OrderStatus::Open,
            };
            let n = order.plants.len();
            let d = p.apply(&Edit::Add(Object::Order(order))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Auftrag {} aus Offerte {} angelegt; {n} Anlagen sind beauftragt.", o.number, o.name())))
        })
    }

    /// What the schematic changed since the offer of an order was sent, as a change order of that order: the
    /// difference less the change orders already made from it. One undo step.
    pub fn change_order_from_offer(&mut self, offer: ObjectId) -> CommandOut {
        let view = match self.offer(offer) {
            Ok(v) => v,
            Err(e) => return out(self, false, e, vec![]),
        };
        self.project_change(|p| {
            let oid = offer_id(offer)?;
            let o = p.objects().offers.get(oid).cloned().ok_or("Diese Offerte gibt es nicht mehr.")?;
            let main = order_of_offer(p, oid).ok_or_else(|| format!("Aus Offerte {} gibt es noch keinen Auftrag.", o.name()))?;
            let orders = &p.objects().orders;
            let made: i64 = orders.iter().filter(|(_, x)| x.parent == Some(main) && x.offer == Some(oid)).filter_map(|(_, x)| x.amount).map(|m| m.0).sum();
            let amount = Money(view.diff_total.0 - made);
            if amount.0 == 0 {
                return Ok((Vec::new(), "Kein Nachtrag nötig: das Schema entspricht der Offerte samt den Nachträgen.".into()));
            }
            let base = orders.get(main).map(|x| x.number.clone()).unwrap_or_default();
            let k = orders.iter().filter(|(_, x)| x.parent == Some(main)).count() + 1;
            let plants = {
                let mut v = Vec::new();
                for d in &view.diffs {
                    if let Some(pl) = o.positions.get(d.index).and_then(|x| x.plant) {
                        if !v.contains(&pl) {
                            v.push(pl);
                        }
                    }
                }
                v
            };
            let number = format!("{base}-N{k}");
            let change = Order {
                number: number.clone(),
                kind: OrderKind::ChangeOrder,
                customer: o.customer,
                offer: Some(oid),
                parent: Some(main),
                plants,
                amount: Some(amount),
                date: today(p),
                status: OrderStatus::Open,
            };
            let d = p.apply(&Edit::Add(Object::Order(change))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Nachtrag {number} über {} CHF angelegt.", amount)))
        })
    }

    /// Sets the status of an order. One undo step.
    pub fn order_status(&mut self, id: ObjectId, status: OrderStatus) -> CommandOut {
        self.project_change(|p| {
            let mut o = p.objects().orders.get(order_id(id)?).cloned().ok_or("Diesen Auftrag gibt es nicht mehr.")?;
            o.status = status;
            let number = o.number.clone();
            let d = p.apply(&Edit::Set(id, Object::Order(o))).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("Auftrag {number}: {}.", status.label())))
        })
    }

    /// Removes an order nothing refers to (a change order keeps its main order). One undo step.
    pub fn order_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let label = p.label(id);
            let d = p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta;
            Ok((vec![d], format!("«{}» entfernt.", label.trim())))
        })
    }

    /// The ERP of the company: the Excel folder `erp` in the company folder.
    fn erp(&self) -> ExcelErp {
        ExcelErp::in_company(&crate::base::settings::company_dir())
    }

    /// Writes the orders of the open project to the ERP; an order already there is replaced.
    pub fn erp_write_orders(&mut self) -> Result<String, String> {
        let p = self.doc.project.as_ref().map(|l| &l.project).ok_or("Das Schema gehört zu keinem Projekt.")?;
        let orders = erp::orders_of(p);
        if orders.is_empty() {
            return Err("Das Projekt hat noch keine Aufträge.".into());
        }
        let mut e = self.erp();
        let (new, replaced) = e.write_orders(&orders)?;
        Ok(format!("{new} Aufträge neu, {replaced} nachgeführt in {}.", e.dir.join(ExcelErp::ORDERS).display()))
    }

    /// Takes the customers of the ERP into the address book with their ERP number; nothing there is overwritten.
    pub fn erp_read_customers(&mut self) -> Result<BookOut, String> {
        let read = self.erp().customers()?;
        self.address_book_merge(read)
    }
}
