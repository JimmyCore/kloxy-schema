//! The typicals of the company and what one gives for an aggregate of the project: from the catalog, from the company
//! files of the first format and the ones the program brings, with the placeholders filled from the engineering model.

use crate::base::settings::company_dir;
use crate::plant::principle::catalog_dir;
use crate::workspace::Document;
use kxcatalog::typical::{builtin, find};
use kxcatalog::{Catalog, Typical};
use kxproject::typical::Filled;
use kxproject::ObjectId;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;

/// Where a typical comes from; the first one wins when two have the same name.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TypicalSource {
    /// the company catalog (`Katalog/bausteine`)
    Catalog,
    /// a company file of the first format (`Typicals/*.json`)
    CompanyFile,
    /// brought by the program
    Builtin,
}

/// A typical to offer.
#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct TypicalOut {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub description: String,
    pub source: TypicalSource,
    /// ids of the aggregate types it is meant for; empty: any
    pub aggregate_types: Vec<String>,
    /// options with their allowed values
    pub options: Vec<(String, Vec<String>)>,
    /// what it draws (`Motorabgang 3~`)
    pub parts: Vec<String>,
}

/// Folder of the company files of the first format: `<company>/Typicals`.
pub fn company_files_dir() -> std::path::PathBuf {
    company_dir().join("Typicals")
}

/// The typicals of the catalog, the company files in `files` and the ones the program brings. A company file that
/// cannot be read is skipped; the others of the folder still count.
pub fn typicals_in(cat: &Catalog, files: &Path) -> Vec<(Typical, TypicalSource)> {
    let mut all: Vec<(Typical, TypicalSource)> = cat.offered_typicals().into_iter().map(|t| (t.clone(), TypicalSource::Catalog)).collect();
    let mut names: Vec<_> = std::fs::read_dir(files).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("json"))).collect();
    names.sort();
    let from_files = names.iter().filter_map(|f| std::fs::read_to_string(f).ok()).filter_map(|t| Typical::from_legacy(&t).ok()).flatten().map(|t| (t, TypicalSource::CompanyFile));
    let brought = builtin().into_iter().map(|t| (t, TypicalSource::Builtin));
    for (t, source) in from_files.chain(brought) {
        if !all.iter().any(|(o, _)| o.name.eq_ignore_ascii_case(&t.name)) {
            all.push((t, source));
        }
    }
    all
}

impl Document {
    /// The typicals to offer, the catalog's first.
    pub fn engineering_typicals(&self) -> Vec<TypicalOut> {
        let cat = Catalog::open(&catalog_dir());
        typicals_in(&cat, &company_files_dir())
            .into_iter()
            .map(|(t, source)| TypicalOut {
                id: t.meta.id.clone(),
                aliases: t.aliases.clone(),
                description: t.description.clone(),
                source,
                aggregate_types: t.binds.iter().map(|b| b.aggregate_type.clone()).collect(),
                options: t.options.iter().map(|o| (o.key.clone(), o.choices.clone())).collect(),
                parts: t.parts.iter().map(|p| p.what.target().to_string()).collect(),
                name: t.name,
            })
            .collect()
    }

    /// What the typical `which` (name, alias or id) gives for `aggregate` with these options, filled from the model.
    pub fn engineering_typical_fill(&self, aggregate: ObjectId, which: &str, options: &BTreeMap<String, String>) -> Result<Filled, String> {
        let cat = Catalog::open(&catalog_dir());
        let all: Vec<Typical> = typicals_in(&cat, &company_files_dir()).into_iter().map(|(t, _)| t).collect();
        let typical = all.iter().find(|t| t.meta.id == which.trim()).or_else(|| find(&all, which)).ok_or_else(|| format!("Den Baustein «{}» gibt es nicht.", which.trim()))?;
        let project = self.objects_project().ok_or("Kein Schema geöffnet.")?;
        project.fill_typical(&cat, typical, aggregate, options)
    }
}
