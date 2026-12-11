//! The company's address book: companies and their people, kept once for every project. A project links a company or
//! a person by its key (`master_key`) and holds a copy of it, so the project stays valid offline; [`refresh`] brings
//! the copies up to the book, so a company changed once shows in every project that uses it. The book is read and
//! written through [`BookStore`]; [`BookFile`] keeps it as JSON in the company folder. Import from vCard, CSV and
//! Excel in [`import`].

pub mod import;

use crate::{Company, Delta, Edit, EditError, Id, Object, ObjectId, Person, Project};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// The address book of a company.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AddressBook {
    pub companies: Vec<BookCompany>,
}

/// A company of the book with its people.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookCompany {
    /// stable key (`F0001`), what projects link by
    pub key: String,
    /// the company's data; its `master_key` stays empty in the book
    pub company: Company,
    pub people: Vec<BookPerson>,
}

/// A person of a company in the book.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BookPerson {
    /// stable key (`P0001`)
    pub key: String,
    pub name: String,
    pub function: String,
    pub email: String,
    pub phone: String,
}

/// What an import added to the book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Merged {
    /// new companies
    pub added: usize,
    /// companies already in the book whose empty fields were filled
    pub completed: usize,
    /// new people, also of companies already in the book
    pub people: usize,
}

impl AddressBook {
    pub fn company(&self, key: &str) -> Option<&BookCompany> {
        self.companies.iter().find(|c| c.key == key)
    }

    /// A person and the company it belongs to.
    pub fn person(&self, key: &str) -> Option<(&BookCompany, &BookPerson)> {
        self.companies.iter().find_map(|c| c.people.iter().find(|p| p.key == key).map(|p| (c, p)))
    }

    /// The next free key with `prefix` (`F` companies, `P` people).
    fn next_key(&self, prefix: char) -> String {
        let keys = self.companies.iter().flat_map(|c| std::iter::once(&c.key).chain(c.people.iter().map(|p| &p.key)));
        let n = keys.filter_map(|k| k.strip_prefix(prefix)?.parse::<u32>().ok()).max().unwrap_or(0);
        format!("{prefix}{:04}", n + 1)
    }

    /// Adds a company (with its people) under new keys; returns the company's key.
    pub fn add(&mut self, mut c: BookCompany) -> String {
        c.key = self.next_key('F');
        c.company.master_key.clear();
        let mut people = std::mem::take(&mut c.people);
        let key = c.key.clone();
        self.companies.push(c);
        for p in &mut people {
            p.key = self.next_key('P');
            self.companies.last_mut().expect("just pushed").people.push(p.clone());
        }
        key
    }

    /// Adds a person to the company `company`; returns the person's key.
    pub fn add_person(&mut self, company: &str, mut p: BookPerson) -> Option<String> {
        p.key = self.next_key('P');
        let key = p.key.clone();
        self.companies.iter_mut().find(|c| c.key == company)?.people.push(p);
        Some(key)
    }

    /// Replaces company `key` (its data and people; keys of people stay, new people get keys). `false` when unknown.
    pub fn set(&mut self, key: &str, mut c: BookCompany) -> bool {
        let Some(i) = self.companies.iter().position(|x| x.key == key) else { return false };
        for p in c.people.iter_mut().filter(|p| p.key.is_empty()) {
            p.key = self.next_key('P');
        }
        c.key = key.to_string();
        c.company.master_key.clear();
        self.companies[i] = c;
        true
    }

    /// Removes company `key`. Projects that link it keep their copy.
    pub fn remove(&mut self, key: &str) -> bool {
        let n = self.companies.len();
        self.companies.retain(|c| c.key != key);
        self.companies.len() < n
    }

    /// The companies whose name, place or people contain every word of `query` (case ignored), by name.
    pub fn find(&self, query: &str) -> Vec<&BookCompany> {
        let words: Vec<String> = query.to_lowercase().split_whitespace().map(str::to_string).collect();
        let text = |c: &BookCompany| {
            let mut t = format!("{} {} {} {}", c.company.name, c.company.address.place, c.company.uid, c.company.erp_number);
            for p in &c.people {
                t.push(' ');
                t.push_str(&p.name);
            }
            t.to_lowercase()
        };
        let mut out: Vec<&BookCompany> = self.companies.iter().filter(|c| words.iter().all(|w| text(c).contains(w))).collect();
        out.sort_by_key(|c| c.company.name.to_lowercase());
        out
    }

    /// Takes in companies read from a file: a company already in the book (same UID, else same name) gets its empty
    /// fields filled and new people added; other companies are added. Nothing in the book is overwritten.
    pub fn merge(&mut self, other: AddressBook) -> Merged {
        let mut m = Merged::default();
        for c in other.companies {
            let same = |x: &BookCompany| {
                if !c.company.uid.is_empty() && !x.company.uid.is_empty() {
                    return same_text(&c.company.uid, &x.company.uid);
                }
                same_text(&c.company.name, &x.company.name)
            };
            let Some(i) = self.companies.iter().position(same) else {
                m.people += c.people.len();
                self.add(c);
                m.added += 1;
                continue;
            };
            if fill(&mut self.companies[i].company, &c.company) {
                m.completed += 1;
            }
            let key = self.companies[i].key.clone();
            for p in c.people {
                if !self.companies[i].people.iter().any(|q| same_text(&q.name, &p.name)) {
                    self.add_person(&key, p);
                    m.people += 1;
                }
            }
        }
        m
    }
}

fn same_text(a: &str, b: &str) -> bool {
    let norm = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    norm(a) == norm(b)
}

