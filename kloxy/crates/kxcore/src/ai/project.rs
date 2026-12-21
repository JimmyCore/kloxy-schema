//! The project as AI tools. The same functions as the project windows (`crate::docs`); only input and answer are
//! here.
//!
//! - `read_project`: parties, plants, parts of the structure, offers, orders, and the attribute values of an object.
//! - `add_party`, `set_plant`, `set_attribute_value`, `create_offer`: change the project file inside the proposal of
//!   the task. Discarding the proposal takes the changes of the project file back, accepting keeps them as one undo
//!   step with the schematic's. Sending or deciding an offer and every order stay with the user.

use crate::commands::CommandOut;
use crate::docs::buildings::PlantIn;
use crate::workspace::Workspace;
use kxproject::addressbook::AddressBook;
use kxproject::{Holder, ObjectId, PartyRole, Progress};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{json, Value};

/// Input of `read_project`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ReadProject {
    /// parties, plants, spaces, offers, orders, documents, issues oder attributes; leer = Übersicht
    #[serde(default)]
    pub what: String,
    /// bei attributes: woran (project, =Anlagencode wie =H12 oder der Code eines Raums)
    #[serde(default)]
    pub of: String,
    /// Resume an equipment read using its next token.
    #[serde(default)]
    pub cursor: Option<String>,
}

/// Input of `add_party`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct AddParty {
    /// Rolle: client, client_rep, architect, planner, installer, supplier, operator oder eine andere aus read_project (parties)
    pub role: String,
    /// Name oder Schlüssel (F0001) der Firma im Adressbuch
    pub company: String,
    /// Namen von Personen der Firma, die Ansprechpartner werden
    #[serde(default)]
    pub contacts: Vec<String>,
}

/// Input of `set_plant`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SetPlant {
    /// Anlagencode ohne Vorzeichen (H12); gibt es ihn nicht, wird die Anlage angelegt
    pub code: String,
    #[serde(default)]
    pub name: Option<String>,
    /// übergeordnete Funktion ohne Vorzeichen (0100)
    #[serde(default)]
    pub function: Option<String>,
    /// planned, in-progress oder commissioned
    #[serde(default)]
    pub progress: Option<String>,
}

/// Input of `set_attribute_value`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct SetAttributeValue {
    /// project, =Anlagencode (=H12) oder der Code eines Raums
    pub of: String,
    /// Schlüssel oder Name des Merkmals
    pub attribute: String,
    /// der Wert, wie ihn der Nutzer tippt (Datum 31.12.2027, Betrag 1'250.50, ja/nein); leer löscht ihn
    pub value: String,
}

/// Input of `create_offer`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CreateOffer {
    /// Firma eines Beteiligten des Projekts, an die die Offerte geht
    pub customer: String,
    /// Positionen aus dem Schema ergänzen: je Anlage und Artikel eine, Menge im Schema gezählt
    #[serde(default)]
    pub from_model: bool,
}

/// A result as the tools answer: the message, or the refusal.
fn done(out: CommandOut) -> Result<String, String> {
    if out.ok {
        Ok(out.message)
    } else {
        Err(out.message)
    }
}

fn same(a: &str, b: &str) -> bool {
    a.trim().eq_ignore_ascii_case(b.trim())
}

/// The company of the book named `name` (or with that key).
fn book_company<'b>(book: &'b AddressBook, name: &str) -> Result<&'b kxproject::addressbook::BookCompany, String> {
    let name = name.trim();
    if let Some(c) = book.company(name) {
        return Ok(c);
    }
    let hits: Vec<_> = book.companies.iter().filter(|c| same(&c.company.name, name)).collect();
    match hits.as_slice() {
        [one] => Ok(one),
        [] => {
            let near: Vec<String> = book.companies.iter().filter(|c| c.company.name.to_lowercase().contains(&name.to_lowercase())).take(5).map(|c| format!("{} ({})", c.company.name, c.key)).collect();
            if near.is_empty() {
                Err(format!("Die Firma «{name}» steht nicht im Adressbuch; der Nutzer legt sie dort an."))
            } else {
                Err(format!("Die Firma «{name}» steht nicht im Adressbuch. Ähnlich: {}.", near.join(", ")))
            }
        }
        _ => Err(format!("«{name}» gibt es im Adressbuch mehrfach: den Schlüssel (F0001) angeben.")),
    }
}

impl Workspace {
    fn project_here(&self) -> Result<(), String> {
        if self.doc.project.is_none() {
            return Err("Das Schema gehört zu keinem Projekt.".into());
        }
        Ok(())
    }

