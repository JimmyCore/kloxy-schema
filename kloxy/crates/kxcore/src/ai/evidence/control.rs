//! A declared run contact needs both an input assignment and an independent physical path.
use super::{path, Evidence, Status};
use crate::Workspace;
use kxproject::ObjectId;
use kxsdk::api::tools::Endpoint;
use serde::Serialize;
use serde_json::{json, Value};

pub struct RunContact {
    pub source: String,
    pub point: ObjectId,
    pub key: String,
    pub station: u32,
    pub slot: u16,
    pub channel: String,
    pub command: Endpoint,
    /// Ordered, reviewed endpoints from the contact to the input terminal.
    pub path: Vec<Endpoint>,
}

#[derive(Serialize)]
pub struct ControlFinding {
    pub rule: &'static str,
    pub reference: String,
    pub object: String,
    pub revision: String,
    pub status: Status,
    pub field: &'static str,
    pub observed: Value,
}

impl RunContact {
    pub fn assess(&self, w: &mut Workspace, task: u64) -> ControlFinding {
        let mut finding = ControlFinding {
            rule: "CH-CONTROL",
            reference: self.source.clone(),
            object: self.point.code(),
            revision: w.repair_revision(task),
            status: Status::Unverified,
            field: "source",
            observed: Value::Null,
        };
        if self.source.trim().is_empty() || self.key.trim().is_empty() || self.channel.trim().is_empty() || !w.ai.sessions.iter().any(|s| s.id == task) {
            return finding;
        }
        finding.field = "path";
        if self.path.contains(&self.command) {
            finding.status = Status::Failed;
            finding.field = "commandEcho";
            finding.observed = json!(self.command);
            return finding;
        }
        let Some(input) = self.path.last().filter(|_| (2..=128).contains(&self.path.len())) else { return finding };
        finding.field = "point";
        let Ok(trace) = w.equipment_trace(self.point) else { return finding };
        let Some(actual @ Evidence::Point { io, key, channels, bus, .. }) = trace.facts.iter().find(|f| matches!(f,Evidence::Point{id,..} if id==&finding.object)) else {
            return finding;
        };
        finding.observed = json!({"point":actual});
        if channels.is_empty() || trace.gaps.contains(&format!("binding:{}", finding.object)) {
            return finding;
        }
        if io != "DI"
            || key != &self.key
            || bus.is_some()
            || !matches!(channels.as_slice(),[c] if c.station==self.station && c.slot==self.slot && c.channel==self.channel && c.module==input.tag && c.terminals.contains(&input.pin))
        {
            finding.status = Status::Failed;
            finding.field = "input";
            return finding;
        }
        finding.field = "path";
        let Ok((path, issues)) = path::inspect(w, &self.path, false) else {
            return finding;
        };
        finding.observed["path"] = path;
        if !issues.is_empty() {
            finding.status = Status::Failed;
            return finding;
        }
        finding.field = "commandEcho";
        for endpoint in &self.path {
            let Ok((observed, issues)) = path::inspect(w, &[self.command.clone(), endpoint.clone()], true) else {
                return finding;
            };
            finding.observed["command"] = observed[0].clone();
            if !issues.is_empty() {
                finding.status = Status::Failed;
                return finding;
            }
        }
        finding.field = "path";
        finding.status = Status::Verified;
        finding
    }
}