/// Fills the empty fields of `to` from `from`; `true` when one was filled.
fn fill(to: &mut Company, from: &Company) -> bool {
    let mut any = false;
    let mut take = |a: &mut String, b: &String| {
        if a.trim().is_empty() && !b.trim().is_empty() {
            *a = b.clone();
            any = true;
        }
    };
    take(&mut to.legal_form, &from.legal_form);
    take(&mut to.uid, &from.uid);
    take(&mut to.address.street, &from.address.street);
    take(&mut to.address.postcode, &from.address.postcode);
    take(&mut to.address.place, &from.address.place);
    take(&mut to.address.region, &from.address.region);
    take(&mut to.address.country, &from.address.country);
    take(&mut to.phone, &from.phone);
    take(&mut to.email, &from.email);
    take(&mut to.web, &from.web);
    take(&mut to.iban, &from.iban);
    take(&mut to.erp_number, &from.erp_number);
    any
}

/// Where the address book is kept.
pub trait BookStore {
    fn load(&self) -> Result<AddressBook, String>;
    fn save(&self, book: &AddressBook) -> Result<(), String>;
}

/// The address book as a JSON file (`adressbuch.json` in the company folder).
pub struct BookFile {
    pub path: PathBuf,
}

impl BookFile {
    pub const NAME: &'static str = "adressbuch.json";

    /// The address book of the company folder `dir`.
    pub fn in_company(dir: &Path) -> BookFile {
        BookFile { path: dir.join(Self::NAME) }
    }
}

impl BookStore for BookFile {
    /// A missing file is an empty book.
    fn load(&self) -> Result<AddressBook, String> {
        match std::fs::read_to_string(&self.path) {
            Ok(t) => serde_json::from_str(&t).map_err(|e| format!("Adressbuch {}: {e}", self.path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AddressBook::default()),
            Err(e) => Err(format!("Adressbuch {}: {e}", self.path.display())),
        }
    }

    fn save(&self, book: &AddressBook) -> Result<(), String> {
        let text = serde_json::to_string_pretty(book).map_err(|e| e.to_string())?;
        if let Some(dir) = self.path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let tmp = self.path.with_extension("json.tmp");
        std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| format!("Adressbuch {}: {e}", self.path.display()))
    }
}

/// The company of the book as the project holds it: the book's data with the link.
fn company_copy(c: &BookCompany) -> Company {
    Company { master_key: c.key.clone(), ..c.company.clone() }
}

fn person_copy(p: &BookPerson, company: Option<Id<Company>>) -> Person {
    Person { name: p.name.clone(), function: p.function.clone(), email: p.email.clone(), phone: p.phone.clone(), company, master_key: p.key.clone() }
}

/// The company of the book in the project: the one linked to it, else a new copy. Returns its id and what changed.
pub fn link_company(p: &mut Project, book: &AddressBook, key: &str) -> Result<(Id<Company>, Vec<Delta>), EditError> {
    if let Some((id, _)) = p.objects().companies.iter().find(|(_, c)| c.master_key == key) {
        return Ok((id, Vec::new()));
    }
    let c = book.company(key).ok_or_else(|| EditError::Broken(format!("Firma {key} steht nicht im Adressbuch.")))?;
    let a = p.apply(&Edit::Add(Object::Company(company_copy(c))))?;
    let id = match a.new {
        Some(ObjectId::Company(id)) => id,
        _ => return Err(EditError::Broken("Firma nicht angelegt.".into())),
    };
    Ok((id, vec![a.delta]))
}

/// The person of the book in the project, with its company: the ones linked to them, else new copies.
pub fn link_person(p: &mut Project, book: &AddressBook, key: &str) -> Result<(Id<Person>, Vec<Delta>), EditError> {
    if let Some((id, _)) = p.objects().people.iter().find(|(_, x)| x.master_key == key) {
        return Ok((id, Vec::new()));
    }
    let (c, person) = book.person(key).ok_or_else(|| EditError::Broken(format!("Person {key} steht nicht im Adressbuch.")))?;
    let (company, mut deltas) = link_company(p, book, &c.key)?;
    let a = match p.apply(&Edit::Add(Object::Person(person_copy(person, Some(company))))) {
        Ok(a) => a,
        Err(e) => {
            undo(p, &deltas);
            return Err(e);
        }
    };
    deltas.push(a.delta);
    match a.new {
        Some(ObjectId::Person(id)) => Ok((id, deltas)),
        _ => Err(EditError::Broken("Person nicht angelegt.".into())),
    }
}

/// Brings the companies and people the project links up to the book. Those no longer in the book stay as they are.
/// Returns how many changed and what changed.
pub fn refresh(p: &mut Project, book: &AddressBook) -> Result<(usize, Vec<Delta>), EditError> {
    let mut edits = Vec::new();
    for (id, c) in p.objects().companies.iter().filter(|(_, c)| !c.master_key.is_empty()) {
        if let Some(b) = book.company(&c.master_key).map(company_copy).filter(|b| b != c) {
            edits.push(Edit::Set(id.into(), Object::Company(b)));
        }
    }
    for (id, x) in p.objects().people.iter().filter(|(_, x)| !x.master_key.is_empty()) {
        if let Some(b) = book.person(&x.master_key).map(|(_, b)| person_copy(b, x.company)).filter(|b| b != x) {
            edits.push(Edit::Set(id.into(), Object::Person(b)));
        }
    }
    let mut deltas = Vec::new();
    for e in &edits {
        match p.apply(e) {
            Ok(a) => deltas.push(a.delta),
            Err(err) => {
                undo(p, &deltas);
                return Err(err);
            }
        }
    }
    Ok((edits.len(), deltas))
}

/// Takes back what `deltas` did, newest first: all or nothing for the functions above.
fn undo(p: &mut Project, deltas: &[Delta]) {
    for d in deltas.iter().rev() {
        let _ = p.revert(d);
    }
}