    /// The holder named `of`: `project`, a plant (`=H12`) or a part of the structure by its code.
    fn holder_named(&self, of: &str) -> Result<Holder, String> {
        let of = of.trim();
        if of.is_empty() || same(of, "project") || same(of, "projekt") {
            return Ok(Holder::Project);
        }
        let s = self.project_structure();
        let code = of.trim_start_matches(['=', '+']);
        if of.starts_with('=') {
            return s.plants.iter().find(|x| x.here && same(&x.code, code)).map(|x| Holder::Object(x.id)).ok_or_else(|| format!("Die Anlage «{of}» gibt es nicht."));
        }
        s.plants
            .iter()
            .find(|x| x.here && same(&x.code, code))
            .map(|x| Holder::Object(x.id))
            .or_else(|| s.spaces.iter().find(|x| same(&x.code, code)).map(|x| Holder::Object(x.id)))
            .ok_or_else(|| format!("«{of}» ist weder eine Anlage noch ein Teil der Gebäudestruktur."))
    }

    /// `read_project`.
    pub(crate) fn ai_read_project(&self, a: ReadProject) -> Result<(Value, String), String> {
        if a.what.trim().eq_ignore_ascii_case("equipment") {
            let source = ObjectId::from_code(a.of.trim()).ok_or("Aggregat- oder Datenpunkt-ID fehlt.")?;
            return Ok((json!(self.equipment_answer(source, a.cursor.as_deref())?), "Aggregat gelesen".into()));
        }
        self.project_here()?;
        let what = a.what.trim().to_lowercase();
        let (value, line) = match what.as_str() {
            "" => {
                let (s, o) = (self.project_structure(), self.offers());
                let head = self.doc.project.as_ref().map(|l| (l.project.head().number.clone(), l.project.head().name.clone())).unwrap_or_default();
                (
                    json!({ "number": head.0, "name": head.1, "parties": self.project_parties().len(), "spaces": s.spaces.len(), "plants": s.plants.len(), "offers": o.offers.len(), "orders": o.orders.len(),
                            "documents": self.documents().documents.len(), "new_schematic_format": crate::pages::ProjectFormat::preferred().ok().map(crate::pages::ProjectFormat::key),
                            "next": "Mit what: parties, plants, spaces, offers, orders, documents, issues oder attributes (und of) im Einzelnen." }),
                    "Projekt gelesen".to_string(),
                )
            }
            "parties" => (json!({ "parties": self.project_parties(), "roles": PartyRole::CHOICES }), "Beteiligte gelesen".into()),
            "plants" => (json!({ "plants": self.project_structure().plants }), "Anlagen gelesen".into()),
            "spaces" => (json!({ "spaces": self.project_structure().spaces }), "Gebäudestruktur gelesen".into()),
            "offers" => (json!({ "offers": self.offers().offers }), "Offerten gelesen".into()),
            "orders" => (json!({ "orders": self.offers().orders }), "Aufträge gelesen".into()),
            // each document with what each party holds of it (revision of its latest issue, outdated when newer)
            "documents" => (json!({ "documents": self.documents().documents }), "Dokumente gelesen".into()),
            // each issue with the documents and the revisions that went out
            "issues" => {
                let d = self.documents();
                let o = self.doc.project.as_ref().map(|l| l.project.objects().clone()).unwrap_or_default();
                let issues: Vec<Value> = d
                    .issues
                    .iter()
                    .map(|row| {
                        let items: Vec<Value> = match row.id {
                            kxproject::ObjectId::Issue(i) => o
                                .issues
                                .get(i)
                                .map(|i| i.items.iter().filter_map(|it| o.documents.get(it.document).map(|x| json!({ "number": x.number, "title": x.title, "revision": it.revision }))).collect())
                                .unwrap_or_default(),
                            _ => vec![],
                        };
                        json!({ "name": row.name, "to": row.to, "documents": items })
                    })
                    .collect();
                (json!({ "issues": issues }), "Planversand gelesen".into())
            }
            "attributes" => {
                let holder = self.holder_named(&a.of)?;
                (json!({ "of": a.of, "values": self.attribute_values(holder) }), "Merkmale gelesen".into())
            }
            other => return Err(format!("«{other}» kenne ich nicht: parties, plants, spaces, offers, orders, documents, issues oder attributes.")),
        };
        Ok((value, line))
    }

    /// `add_party`: a company of the address book joins the project in a role, as a proposal.
    pub(crate) fn ai_add_party(&mut self, si: usize, a: AddParty) -> Result<(Value, String), String> {
        self.project_here()?;
        let role = PartyRole::from_code(a.role.trim())
            .or_else(|| PartyRole::ALL.iter().copied().find(|r| same(r.label(), &a.role)))
            .ok_or_else(|| format!("Rolle «{}» kenne ich nicht. Möglich: {}.", a.role.trim(), PartyRole::CHOICES.iter().map(|(c, l)| format!("{c} ({l})")).collect::<Vec<_>>().join(", ")))?;
        let book = self.address_book()?;
        let company = book_company(&book, &a.company)?;
        let mut keys = Vec::new();
        for name in &a.contacts {
            let key = company.people.iter().find(|p| same(&p.name, name) || p.key == name.trim()).map(|p| p.key.clone());
            keys.push(key.ok_or_else(|| format!("«{}» hat keine Person «{}» im Adressbuch.", company.company.name, name.trim()))?);
        }
        let key = company.key.clone();
        let message = self.ai_in_proposal(si, "Beteiligten aufnehmen", |w| done(w.project_party_add(role, &key, &keys)))?;
        Ok((json!({ "ok": true, "message": message, "next": "Der Nutzer übernimmt den Vorschlag." }), message))
    }

