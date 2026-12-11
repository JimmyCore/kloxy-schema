//! The ERP behind a port: customers are read from it into the address book, orders of a project are written to it.
//! [`ExcelErp`] is the first adapter: an `erp` folder in the company folder with a customer list (Excel or CSV) and an
//! order list (`auftraege.xlsx`) the ERP imports.

use crate::addressbook::{import, AddressBook};
use crate::{Date, Linked, Money, Project};
use std::path::{Path, PathBuf};

/// An order as the ERP takes it: plain texts, one row per project and order number.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ErpOrder {
    /// project number, else its name
    pub project: String,
    pub number: String,
    /// German (`Werkvertrag`, `Nachtrag`)
    pub kind: String,
    /// the number of the order a change order belongs to
    pub parent: String,
    pub customer: String,
    /// the customer's number in the ERP
    pub customer_erp: String,
    /// `2026-014 V2`
    pub offer: String,
    /// `=H12, =H13`
    pub plants: String,
    pub amount: Option<Money>,
    pub date: Option<Date>,
    /// German (`Offen`)
    pub status: String,
}

/// What an ERP offers kloxy.
pub trait Erp {
    /// The customers, with their ERP number, as an address book to merge.
    fn customers(&self) -> Result<AddressBook, String>;
    /// Writes the orders; an order already there (same project and number) is replaced. Returns (new, replaced).
    fn write_orders(&mut self, orders: &[ErpOrder]) -> Result<(usize, usize), String>;
}

/// The orders of a project as the ERP takes them.
pub fn orders_of(p: &Project) -> Vec<ErpOrder> {
    let o = p.objects();
    let project = if p.head().number.trim().is_empty() { p.head().name.trim().to_string() } else { p.head().number.trim().to_string() };
    o.orders
        .iter()
        .map(|(_, x)| {
            let party = o.parties.get(x.customer);
            let company = party.and_then(|y| o.companies.get(y.company));
            ErpOrder {
                project: project.clone(),
                number: x.number.clone(),
                kind: x.kind.label().to_string(),
                parent: x.parent.and_then(|y| o.orders.get(y)).map(|y| y.number.clone()).unwrap_or_default(),
                customer: company.map(|c| c.name.clone()).unwrap_or_default(),
                customer_erp: company.map(|c| c.erp_number.clone()).unwrap_or_default(),
                offer: x.offer.and_then(|y| o.offers.get(y)).map(|y| y.name()).unwrap_or_default(),
                plants: x.plants.iter().filter_map(|y| o.plants.get(*y)).map(|y| format!("={}", y.code)).collect::<Vec<_>>().join(", "),
                amount: x.amount,
                date: x.date,
                status: x.status.label().to_string(),
            }
        })
        .collect()
}

const HEADER: [&str; 11] = ["Projekt", "Auftrag", "Art", "Hauptauftrag", "Kunde", "Kundennummer", "Offerte", "Anlagen", "Betrag", "Datum", "Status"];

/// The ERP as files in a folder: customers from `kunden.xlsx` or `kunden.csv`, orders to `auftraege.xlsx`.
pub struct ExcelErp {
    pub dir: PathBuf,
}

impl ExcelErp {
    pub const ORDERS: &'static str = "auftraege.xlsx";
    pub const CUSTOMERS: [&'static str; 3] = ["kunden.xlsx", "kunden.csv", "kunden.txt"];

    /// The ERP folder of the company folder `dir`.
    pub fn in_company(dir: &Path) -> ExcelErp {
        ExcelErp { dir: dir.join("erp") }
    }

    fn row(o: &ErpOrder) -> Vec<String> {
        let amount = o.amount.map(|m| format!("{:.2}", m.0 as f64 / 100.0)).unwrap_or_default();
        let date = o.date.map(|d| d.to_string()).unwrap_or_default();
        vec![o.project.clone(), o.number.clone(), o.kind.clone(), o.parent.clone(), o.customer.clone(), o.customer_erp.clone(), o.offer.clone(), o.plants.clone(), amount, date, o.status.clone()]
    }
}

impl Erp for ExcelErp {
    fn customers(&self) -> Result<AddressBook, String> {
        let Some(path) = Self::CUSTOMERS.iter().map(|n| self.dir.join(n)).find(|p| p.is_file()) else {
            return Err(format!("Im ERP-Ordner {} liegt keine Kundenliste ({}).", self.dir.display(), Self::CUSTOMERS.join(", ")));
        };
        let bytes = std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        import::read_file(&name, &bytes)
    }

    fn write_orders(&mut self, orders: &[ErpOrder]) -> Result<(usize, usize), String> {
        let path = self.dir.join(Self::ORDERS);
        let mut rows: Vec<Vec<String>> = match std::fs::read(&path) {
            Ok(b) => kxcatalog::xlsx::read(&b)?.into_iter().next().map(|s| s.rows.into_iter().skip(1).collect()).unwrap_or_default(),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let (mut new, mut replaced) = (0, 0);
        for o in orders {
            let row = Self::row(o);
            match rows.iter_mut().find(|r| r.first() == Some(&o.project) && r.get(1) == Some(&o.number)) {
                Some(r) => {
                    *r = row;
                    replaced += 1;
                }
                None => {
                    rows.push(row);
                    new += 1;
                }
            }
        }
        let mut all = vec![HEADER.iter().map(|h| h.to_string()).collect::<Vec<_>>()];
        all.extend(rows);
        std::fs::create_dir_all(&self.dir).map_err(|e| format!("{}: {e}", self.dir.display()))?;
        let tmp = path.with_extension("xlsx.tmp");
        let bytes = kxcatalog::xlsx_write::write(&[kxcatalog::xlsx::Sheet { name: "Aufträge".into(), rows: all }]);
        std::fs::write(&tmp, bytes).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok((new, replaced))
    }
}
