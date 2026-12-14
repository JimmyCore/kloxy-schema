//! Documents of the project (one per sheet of its schematics) and their issue to the parties: which party has which
//! revision of which document. Each change is one undo step with the project file.

use crate::commands::CommandOut;
use crate::docs::offers::date_in;
use crate::out::out;
use crate::workspace::Workspace;
use kxmodel::edit::{Book, HeadData};
use kxmodel::SheetId;
use kxproject::{Document, DocumentKind, Edit, Id, Issue, IssuePurpose, IssuedDoc, Linked, Object, ObjectId, Party, Plant, Project, Release};
use serde::{Deserialize, Serialize};

/// What a party received of a document: the revision of its latest issue.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct IssuedTo {
    pub party: String,
    pub revision: String,
    pub date: String,
    pub purpose: &'static str,
    /// the document has a newer revision since
    pub outdated: bool,
}

/// A document in the list of the window.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct DocumentRow {
    pub id: ObjectId,
    pub number: String,
    pub title: String,
    pub kind: DocumentKind,
    pub dcc: String,
    /// `=L01` of the plant, empty without
    pub plant: String,
    pub revision: String,
    pub release: Release,
    pub release_label: &'static str,
    pub issued: Vec<IssuedTo>,
}

/// An issue in the list of the window.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct IssueRow {
    pub id: ObjectId,
    pub name: String,
    pub to: String,
    pub documents: usize,
}