    /// `set_plant`: adds a plant or changes name, function and progress of one, as a proposal.
    pub(crate) fn ai_set_plant(&mut self, si: usize, a: SetPlant) -> Result<(Value, String), String> {
        self.project_here()?;
        let code = a.code.trim().trim_start_matches('=').to_string();
        if code.is_empty() {
            return Err("Parameter 'code' fehlt: der Anlagencode (H12).".into());
        }
        let progress = match a.progress.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
            Some(p) => Some(Progress::from_code(p).ok_or_else(|| format!("Fortschritt «{p}» kenne ich nicht: planned, in-progress oder commissioned."))?),
            None => None,
        };
        let existing = self.project_structure().plants.into_iter().find(|x| x.here && same(&x.code, &code));
        let id = existing.as_ref().map(|x| x.id);
        let mut input = match existing {
            Some(x) => PlantIn { code: x.code, name: x.name, function: x.function, trade: x.trade, progress: x.progress, serves: x.serves, scopes: x.scopes, devices: x.devices },
            None => PlantIn { code, ..PlantIn::default() },
        };
        if let Some(n) = a.name {
            input.name = n;
        }
        if let Some(f) = a.function {
            input.function = f;
        }
        if let Some(p) = progress {
            input.progress = p;
        }
        let message = self.ai_in_proposal(si, "Anlage ändern", |w| done(w.project_plant_set(id, input)))?;
        Ok((json!({ "ok": true, "message": message, "next": "Der Nutzer übernimmt den Vorschlag." }), message))
    }

    /// `set_attribute_value`: the value of a company attribute on an object of the project, as a proposal.
    pub(crate) fn ai_set_attribute_value(&mut self, si: usize, a: SetAttributeValue) -> Result<(Value, String), String> {
        self.project_here()?;
        let holder = self.holder_named(&a.of)?;
        let rows = self.attribute_values(holder);
        let wanted = a.attribute.trim();
        let row = rows.iter().find(|r| same(&r.key, wanted) || same(&r.label, wanted)).ok_or_else(|| {
            let names: Vec<String> = rows.iter().map(|r| format!("{} ({})", r.label, r.key)).collect();
            format!("«{wanted}» ist kein Merkmal von «{}». Möglich: {}.", a.of.trim(), if names.is_empty() { "keine".to_string() } else { names.join(", ") })
        })?;
        let (attribute, value) = (row.attribute, a.value.clone());
        let message = self.ai_in_proposal(si, "Merkmal setzen", |w| done(w.attribute_value_set(holder, attribute, &value)))?;
        Ok((json!({ "ok": true, "message": message, "next": "Der Nutzer übernimmt den Vorschlag." }), message))
    }

    /// `create_offer`: a draft offer to a party of the project, on request with the positions of the schematic, as a
    /// proposal.
    pub(crate) fn ai_create_offer(&mut self, si: usize, a: CreateOffer) -> Result<(Value, String), String> {
        self.project_here()?;
        let wanted = a.customer.trim();
        let parties = self.project_parties();
        let customer: ObjectId = parties.iter().find(|p| same(&p.company, wanted)).map(|p| p.id).ok_or_else(|| {
            let names: Vec<String> = parties.iter().map(|p| format!("{} ({})", p.company, p.role_label)).collect();
            format!("«{wanted}» ist kein Beteiligter des Projekts. Möglich: {}.", if names.is_empty() { "keine; erst add_party".to_string() } else { names.join(", ") })
        })?;
        let before: Vec<ObjectId> = self.offers().offers.iter().map(|o| o.id).collect();
        let from_model = a.from_model;
        let message = self.ai_in_proposal(si, "Offerte anlegen", |w| {
            let mut message = done(w.offer_new(customer))?;
            if from_model {
                let new = w.offers().offers.iter().map(|o| o.id).find(|id| !before.contains(id)).ok_or("Die neue Offerte wurde nicht gefunden.")?;
                message = format!("{message} {}", done(w.offer_from_model(new))?);
            }
            Ok(message)
        })?;
        Ok((json!({ "ok": true, "message": message, "next": "Versenden und Entscheiden macht der Nutzer." }), message))
    }
}
