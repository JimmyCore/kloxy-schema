//! Function book of the current project, shared by the editor and proposal tools.
use super::engineering_typicals::{company_files_dir, typicals_in};
use crate::{
    base::settings::{catalog_dir, company_dir},
    commands::CommandOut,
    Workspace,
};
pub use kxdocs::blocks::Library;
use kxdocs::blocks::{BlockRepository, Folder};
use kxdocs::function_output::Report;
use kxproject::{
    functions::{Chapter, Description},
    Document, DocumentKind, Edit, Object, ObjectId, Project, Release,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

fn folder() -> PathBuf {
    company_dir().join("Funktionsbeschreibungen")
}

#[derive(Serialize)]
pub struct Book {
    pub library: Library,
    pub chapters: Vec<Chapter>,
    pub revision: String,
    pub registered: bool,
    pub changed: bool,
}

#[derive(Deserialize)]
pub struct Draft {
    pub plant: ObjectId,
    pub previous: Description,
    pub next: Description,
}

fn chapters(p: &Project, lib: &Library) -> Vec<Chapter> {
    let cat = kxcatalog::store::company(&catalog_dir());
    let typicals: Vec<_> = typicals_in(&cat, &company_files_dir()).into_iter().map(|(t, _)| t).collect();
    p.chapters(&cat, &typicals, &lib.blocks)
}

fn snapshot(chapters: &[Chapter]) -> Result<String, String> {
    let content: Vec<_> = chapters.iter().map(|c| (&c.code, &c.name, &c.paragraphs, &c.description.functions, &c.points, &c.findings)).collect();
    serde_json::to_string(&content).map_err(|e| e.to_string())
}

pub(super) fn check_issue(p: &Project, d: &Document) -> Result<(), String> {
    if let Some(saved) = &d.function_snapshot {
        let current = chapters(p, &Folder(&folder()).load()?);
        if &snapshot(&current)? != saved {
            return Err("Funktionsbeschreibung geändert. Neue Revision anlegen.".into());
        }
        if d.release == Release::Released && current.iter().any(|c| !c.findings.is_empty() || c.paragraphs.iter().any(|p| p.stale)) {
            return Err("Vor dem Versand offene Befunde und veraltete Absätze prüfen.".into());
        }
    }
    Ok(())
}

impl Workspace {
    pub fn function_book(&self, library: Option<Library>, draft: Option<Draft>) -> Result<Book, String> {
        let library = match library {
            Some(l) => l,
            None => Folder(&folder()).load()?,
        };
        let mut p = self.doc.objects_project().ok_or("Kein Schema geöffnet.")?;
        if let Some(d) = draft {
            apply(p.to_mut(), d)?;
        }
        let chapters = chapters(&p, &library);
        let doc = p.objects().documents.iter().find(|(_, d)| d.function_snapshot.is_some()).map(|(_, d)| d);
        let revision = doc.map(|d| d.revision.clone()).unwrap_or_default();
        let current = snapshot(&chapters)?;
        let changed = doc.is_some_and(|d| d.function_snapshot.as_ref() != Some(&current));
        Ok(Book { library, chapters, revision, registered: doc.is_some(), changed })
    }

    pub fn save_description(&mut self, draft: Draft) -> Result<String, String> {
        self.doc.objects_commit(|p, _| {
            let delta = apply(p, draft)?;
            Ok((vec![delta], "Funktionsbeschreibung gespeichert.".into()))
        })
    }

    pub fn register_description(&mut self, revision: String) -> CommandOut {
        self.project_change(|p| {
            let revision = revision.trim().to_owned();
            if revision.is_empty() {
                return Err("Revision angeben.".into());
            }
            let sections = chapters(p, &Folder(&folder()).load()?);
            if sections.is_empty() {
                return Err("Keine Anlagen im Projekt.".into());
            }
            let saved = snapshot(&sections)?;
            let old = p.objects().documents.iter().find(|(_, d)| d.function_snapshot.is_some());
            let edit = match old {
                Some((id, d)) => {
                    if d.revision == revision || p.objects().issues.iter().any(|(_, i)| i.items.iter().any(|x| x.document == id && x.revision == revision)) {
                        return Err("Diese Revision wurde bereits verwendet.".into());
                    }
                    Edit::Set(id.into(), Object::Document(Document { function_snapshot: Some(saved), revision, release: Release::Draft, ..d.clone() }))
                }
                None => Edit::Add(Object::Document(Document {
                    number: "FB".into(),
                    title: "Funktionsbeschreibung".into(),
                    kind: DocumentKind::Report,
                    revision,
                    function_snapshot: Some(saved),
                    ..Default::default()
                })),
            };
            let delta = p.apply(&edit).map_err(|e| e.to_string())?.delta;
            Ok((vec![delta], "Funktionsbeschreibung als Entwurf im Planversand.".into()))
        })
    }

    pub fn export_description(&self, path: &Path) -> Result<(), String> {
        let book = self.function_book(None, None)?;
        let company = self.doc.company_info(None).profile.logo_lines.join(" · ");
        let mut history = Vec::new();
        if let Some(p) = self.doc.objects_project() {
            for (_, i) in p.objects().issues.iter() {
                for it in &i.items {
                    if p.objects().documents.get(it.document).is_some_and(|d| d.function_snapshot.is_some()) {
                        history.push(format!("{}\t{}", it.revision, i.purpose.label()));
                    }
                }
            }
        }
        let revision = if book.changed || !book.registered { "Entwurf" } else { &book.revision };
        let report = Report { company: &company, chapters: &book.chapters, revision, history };
        let bytes = match path.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
            "pdf" => report.pdf(),
            "docx" => {
                let template = folder().join("Vorlage.docx");
                if path == template {
                    return Err("Die Firmenvorlage darf nicht überschrieben werden.".into());
                }
                let data = if template.try_exists().map_err(|e| e.to_string())? { Some(std::fs::read(template).map_err(|e| e.to_string())?) } else { None };
                report.word(data.as_deref())?
            }
            _ => return Err("PDF oder DOCX wählen.".into()),
        };
        std::fs::write(path, bytes).map_err(|e| e.to_string())
    }
}