/// The documents and issues of the open project.
#[derive(Serialize, Clone, Debug, Default)]
pub struct DocumentsOut {
    pub has_project: bool,
    pub documents: Vec<DocumentRow>,
    pub issues: Vec<IssueRow>,
    /// the parties of the project: id and `role: company`
    pub parties: Vec<(ObjectId, String)>,
    pub kinds: Vec<(DocumentKind, &'static str)>,
    pub releases: Vec<(Release, &'static str)>,
    pub purposes: Vec<(IssuePurpose, &'static str)>,
}

/// The editable fields of a document.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct DocumentIn {
    pub number: String,
    pub title: String,
    pub kind: DocumentKind,
    pub dcc: String,
    pub revision: String,
    pub release: Release,
}

fn document_id(id: ObjectId) -> Result<Id<Document>, String> {
    match id {
        ObjectId::Document(d) => Ok(d),
        _ => Err("Das ist kein Dokument.".into()),
    }
}

/// The revision a sheet shows: `-` before the first one stands for none.
fn revision_of(index: &str) -> String {
    let t = index.trim();
    if t == "-" {
        String::new()
    } else {
        t.to_string()
    }
}

/// The plant of a sheet head in the project.
fn plant_of(p: &Project, code: &str) -> Option<Id<Plant>> {
    let code = code.trim();
    (!code.is_empty()).then(|| p.objects().plants.iter().find(|(_, x)| x.code == code).map(|(id, _)| id)).flatten()
}

/// `Bauherr: Elektro Muster AG`.
fn party_name(p: &Project, id: Id<Party>) -> String {
    let o = p.objects();
    let x = o.parties.get(id);
    let c = x.and_then(|x| o.companies.get(x.company)).map(|c| c.name.clone()).unwrap_or_default();
    format!("{}: {c}", x.map(|x| x.role.label()).unwrap_or(""))
}

/// The sheets of a book with their ids and heads (read first when they were not).
fn read_book(b: &mut dyn Book) -> Vec<(i64, SheetId, HeadData)> {
    b.sheets().into_iter().filter_map(|s| b.open_sheet(s.number).and_then(|id| b.head(id).map(|h| (s.number, id, h)))).collect()
}

impl Workspace {
    /// Hands the values of the project file to the store, for the data fields of the forms (`kx:<path>`); without a
    /// project those fields keep what they show.
    pub(crate) fn sync_field_data(&mut self) {
        let sheets: Vec<(i64, SheetId)> = if self.doc.project.is_some() { self.book_sheets().into_iter().map(|(n, id, _)| (n, id)).collect() } else { Vec::new() };
        let data = self.doc.project.as_ref().map(|l| std::sync::Arc::new(kxdocs::lists::field_data(&l.project, l.schematic, |id| sheets.iter().find(|s| s.1 == id).map(|s| s.0))));
        if let Some(s) = self.doc.session.as_mut() {
            s.field_data = data;
        } else if let Some(k) = self.doc.kloxy.as_mut() {
            k.field_data = data;
        }
    }

    fn book_sheets(&mut self) -> Vec<(i64, SheetId, HeadData)> {
        match (self.doc.session.as_mut(), self.doc.kloxy.as_mut()) {
            (Some(s), _) => read_book(s),
            (None, Some(k)) => read_book(k),
            _ => Vec::new(),
        }
    }

    /// The documents and issues of the open project.
    pub fn documents(&self) -> DocumentsOut {
        let Some(link) = &self.doc.project else { return DocumentsOut::default() };
        let p = &link.project;
        let o = p.objects();
        let party_name = |id: Id<Party>| party_name(p, id);
        let documents = o
            .documents
            .iter()
            .map(|(id, d)| {
                // the latest issue of each party that holds this document
                let mut latest: Vec<(Id<Party>, &Issue, &IssuedDoc)> = Vec::new();
                for (_, i) in o.issues.iter() {
                    for it in i.items.iter().filter(|it| it.document == id) {
                        match latest.iter_mut().find(|(to, _, _)| *to == i.to) {
                            Some(slot) if i.date >= slot.1.date => *slot = (i.to, i, it),
                            Some(_) => {}
                            None => latest.push((i.to, i, it)),
                        }
                    }
                }
                DocumentRow {
                    id: id.into(),
                    number: d.number.clone(),
                    title: d.title.clone(),
                    kind: d.kind,
                    dcc: d.dcc.clone(),
                    plant: d.plant.and_then(|x| o.plants.get(x)).map(|x| format!("={}", x.code)).unwrap_or_default(),
                    revision: d.revision.clone(),
                    release: d.release,
                    release_label: d.release.label(),
                    issued: latest
                        .into_iter()
                        .map(|(to, i, it)| IssuedTo {
                            party: party_name(to),
                            revision: it.revision.clone(),
                            date: i.date.map(|x| x.to_string()).unwrap_or_default(),
                            purpose: i.purpose.label(),
                            outdated: it.revision != d.revision,
                        })
                        .collect(),
                }
            })
            .collect();
        let issues = o.issues.iter().map(|(id, i)| IssueRow { id: id.into(), name: i.name(), to: party_name(i.to), documents: i.items.len() }).collect();
        DocumentsOut {
            has_project: true,
            documents,
            issues,
            parties: o.parties.iter().map(|(id, _)| (id.into(), party_name(id))).collect(),
            kinds: DocumentKind::ALL.iter().map(|k| (*k, k.label())).collect(),
            releases: Release::ALL.iter().map(|k| (*k, k.label())).collect(),
            purposes: IssuePurpose::ALL.iter().map(|k| (*k, k.label())).collect(),
        }
    }

    /// The document kind class each sheet suggests, by number: the one the company standard gives its type, else the
    /// usual one.
    fn sheet_dccs(&self) -> std::collections::HashMap<i64, String> {
        let company = kxsdk::standard::company::CompanyProfile::load(&crate::docs::projdata::company_dir()).unwrap_or_default();
        let lists: std::collections::HashMap<i64, String> = self.doc.list_overview().sheets.into_iter().map(|s| (s.page, s.kind)).collect();
        self.doc
            .page_nums()
            .into_iter()
            .map(|n| {
                let kind = match self.doc.model(n).map(|m| m.kind.value) {
                    _ if self.doc.is_principle_sheet(n) => kxmodel::SheetKind::Principle,
                    Some(k) => k,
                    None => kxmodel::SheetKind::Electrical,
                };
                (n, company.dcc_for(kxmodel::form::SheetType::of(kind, lists.get(&n).map(String::as_str))))
            })
            .collect()
    }

    /// Makes a document of every sheet of the open schematic that has none, and lets the others follow their sheet
    /// (title, plant, revision); release and issues stay. A document without a kind class gets the one its sheet
    /// suggests. One undo step.
    pub fn documents_sync(&mut self) -> CommandOut {
        let sheets = self.book_sheets();
        let dccs = self.sheet_dccs();
        let Some(schematic) = self.doc.project.as_ref().map(|l| l.schematic) else {
            return out(self, false, "Das Schema gehört zu keinem Projekt: erst ein Projekt anlegen oder das Schema einem Projekt hinzufügen.", vec![]);
        };
        self.project_change(|p| {
            let (mut added, mut changed) = (0, 0);
            let mut deltas = Vec::new();
            for (number, sheet, head) in &sheets {
                let found = p.objects().documents.iter().find(|(_, d)| d.schematic == Some(schematic) && d.sheet == Some(*sheet)).map(|(id, d)| (id, d.clone()));
                let (title, plant, revision) = (head.title.trim().to_string(), plant_of(p, &head.plant), revision_of(&head.index));
                let dcc = dccs.get(number).cloned().unwrap_or_default();
                match found {
                    None => {
                        let d = Document { number: number.to_string(), title, kind: DocumentKind::Sheet, dcc, schematic: Some(schematic), sheet: Some(*sheet), plant, revision, ..Document::default() };
                        deltas.push(p.apply(&Edit::Add(Object::Document(d))).map_err(|e| e.to_string())?.delta);
                        added += 1;
                    }
                    Some((id, mut d)) => {
                        let now = (d.title.clone(), d.plant, d.revision.clone(), d.dcc.clone());
                        d.title = title;
                        d.plant = plant;
                        d.revision = revision;
                        if d.dcc.is_empty() {
                            d.dcc = dcc;
                        }
                        if now != (d.title.clone(), d.plant, d.revision.clone(), d.dcc.clone()) {
                            deltas.push(p.apply(&Edit::Set(id.into(), Object::Document(d))).map_err(|e| e.to_string())?.delta);
                            changed += 1;
                        }
                    }
                }
            }
            let msg = if added + changed == 0 { "Die Dokumente stimmen mit den Blättern überein.".to_string() } else { format!("{added} Dokumente angelegt, {changed} nachgeführt.") };
            Ok((deltas, msg))
        })
    }

    /// Changes a document. The revision of a sheet follows the sheet, so only that of other documents is taken. One
    /// undo step.
    pub fn document_set(&mut self, id: ObjectId, x: DocumentIn) -> CommandOut {
        self.project_change(|p| {
            let did = document_id(id)?;
            let mut d = p.objects().documents.get(did).cloned().ok_or("Dieses Dokument gibt es nicht mehr.")?;
            d.number = x.number.trim().to_string();
            d.title = x.title.trim().to_string();
            d.dcc = x.dcc.trim().to_string();
            d.release = x.release;
            if d.sheet.is_none() {
                d.kind = x.kind;
                d.revision = x.revision.trim().to_string();
            }
            let name = d.name();
            let delta = p.apply(&Edit::Set(id, Object::Document(d))).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], format!("Dokument {name} gespeichert.")))
        })
    }

    /// Adds a document without a sheet (a report, a function description), held like a sheet: number, revision,
    /// release and issues. One undo step.
    pub fn document_add(&mut self, x: DocumentIn) -> CommandOut {
        self.project_change(|p| {
            let title = x.title.trim().to_string();
            if title.is_empty() && x.number.trim().is_empty() {
                return Err("Ein Dokument braucht eine Nummer oder einen Titel.".into());
            }
            let kind = if x.kind == DocumentKind::Sheet { DocumentKind::Report } else { x.kind };
            let d = Document { number: x.number.trim().to_string(), title, kind, dcc: x.dcc.trim().to_string(), revision: x.revision.trim().to_string(), release: x.release, ..Document::default() };
            let name = d.name();
            let delta = p.apply(&Edit::Add(Object::Document(d))).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], format!("Dokument {name} angelegt.")))
        })
    }

    /// Removes a document without a sheet; one of a sheet goes with its sheet. An issued document stays in the record
    /// of its issues and is refused. One undo step.
    pub fn document_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            let did = document_id(id)?;
            let d = p.objects().documents.get(did).ok_or("Dieses Dokument gibt es nicht mehr.")?;
            if d.sheet.is_some() {
                return Err("Ein Dokument eines Blatts geht mit seinem Blatt.".into());
            }
            if p.objects().issues.iter().any(|(_, i)| i.items.iter().any(|it| it.document == did)) {
                return Err(format!("{} ist verschickt worden und bleibt im Planversand.", d.name()));
            }
            let name = d.name();
            let delta = p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], format!("Dokument {name} entfernt.")))
        })
    }

    /// Issues documents to a party with the revision they have now. What is not released goes only for approval or
    /// information. One undo step.
    pub fn issue_new(&mut self, to: ObjectId, purpose: IssuePurpose, documents: &[ObjectId]) -> CommandOut {
        let today = kxmodel::form::today();
        self.project_change(|p| {
            let ObjectId::Party(party) = to else { return Err("Der Empfänger muss unter den Beteiligten des Projekts stehen.".into()) };
            if documents.is_empty() {
                return Err("Keine Dokumente gewählt.".into());
            }
            let mut items = Vec::new();
            let mut open = Vec::new();
            for id in documents {
                let did = document_id(*id)?;
                let d = p.objects().documents.get(did).ok_or("Ein gewähltes Dokument gibt es nicht mehr.")?;
                if d.release != Release::Released && matches!(purpose, IssuePurpose::Execution | IssuePurpose::AsBuilt) {
                    open.push(d.name());
                }
                items.push(IssuedDoc { document: did, revision: d.revision.clone() });
            }
            if !open.is_empty() {
                return Err(format!("{} {} nicht freigegeben und gehen nur zur Prüfung oder zur Kenntnis hinaus.", open.join(", "), if open.len() == 1 { "ist" } else { "sind" }));
            }
            let n = items.len();
            let issue = Issue { date: date_in(&today, p)?, to: party, purpose, items };
            let name = issue.name();
            let delta = p.apply(&Edit::Add(Object::Issue(issue))).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], format!("{name}: {n} Dokumente an {} gegangen.", party_name(p, party))))
        })
    }

    /// Removes an issue from the record. One undo step.
    pub fn issue_remove(&mut self, id: ObjectId) -> CommandOut {
        self.project_change(|p| {
            if !matches!(id, ObjectId::Issue(_)) {
                return Err("Das ist kein Planversand.".into());
            }
            let label = p.label(id);
            let delta = p.apply(&Edit::Remove(id)).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], format!("{label} entfernt.")))
        })
    }
}
