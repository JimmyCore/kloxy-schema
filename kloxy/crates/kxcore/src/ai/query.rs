//! The agent's focused questions on the open project (`find_plant`, `find_point`, `trace_connection`): the queries of
//! `kxagents::query` on the document, with the revision of what they read.

use crate::workspace::{Document, Workspace};
use kxagents::answer::Revision;
use kxagents::query::{self, Source};
use kxmodel::{Devices, Sheet, SheetId};
use kxsdk::api::tools::registry::ToolResult;
use schemars::JsonSchema;
use serde::Deserialize;
use std::borrow::Cow;
use std::sync::Arc;

impl Source for Document {
    fn devices(&self) -> Arc<Devices> {
        Document::devices(self)
    }

    fn sheet_id(&self, page: i64) -> Option<SheetId> {
        Document::sheet_id(self, page)
    }

    fn sheet(&self, page: i64) -> Option<Arc<Sheet>> {
        self.model(page)
    }

    fn sheet_plants(&self) -> Vec<(i64, String)> {
        self.page_nums().into_iter().map(|n| (n, self.plant_and_place(n).0)).collect()
    }

    fn objects(&self) -> Option<Cow<'_, kxproject::Project>> {
        self.objects_project()
    }

    fn schematic(&self) -> Option<kxproject::Id<kxproject::Schematic>> {
        self.project.as_ref().map(|l| l.schematic)
    }

    fn revision(&self, pages: &[i64]) -> Revision {
        self.revision_of(pages)
    }
}

/// Input of `find_plant`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FindPlant {
    /// Kennzeichen der Anlage, z. B. L01 oder =H12
    pub code: String,
}

/// Input of `find_point`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct FindPoint {
    /// Kennzeichen des Geräts oder Kabels, z. B. -104R2 oder =L01-104R2; ein Teil davon (104R) listet alle passenden
    pub tag: String,
}

/// Input of `trace_connection`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct TraceConnection {
    /// Kennzeichen des Geräts, z. B. -103A2
    pub tag: String,
    /// Anschluss, z. B. 2 oder L+
    pub pin: String,
}

/// The answer for the model and the line for the history.
fn told<T: serde::Serialize>(a: &kxagents::answer::Answer<T>, line: String) -> ToolResult {
    let v = serde_json::to_value(a).map_err(|e| e.to_string())?;
    Ok((v, line))
}

impl Workspace {
    pub(crate) fn ai_find_plant(&self, a: FindPlant) -> ToolResult {
        let r = query::plant(&self.doc, &a.code)?;
        let line = match (r.items.first(), r.ambiguous.first()) {
            (Some(p), _) => format!("Anlage ={}: {} Blätter, {} Geräte", p.code, p.pages.len(), p.devices.len()),
            (_, Some(x)) => format!("Anlage {}: {} Treffer", x.asked, x.candidates.len()),
            _ => "Anlage nicht gefunden".into(),
        };
        told(&r, line)
    }

    pub(crate) fn ai_find_point(&self, a: FindPoint) -> ToolResult {
        let r = query::point(&self.doc, &a.tag, None)?;
        told(&r, point_line(&r))
    }

    pub(crate) fn ai_trace_connection(&self, a: TraceConnection) -> ToolResult {
        let r = query::point(&self.doc, &a.tag, Some(&a.pin))?;
        told(&r, point_line(&r))
    }
}

fn point_line(r: &kxagents::answer::Answer<query::PointItem>) -> String {
    match (r.items.first(), r.ambiguous.first()) {
        (Some(p), _) => {
            let ends: usize = p.connections.iter().map(|c| c.ends.len()).sum();
            let open = if r.open.is_empty() { String::new() } else { format!(", {} offen", r.open.len()) };
            format!("{}: {ends} Enden über {} Blätter{open}", p.tag, r.revision.sheets.len())
        }
        (_, Some(x)) => format!("{}: {} Treffer, bitte wählen", x.asked, x.candidates.len()),
        _ => "nichts gefunden".into(),
    }
}