pub fn save_library(library: Library) -> Result<Library, String> {
    Folder(&folder()).save(library)
}

fn apply(p: &mut Project, d: Draft) -> Result<kxproject::Delta, String> {
    let ObjectId::Plant(id) = d.plant else { return Err("Anlage wählen.".into()) };
    let mut plant = p.objects().plants.get(id).cloned().ok_or("Anlage fehlt.")?;
    if plant.description != d.previous {
        return Err("Anlage wurde inzwischen bearbeitet. Neu laden.".into());
    }
    plant.description = d.next;
    p.apply(&Edit::Set(d.plant, Object::Plant(plant))).map(|a| a.delta).map_err(|e| e.to_string())
}
impl Workspace {
    pub fn function_save(&mut self, draft: Draft) -> CommandOut {
        let result = self.save_description(draft);
        match result {
            Ok(msg) => crate::out::out(self, true, msg, vec![]),
            Err(e) => crate::out::out(self, false, e, vec![]),
        }
    }

    pub fn function_markers(&self, page: i64) -> Result<Vec<(ObjectId, String, String)>, String> {
        let Some(p) = self.doc.objects_project() else { return Ok(vec![]) };
        if p.objects().plants.is_empty() {
            return Ok(vec![]);
        }
        if p.objects().aggregates.is_empty() && !p.objects().plants.iter().any(|(_, pl)| !pl.description.is_empty()) {
            return Ok(vec![]);
        }
        let Some(sheet) = self.doc.model(page) else { return Ok(vec![]) };
        let tags: std::collections::BTreeSet<_> = sheet.devices.iter().map(|d| d.tag().trim_start_matches('-').to_ascii_uppercase()).collect();
        let mut out = Vec::new();
        for c in chapters(&p, &Folder(&folder()).load()?) {
            for para in c.paragraphs {
                if para.tags.iter().any(|t| tags.contains(&t.trim_start_matches('-').to_ascii_uppercase())) {
                    let excerpt = if c.description.excerpt { para.text } else { String::new() };
                    out.push((c.id, format!("{} · {}", c.code, para.title), excerpt));
                }
            }
        }
        Ok(out)
    }
}
