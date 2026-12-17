//! The company's address book and the parties of the open project. The book lives in the company folder
//! (`kxproject::addressbook`); the project links its companies and people from it and is brought up to the book when
//! it opens and whenever the book changes, so a company changed once shows in every project. Parties are added and
//! removed as one undo step with the project file, like the other project changes.

use crate::commands::CommandOut;
use crate::out::out;
use crate::workspace::Workspace;
use kxproject::addressbook::{self as ab, AddressBook, BookCompany, BookFile, BookStore, Merged};
use kxproject::{Delta, Edit, Id, Object, ObjectId, Party, PartyRole, Project};
use serde::Serialize;
use std::path::Path;

/// The address book after a change, with what happened.
#[derive(Serialize, Clone, Debug)]
pub struct BookOut {
    pub message: String,
    pub book: AddressBook,
    /// the company the change was about (a new one gets its key here)
    pub key: String,
    /// what an import added
    pub merged: Option<Merged>,
}

/// A party of the open project, for the project popover.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct PartyRow {
    pub id: ObjectId,
    pub role: PartyRole,
    pub role_label: String,
    pub company: String,
    pub place: String,
    pub contacts: Vec<String>,
    /// the company is linked to the address book
    pub linked: bool,
}

/// The address book of the company folder.
fn store() -> BookFile {
    BookFile::in_company(&crate::base::settings::company_dir())
}

impl Workspace {
    /// The company's address book.
    pub fn address_book(&self) -> Result<AddressBook, String> {
        store().load()
    }

    /// Adds a company to the address book (`key` empty) or changes one; the open project follows at once.
    pub fn address_book_set(&mut self, key: &str, company: BookCompany) -> Result<BookOut, String> {
        if company.company.name.trim().is_empty() {
            return Err("Eine Firma braucht einen Namen.".into());
        }
        let st = store();
        let mut book = st.load()?;
        let key = if key.is_empty() {
            book.add(company)
        } else if book.set(key, company) {
            key.to_string()
        } else {
            return Err(format!("Firma {key} steht nicht im Adressbuch."));
        };
        st.save(&book)?;
        let name = book.company(&key).map(|c| c.company.name.clone()).unwrap_or_default();
        let message = format!("«{name}» im Adressbuch gespeichert.{}", self.follow_book(&book));
        Ok(BookOut { message, book, key, merged: None })
    }

    /// Removes a company from the address book. Projects that use it keep their copy.
    pub fn address_book_remove(&mut self, key: &str) -> Result<BookOut, String> {
        let st = store();
        let mut book = st.load()?;
        let name = book.company(key).map(|c| c.company.name.clone()).ok_or_else(|| format!("Firma {key} steht nicht im Adressbuch."))?;
        book.remove(key);
        st.save(&book)?;
        Ok(BookOut { message: format!("«{name}» aus dem Adressbuch entfernt; Projekte, die sie verwenden, behalten ihre Angaben."), book, key: key.to_string(), merged: None })
    }

    /// Reads companies and people from a vCard, CSV or Excel file into the address book; nothing there is overwritten.
    pub fn address_book_import(&mut self, file: &Path) -> Result<BookOut, String> {
        let bytes = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
        let name = file.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        let read = ab::import::read_file(&name, &bytes)?;
        self.address_book_merge(read)
    }

    /// Takes companies and people read elsewhere (a file, the ERP) into the address book; nothing there is
    /// overwritten. The open project follows.
    pub fn address_book_merge(&mut self, read: AddressBook) -> Result<BookOut, String> {
        let st = store();
        let mut book = st.load()?;
        let m = book.merge(read);
        st.save(&book)?;
        let mut message = format!("{} Firmen neu, {} ergänzt, {} Personen neu.", m.added, m.completed, m.people);
        message.push_str(&self.follow_book(&book));
        Ok(BookOut { message, book, key: String::new(), merged: Some(m) })
    }

    /// Brings the open project up to the address book and saves it; no undo step (the book is the source). Returns a
    /// sentence for the message, empty when nothing changed.
    fn follow_book(&mut self, book: &AddressBook) -> String {
        let Some(link) = self.doc.project.as_mut() else { return String::new() };
        let mut project = link.project.clone();
        match ab::refresh(&mut project, book) {
            Ok((0, _)) => String::new(),
            Ok((n, _)) => {
                link.project = project;
                match self.doc.project.as_ref().map(|l| l.project.save(&l.file)) {
                    Some(Err(e)) => format!(" Die Projektdatei konnte nicht gespeichert werden: {e}"),
                    _ => format!(" {n} Adressen im Projekt nachgeführt."),
                }
            }
            Err(e) => format!(" Das Projekt konnte nicht nachgeführt werden: {e}"),
        }
    }

    /// When the schematic opens in its project: the project's addresses follow the book. A sentence, or empty.
    pub(crate) fn project_follow_book(&mut self) -> String {
        if self.doc.project.is_none() {
            return String::new();
        }
        match store().load() {
            Ok(book) => self.follow_book(&book).trim().to_string(),
            Err(e) => e,
        }
    }

    /// The parties of the open project.
    pub fn project_parties(&self) -> Vec<PartyRow> {
        let Some(link) = &self.doc.project else { return Vec::new() };
        let p = &link.project;
        let o = p.objects();
        o.parties
            .iter()
            .map(|(id, x)| {
                let c = o.companies.get(x.company);
                PartyRow {
                    id: id.into(),
                    role: x.role,
                    role_label: x.role.label().to_string(),
                    company: c.map(|c| c.name.clone()).unwrap_or_default(),
                    place: c.map(|c| c.address.place.clone()).unwrap_or_default(),
                    contacts: x.contacts.iter().filter_map(|k| o.people.get(*k)).map(|k| k.name.clone()).collect(),
                    linked: c.is_some_and(|c| !c.master_key.is_empty()),
                }
            })
            .collect()
    }

