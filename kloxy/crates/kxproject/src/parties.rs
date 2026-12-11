//! Who takes part: companies and people (company master data, linked into the project), trades and the parties of
//! the project with their role.

use crate::kinds::{Linked, ObjectId};
use crate::structure::join;
use crate::{Address, Id};

/// A company. Companies are kept in the company's address book; a project holds the ones it uses, linked by
/// `master_key`, so it stays valid offline.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Company {
    pub name: String,
    /// `AG`, `GmbH`, `Einzelfirma`
    pub legal_form: String,
    /// company number (`CHE-123.456.789`) or VAT id; unique when set
    pub uid: String,
    pub address: Address,
    pub phone: String,
    pub email: String,
    pub web: String,
    pub iban: String,
    /// customer or supplier number in the ERP
    pub erp_number: String,
    /// key in the company's address book; empty when the company exists only in this project
    pub master_key: String,
}

impl Linked for Company {
    fn refs(&self) -> Vec<ObjectId> {
        Vec::new()
    }

    fn name(&self) -> String {
        self.name.clone()
    }

    fn unique_key(&self) -> Option<String> {
        (!self.uid.is_empty()).then(|| self.uid.clone())
    }
}

/// A person, mostly someone of a company.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Person {
    pub name: String,
    /// `Projektleiter`, `Bauleiter`
    pub function: String,
    pub email: String,
    pub phone: String,
    pub company: Option<Id<Company>>,
    /// key of the contact in the company's address book; empty when the person exists only in this project
    pub master_key: String,
}

impl Linked for Person {
    fn refs(&self) -> Vec<ObjectId> {
        self.company.map(ObjectId::from).into_iter().collect()
    }

    fn name(&self) -> String {
        self.name.clone()
    }
}

/// A trade (`H` Heizung, `E` Elektro), with its BKP or eBKP-H number.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Trade {
    /// letter after AKS (`H`, `L`, `K`, `S`, `E`, `G`)
    pub code: String,
    pub name: String,
    /// cost group (`23`, `24`, `D.05`)
    pub bkp: String,
}

impl Linked for Trade {
    fn refs(&self) -> Vec<ObjectId> {
        Vec::new()
    }

    fn name(&self) -> String {
        join(&self.code, &self.name)
    }

    fn unique_key(&self) -> Option<String> {
        (!self.code.is_empty()).then(|| self.code.clone())
    }
}

choice! {
    /// The role of a company in the project. Planners and installers say their trade on the party.
    PartyRole {
        Client = "client", "Bauherr";
        ClientRepresentative = "client-representative", "Bauherrenvertretung";
        GeneralContractor = "general-contractor", "Generalunternehmer";
        Architect = "architect", "Architekt";
        Planner = "planner", "Fachplaner";
        #[default]
        Installer = "installer", "Installateur";
        CabinetBuilder = "cabinet-builder", "Schaltanlagenbauer";
        Supplier = "supplier", "Lieferant";
        Utility = "utility", "Netzbetreiber";
        FireSafety = "fire-safety", "Brandschutz";
        Operator = "operator", "Betreiber";
        Own = "own", "Eigene Firma";
    }
}

/// A company in a role in this project, with its contacts.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Party {
    pub role: PartyRole,
    pub company: Id<Company>,
    /// people of that company who are contacts in this project
    pub contacts: Vec<Id<Person>>,
    pub trade: Option<Id<Trade>>,
}

impl Linked for Party {
    fn refs(&self) -> Vec<ObjectId> {
        let mut out = vec![ObjectId::from(self.company)];
        out.extend(self.contacts.iter().map(|p| ObjectId::from(*p)));
        out.extend(self.trade.map(ObjectId::from));
        out
    }

    /// Only the role; the project adds the company's name.
    fn name(&self) -> String {
        self.role.label().to_string()
    }

    fn unique_key(&self) -> Option<String> {
        Some(format!("{} {} {}", self.role.code(), self.company.as_u32(), self.trade.map(|t| t.as_u32()).unwrap_or(0)))
    }
}
