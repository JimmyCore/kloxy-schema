//! File paths and planning approval stay with the host. Document readings can only propose facts.
use super::ProjectDraft;
use crate::docs::readings;
use kxproject::planning::{rooms::Comparison, Action, Authority, Request, Target};
use serde::Deserialize;
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Intake {
    #[serde(default)]
    rows: Vec<readings::Reading>,
    #[serde(default)]
    unsupported_pages: Vec<u32>,
    #[serde(default)]
    decisions: Vec<Action>,
    reviewer: Option<String>,
    drawing: Option<u32>,
    comparison: Option<Comparison>,
    #[serde(default)]
    target: Target,
}

impl ProjectDraft {
    pub fn decisions(mut self, input: Value, publish: Option<(&Path, &str)>) -> Result<Value, String> {
        let request: Intake = serde_json::from_value(input.clone()).map_err(|e| e.to_string())?;
        let catalog = kxcatalog::store::company(&crate::plant::principle::catalog_dir());
        let rules = kxproject::derive::DeriveRules { bacnet_first: None };
        let mut drawings = self.draft.objects().schematics.iter().map(|(id, s)| (id, s.file())).collect::<Vec<_>>();
        if let Some(id) = request.drawing {
            drawings.retain(|(key, _)| key.as_u32() == id);
            if drawings.is_empty() {
                return Err("Zeichnung fehlt.".into());
            }
        }
        let drawing = if drawings.len() == 1 { Some(drawings[0].0) } else { None };
        let rows = readings::actions(request.rows)?;
        for (actions, authority) in [(rows, Authority::Proposal), (request.decisions, Authority::Planner)] {
            if actions.is_empty() {
                continue;
            }
            if drawing.is_none() && actions.iter().any(|a| matches!(a, Action::Promote { .. })) {
                return Err("Zielzeichnung auswählen.".into());
            }
            let batch = Request { revision: self.draft.planning_revision(), actions, target: request.target };
            let actor = if authority == Authority::Planner { request.reviewer.as_deref().ok_or("Prüfer fehlt.")? } else { "Import" };
            self.draft.plan_batch(&batch, authority, actor, drawing, &catalog, &rules)?;
        }
        let mut preview = self.original.planning_preview(&self.draft, request.target);
        preview.include_missing(&self.draft, &catalog);
        let mut outputs = BTreeMap::new();
        for target in [Target::Brief, Target::Principle, Target::Hardware, Target::Electrical, Target::Workshop] {
            let mut check = self.original.planning_preview(&self.draft, target);
            check.include_missing(&self.draft, &catalog);
            let questions = check.snapshot.readiness.questions;
            outputs.insert(target, json!({"blocked":questions.iter().any(|q|q.blocker),"questions":questions,"coverageComplete":request.unsupported_pages.is_empty()}));
        }
        let comparison = request.comparison.as_ref().map(|c| self.draft.planning().compare_rooms(c)).transpose()?;
        let mut sheets = Vec::new();
        for (id, path) in drawings {
            let source = &self.inputs.get(&super::local_path(&path)?).ok_or("Quelle fehlt.")?.source;
            let folder = kxkxp::Folder::open(source).map_err(|e| e.to_string())?;
            sheets.push(json!({"drawing":id.as_u32(),"sheets":folder.data.project.sheets.iter().map(|s|s.number).collect::<Vec<_>>()}));
        }
        let report = json!({"proposal":preview,"outputs":outputs,"alternatives":comparison,"unsupportedPages":request.unsupported_pages,"scope":sheets,"issued":false});
        self.review_staged(&input, report, publish, |_| Ok(()))
    }

    pub(super) fn review_staged(&self, input: &Value, mut report: Value, publish: Option<(&Path, &str)>, verify: impl FnOnce(&Path) -> Result<(), String>) -> Result<Value, String> {
        use sha2::{Digest, Sha256};
        self.check()?;
        let token = format!("{:x}", Sha256::digest(json!([self.revision(), input, report]).to_string()));
        report["previewId"] = token.clone().into();
        if let Some((dir, expected)) = publish {
            if token != expected {
                return Err("Vorschau veraltet.".into());
            }
            let file = self.publish_checked(dir, verify)?;
            report["project"] = json!(file);
        }
        Ok(report)
    }
}