    /// Adds a company of the address book (and people of it) to the open project in a role. One undo step.
    pub fn project_party_add(&mut self, role: PartyRole, company: &str, contacts: &[String]) -> CommandOut {
        let book = match store().load() {
            Ok(b) => b,
            Err(e) => return out(self, false, e, vec![]),
        };
        let name = book.company(company).map(|c| c.company.name.clone()).unwrap_or_default();
        self.project_change(|p| {
            let (id, mut deltas) = ab::link_company(p, &book, company).map_err(|e| e.to_string())?;
            let mut people = Vec::new();
            for k in contacts {
                let (person, d) = ab::link_person(p, &book, k).map_err(|e| e.to_string())?;
                deltas.extend(d);
                people.push(person);
            }
            let a = p.apply(&Edit::Add(Object::Party(Party { role, company: id, contacts: people, trade: None }))).map_err(|e| e.to_string())?;
            deltas.push(a.delta);
            Ok((deltas, format!("{} «{name}» ins Projekt aufgenommen.", role.label())))
        })
    }

    /// Removes a party from the open project; its company and people go too when nothing else uses them. One undo step.
    pub fn project_party_remove(&mut self, id: ObjectId) -> CommandOut {
        let ObjectId::Party(party) = id else { return out(self, false, "Das ist keine Partei des Projekts.", vec![]) };
        self.project_change(|p| {
            let x = p.objects().parties.get(party).cloned().ok_or("Die Partei steht nicht mehr im Projekt.")?;
            let label = p.label(id);
            let mut deltas = vec![p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta];
            deltas.extend(drop_unused(p, x.company, &x.contacts));
            Ok((deltas, format!("{label} aus dem Projekt entfernt.")))
        })
    }

    /// A change of the project file as one undo step: `f` changes a copy and says what it did; the project is saved,
    /// or nothing changes.
    pub(crate) fn project_change(&mut self, f: impl FnOnce(&mut Project) -> Result<(Vec<Delta>, String), String>) -> CommandOut {
        if let Some(e) = self.project_guard() {
            return e;
        }
        match self.doc.project_commit(f) {
            Ok(message) => out(self, true, message, vec![]),
            Err(e) => out(self, false, e, vec![]),
        }
    }
}

impl crate::workspace::Document {
    /// [`Workspace::project_change`] on the document: `f` changes a copy of the project file; it is saved as one undo
    /// step (in the AI proposal when an AI command runs), or nothing changes. Gives the message of `f`.
    pub(crate) fn project_commit(&mut self, f: impl FnOnce(&mut Project) -> Result<(Vec<Delta>, String), String>) -> Result<String, String> {
        let Some(mut project) = self.project.as_ref().map(|l| l.project.clone()) else {
            return Err("Das Schema gehört zu keinem Projekt: erst ein Projekt anlegen oder das Schema einem Projekt hinzufügen.".into());
        };
        let (deltas, message) = f(&mut project)?;
        if deltas.is_empty() {
            return Ok(message);
        }
        self.install_project(project, deltas, false)?;
        Ok(message)
    }

    /// Makes `project` the project file and saves it, its `deltas` as the undo step: a step of its own, or with `joined`
    /// part of the schematic's step just made (taken back with it when saving fails).
    pub(crate) fn install_project(&mut self, project: Project, deltas: Vec<Delta>, joined: bool) -> Result<(), String> {
        // an AI command works in its proposal: no step of the user, discarding takes the changes back
        let in_proposal = self.proposal.ai_command;
        self.project_changed();
        let stepped = !in_proposal && (joined || self.begin_project_step());
        let before = self.project.as_mut().map(|l| std::mem::replace(&mut l.project, project));
        if let Err(e) = self.save_project() {
            if let (Some(l), Some(b)) = (self.project.as_mut(), before) {
                l.project = b;
            }
            if joined {
                self.rollback_project_step();
            } else if stepped {
                self.drop_project_step();
            }
            return Err(e);
        }
        if in_proposal {
            self.proposal.project.extend(deltas);
        } else if stepped {
            self.record_project(deltas);
        }
        Ok(())
    }
}

/// Removes the people of `contacts` and the company that nothing uses any more; what changed.
fn drop_unused(p: &mut Project, company: Id<kxproject::Company>, contacts: &[Id<kxproject::Person>]) -> Vec<Delta> {
    let mut out = Vec::new();
    for k in contacts {
        if p.uses((*k).into()).is_empty() {
            out.extend(p.apply(&Edit::Remove((*k).into())).ok().map(|a| a.delta));
        }
    }
    // people of the company nothing else uses go with it
    let unused: Vec<ObjectId> = p.objects().people.iter().filter(|(_, x)| x.company == Some(company)).map(|(id, _)| id.into()).filter(|id| p.uses(*id).is_empty()).collect();
    let company_used_elsewhere = p.uses(company.into()).iter().any(|u| !unused.iter().any(|x| matches!(u, kxproject::User::Object(o) if o == x)));
    if !company_used_elsewhere {
        for id in unused {
            out.extend(p.apply(&Edit::Remove(id)).ok().map(|a| a.delta));
        }
        out.extend(p.apply(&Edit::Remove(company.into())).ok().map(|a| a.delta));
    }
    out
}
