//! Only reviewed examples of the active project and company are candidates.
use super::typicals;
use crate::workspace::Workspace;
use kxagents::assembly::{preview, Assembly, Choice, Interface};
use std::collections::BTreeSet;

impl Workspace {
    /// Collect anchors for a reviewer. An id from a different project is never sufficient.
    pub fn assembly_sources(&self, task: u64, pages: &BTreeSet<i64>) -> Result<BTreeSet<String>, String> {
        let i = self.session_index(task).ok_or("Auftrag fehlt.")?;
        let mut sources = BTreeSet::new();
        for &page in pages {
            self.may_call(i, "engineering_comparable", &serde_json::json!({"page":page}))?;
            let sheet = self.doc.model(page).ok_or("Vorlagenblatt fehlt.")?;
            for d in &sheet.devices {
                if let Some(id) = d.placement {
                    let revision = kxsdk::api::plant::regenerate::fnv_hex(&format!("{d:?}"));
                    sources.insert(format!("project:{page}:{}:{revision}", id.as_i64()));
                }
            }
        }
        self.may_call(i, "list_typicals", &serde_json::json!({}))?;
        for typical in typicals::company(&typicals::company_typicals_dir()) {
            let revision = kxsdk::api::plant::regenerate::fnv_hex(&serde_json::to_string(&typical).map_err(|e| e.to_string())?);
            sources.insert(format!("company:{}:{revision}", typical.name));
        }
        Ok(sources)
    }

    pub fn assembly_preview(&self, task: u64, scope: &AssemblyScope, approved: Vec<Assembly>) -> Result<Vec<Choice>, String> {
        let allowed = self.assembly_sources(task, &scope.pages)?;
        Ok(preview(&scope.required, &allowed, &scope.protected, &scope.manual, approved))
    }
}

pub struct AssemblyScope {
    pub pages: BTreeSet<i64>,
    pub protected: BTreeSet<String>,
    pub manual: BTreeSet<String>,
    pub required: Interface,
}
